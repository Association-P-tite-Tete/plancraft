//! Onglets de vues de la zone de dessin (S24.3) : découpe de la zone en une ou deux moitiés,
//! routage du pointeur vers la vue qu'il survole, rendu de chaque moitié (plan interactif,
//! 3D, coupe, élévation, feuille) dans une seule image.

#[cfg(not(target_arch = "wasm32"))]
use base64::Engine;
use plancraft_commands::ui_views::{self, Pane, Tab, ViewKind, ViewTabs};
use plancraft_commands::visibility::{self, Trade};
use plancraft_model::ProjectId;
#[cfg(not(target_arch = "wasm32"))]
use plancraft_render::{command::MAX_SIDE, interactive, Image};
use serde_json::{json, Value};

use crate::{Desktop, UiError};

/// Moitié de la zone de dessin : onglet affiché et rectangle `[x, largeur]` en pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct PaneRect {
    pub tab: Tab,
    pub pane: Pane,
    pub x: u32,
    pub width: u32,
}

/// Degrés de rotation de la caméra 3D par pixel glissé (REQ-06).
const ORBIT_DEG_PER_PX: f64 = 0.3;
/// Pas d'une visite au clavier : avance en mm, rotation en degrés (S24.24/REQ-05).
const WALK_STEP_MM: f64 = 300.0;
const WALK_TURN_DEG: f64 = 10.0;

impl Desktop {
    /// Onglets du document ouvert.
    pub fn view_tabs(&self) -> Option<ViewTabs> {
        let doc = self.doc.as_ref()?;
        ui_views::tabs(&self.ws(), doc).ok()
    }

    /// Onglets pour l'interface (`ui.views.list`), `null` sans projet. `plan_only` : l'hôte ne
    /// dessine que le plan (navigateur, `view.render` n'y existe pas).
    pub fn views_state(&self) -> Value {
        let mut v = self
            .view_tabs()
            .and_then(|t| serde_json::to_value(t).ok())
            .unwrap_or(Value::Null);
        if let Some(o) = v.as_object_mut() {
            o.insert("plan_only".into(), json!(cfg!(target_arch = "wasm32")));
            // Filtres du plan par métier (S24.21/REQ-01).
            o.remove("hidden_trades");
            o.remove("hidden_objects");
            o.remove("shown_objects");
            let mut visibility = self.visibility_state();
            o.insert("trades".into(), visibility["trades"].take());
            // Objets masqués un à un (S24.22/REQ-09).
            o.insert("hidden".into(), visibility["hidden"].take());
            if !visibility["shown"].is_null() {
                o.insert("shown".into(), visibility["shown"].take());
            }
            o.insert("view3d".into(), self.view3d_state());
        }
        v
    }

    /// Vue 3D affichée dans une moitié de la vue, s'il y en a une.
    pub(crate) fn shown_3d(&self) -> Option<String> {
        let t = self.view_tabs()?;
        let shown = [Some(&t.active.left), t.active.right.as_ref()];
        let tab = t.tabs.iter().find(|x| {
            x.kind == ViewKind::View3d && shown.iter().flatten().any(|id| **id == x.tab_id)
        })?;
        Some(tab.id.clone().unwrap_or_else(|| "3d".into()))
    }

    /// Outils de la vue 3D (S24.24) : `view.3d.get`, soleil du projet et lieu connu ; `null`
    /// quand aucune vue 3D n'est affichée.
    fn view3d_state(&self) -> Value {
        let Some(view_id) = self.shown_3d() else {
            return Value::Null;
        };
        let doc = self.doc.clone().unwrap_or_default();
        let mut ws = self.ws();
        let input = json!({ "doc": doc, "view_id": view_id });
        let Ok(mut out) = self
            .registry
            .execute("view.3d.get", input, &mut ws)
            .map(|r| r.output)
        else {
            return Value::Null;
        };
        if let Ok(d) = ws.doc(&doc) {
            let site = &d.project.site;
            out["located"] = json!(site.location.is_some());
            out["sun"] = json!(site.sun.as_ref().map(|s| &s.datetime));
        }
        out
    }

    /// Le pixel `px` est sur une vue 3D en visite : ses flèches passent par le relais clavier.
    pub fn walking_at(&self, px: [f64; 2]) -> bool {
        let Some(tab) = self.pane_at(px).map(|p| p.tab) else {
            return false;
        };
        tab.kind == ViewKind::View3d && self.view3d_state()["mode"] == "walk"
    }

    /// Flèches pendant une visite : avancer, reculer, tourner. `true` si la touche est prise.
    pub(crate) fn walk_key(&mut self, key: &str) -> Result<bool, UiError> {
        let step = match key {
            "ArrowUp" => json!({ "forward": WALK_STEP_MM }),
            "ArrowDown" => json!({ "forward": -WALK_STEP_MM }),
            "ArrowLeft" => json!({ "turn_deg": WALK_TURN_DEG }),
            "ArrowRight" => json!({ "turn_deg": -WALK_TURN_DEG }),
            _ => return Ok(false),
        };
        // Vue partagée : les flèches suivent la moitié où le pointeur est passé en dernier.
        let split = self.view_tabs().is_some_and(|t| t.active.right.is_some());
        if cfg!(target_arch = "wasm32") || split && self.last_pane != Some(ViewKind::View3d) {
            return Ok(false);
        }
        let state = self.view3d_state();
        if state["mode"] != "walk" {
            return Ok(false);
        }
        let mut input = step;
        input["doc"] = json!(self.doc_or_err()?);
        input["view_id"] = state["view_id"].clone();
        self.execute("view.3d.walk", input)?;
        Ok(true)
    }

    /// Métiers et objets du plan, montrés ou masqués (`view.visibility.get`).
    fn visibility_state(&self) -> Value {
        let input = json!({ "doc": self.doc, "view_id": crate::PLAN_VIEW });
        let mut ws = self.ws();
        self.registry
            .execute("view.visibility.get", input, &mut ws)
            .map(|r| r.output)
            .unwrap_or_else(|_| json!({}))
    }

    /// Montre le métier de l'outil `name` s'il est masqué (S24.21/REQ-06) ; un bloc mêle
    /// plusieurs métiers, tous sont montrés. Affichage seul ; l'outil déjà prêt s'accroche
    /// aussitôt à ce qui reparaît.
    pub(crate) fn reveal_tool(&mut self, name: &str) -> Result<(), UiError> {
        let Some(doc) = self.doc.clone() else {
            return Ok(());
        };
        let trades = if name.starts_with("block:") {
            Trade::ALL.to_vec()
        } else if let Some(id) = name.strip_prefix("place:") {
            let item = plancraft_commands::library::item(id);
            item.map(Trade::of_item).into_iter().collect()
        } else {
            crate::palette::tool(&self.registry, name)
                .map(|(command, t)| visibility::of_tool(&t.trade, command))
                .unwrap_or_default()
        };
        let done = visibility::reveal(&mut self.ws(), &doc, crate::PLAN_VIEW, &trades);
        if done.map_err(|e| self.error(&e))? {
            self.retarget();
        }
        Ok(())
    }

    /// Moitiés affichées, de gauche à droite.
    pub fn panes(&self) -> Vec<PaneRect> {
        let [w, _] = self.area;
        let Some(t) = self.view_tabs() else {
            return Vec::new();
        };
        let find = |id: &str| t.tabs.iter().find(|x| x.tab_id == id).cloned();
        let Some(left) = find(&t.active.left) else {
            return Vec::new();
        };
        let right = t.active.right.as_deref().and_then(find).filter(|_| t.split);
        match right {
            None => vec![PaneRect {
                tab: left,
                pane: Pane::Left,
                x: 0,
                width: w,
            }],
            Some(right) => {
                let lw = ((w as f64 * t.ratio).round() as u32).clamp(1, w.saturating_sub(1).max(1));
                vec![
                    PaneRect {
                        tab: left,
                        pane: Pane::Left,
                        x: 0,
                        width: lw,
                    },
                    PaneRect {
                        tab: right,
                        pane: Pane::Right,
                        x: lw,
                        width: w - lw,
                    },
                ]
            }
        }
    }

    /// Moitié sous le pixel `px` de la zone de dessin.
    pub fn pane_at(&self, px: [f64; 2]) -> Option<PaneRect> {
        self.panes()
            .into_iter()
            .find(|p| px[0] >= p.x as f64 && px[0] < (p.x + p.width) as f64)
    }

    /// Recalcule la taille et la place de la vue plan selon les onglets affichés.
    pub(crate) fn relayout(&mut self) {
        // Navigateur : le plan occupe toute la zone, les autres vues n'y sont pas dessinées.
        let panes = if cfg!(target_arch = "wasm32") {
            Vec::new()
        } else {
            self.panes()
        };
        let plan = panes.iter().find(|p| p.tab.kind == ViewKind::Plan);
        let (x, w) = plan.map(|p| (p.x, p.width)).unwrap_or((0, self.area[0]));
        self.plan_offset = [x as f64, 0.0];
        self.viewport = [w.max(1), self.area[1].max(1)];
        self.sync_viewport();
    }

    /// Ouvre une vue en onglet actif (`ui.views.open`).
    pub fn open_view(&mut self, kind: &str, id: Option<&str>) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        let mut view = json!({ "kind": kind });
        if let Some(id) = id {
            view["id"] = id.into();
        }
        self.execute("ui.views.open", json!({ "doc": doc, "view": view }))
    }

    /// Fermer l'onglet (Ctrl+W, menu Fichier) : ferme l'onglet actif, sauf le plan. Rend `true`
    /// s'il ne reste que le plan : c'est alors le projet qui se ferme, après confirmation.
    pub fn close_tab(&mut self) -> Result<bool, UiError> {
        if self.view_tabs().is_none_or(|t| t.tabs.len() == 1) {
            return Ok(true);
        }
        self.view_shortcut("close")?;
        Ok(false)
    }

    /// Raccourci des onglets (S24.3) : `next` (Ctrl+Tab) active l'onglet suivant, `close`
    /// ferme l'onglet actif sauf le plan, `split` (Ctrl+\\) partage ou non la zone.
    pub fn view_shortcut(&mut self, action: &str) -> Result<(), UiError> {
        let Some(t) = self.view_tabs() else {
            return Ok(());
        };
        let doc = self.doc_or_err()?;
        let left = t.active.left.clone();
        match action {
            "next" => {
                let i = t.tabs.iter().position(|x| x.tab_id == left).unwrap_or(0);
                let next = &t.tabs[(i + 1) % t.tabs.len()];
                let mut view = json!({ "kind": next.kind });
                if let Some(id) = &next.id {
                    view["id"] = id.clone().into();
                }
                self.execute("ui.views.open", json!({ "doc": doc, "view": view }))?;
            }
            "close" if left != ui_views::PLAN_TAB => {
                self.execute("ui.views.close", json!({ "doc": doc, "tab_id": left }))?;
            }
            "split" => {
                self.execute("ui.views.split", json!({ "doc": doc, "split": !t.split }))?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Vue créée par un outil (coupe, élévation) : ouverte en onglet (REQ-09, REQ-10).
    pub(crate) fn open_created(&mut self, command: &str, out: &Value) {
        let (kind, id) = match command {
            "section.create" => ("section", out["view_id"].as_str()),
            "elevation.create" => ("elevation", out["view_ids"][0].as_str()),
            _ => return,
        };
        if let Some(id) = id.map(str::to_owned) {
            let _ = self.open_view(kind, Some(&id));
        }
    }

    /// Le pixel `px` est sur une moitié qui ne montre pas le plan (S24.17).
    pub(crate) fn elsewhere(&self, px: [f64; 2]) -> bool {
        !cfg!(target_arch = "wasm32")
            && self
                .pane_at(px)
                .is_some_and(|p| p.tab.kind != ViewKind::Plan)
    }

    /// Pointeur sur une moitié qui ne montre pas le plan : un clic dans la 3D sélectionne
    /// l'objet touché (sélection partagée, REQ-08), ou y pose le matériau du Pinceau (S24.14). `true` si l'évènement est traité.
    pub(crate) fn pointer_elsewhere(&mut self, px: [f64; 2], click: bool) -> Result<bool, UiError> {
        if cfg!(target_arch = "wasm32") {
            return Ok(false);
        }
        let Some(pane) = self.pane_at(px) else {
            return Ok(false);
        };
        self.last_pane = Some(pane.tab.kind);
        if pane.tab.kind == ViewKind::Plan {
            return Ok(false);
        }
        if pane.tab.kind == ViewKind::Sheet {
            let local = [px[0] - pane.x as f64, px[1]];
            self.sheet_pointer(&pane, local, click)?;
            return Ok(true);
        }
        if matches!(pane.tab.kind, ViewKind::Section | ViewKind::Elevation)
            && matches!(self.tool(), crate::Tool::Annotate(_))
        {
            self.annotate_elsewhere(&pane, px, click)?;
            return Ok(true);
        }
        if click && pane.tab.kind == ViewKind::View3d {
            let doc = self.doc_or_err()?;
            let hit = self.execute(
                "view.3d.pick",
                json!({
                    "doc": doc,
                    "view_id": pane.tab.id.clone().unwrap_or_else(|| "3d".into()),
                    "pixel": [px[0] - pane.x as f64, px[1]],
                    "viewport": [pane.width, self.area[1]],
                }),
            )?;
            if self.face_click_3d(&hit)? {
                return Ok(true);
            }
            // Lucarne, fenêtre de toit, calepinage : touchés, mais sans fiche ; comme en plan, le
            // clic ne choisit alors rien.
            let ids: Vec<ProjectId> = {
                let ws = self.ws();
                let p = &ws.doc(&doc).map_err(|e| self.error(&e))?.project;
                hit["object_id"]
                    .as_str()
                    .and_then(|s| s.parse().ok())
                    .filter(|id| plancraft_commands::describe::find_object(p, *id).is_some())
                    .into_iter()
                    .collect()
            };
            self.execute("selection.set", json!({ "doc": doc, "object_ids": ids }))?;
        }
        Ok(true)
    }

    /// Glisser ou molette sur une vue 3D : la caméra tourne ou s'approche, sans historique
    /// (REQ-06). `true` si la moitié concernée est une vue 3D.
    pub(crate) fn orbit(
        &mut self,
        yaw_px: f64,
        pitch_px: f64,
        zoom: f64,
        at: Option<[f64; 2]>,
    ) -> Result<bool, UiError> {
        if cfg!(target_arch = "wasm32") {
            return Ok(false);
        }
        let kind = match at {
            Some(px) => self.pane_at(px).map(|p| p.tab),
            None => self
                .panes()
                .into_iter()
                .find(|p| Some(p.tab.kind) == self.last_pane)
                .map(|p| p.tab),
        };
        let Some(tab) = kind.filter(|t| t.kind == ViewKind::View3d) else {
            return Ok(false);
        };
        let doc = self.doc_or_err()?;
        let mut input = json!({ "doc": doc, "view_id": tab.id.unwrap_or_else(|| "3d".into()) });
        if yaw_px != 0.0 || pitch_px != 0.0 {
            input["yaw_deg"] = json!(-yaw_px * ORBIT_DEG_PER_PX);
            input["pitch_deg"] = json!(pitch_px * ORBIT_DEG_PER_PX);
        }
        if zoom != 1.0 {
            input["zoom"] = json!(zoom);
        }
        self.execute("view.3d.orbit", input)?;
        Ok(true)
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Image d'une vue autre que le plan, à la taille `[w, h]` : la 3D directement, les autres par
    /// `view.render`.
    pub(crate) fn render_tab(&mut self, tab: &Tab, w: u32, h: u32) -> Result<Image, UiError> {
        let doc = self.doc_or_err()?;
        let view = tab.id.clone().unwrap_or_else(|| "3d".into());
        let [w, h] = [w.clamp(1, MAX_SIDE), h.clamp(1, MAX_SIDE)];
        let ws = self.workspace.clone();
        let ws = ws.lock().unwrap_or_else(|e| e.into_inner());
        if ws.doc(&doc).is_ok_and(|d| d.views_3d.contains_key(&view)) {
            let renderer = self.renderer()?;
            return interactive::view3d_image(renderer, &ws, &doc, &view, [w, h])
                .map_err(|e| self.error(&e));
        }
        drop(ws);
        let out = self.execute(
            "view.render",
            json!({ "doc": doc, "view": view, "width": w, "height": h }),
        )?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(out["png_base64"].as_str().unwrap_or_default())
            .map_err(|e| self.render_error(e.to_string()))?;
        Image::from_png(&bytes).map_err(|e| self.render_error(e))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn render_error(&self, detail: String) -> UiError {
        UiError {
            code: "render_unavailable".into(),
            message: detail,
            path: None,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// Copie `src` dans `dst` à l'abscisse `x`, centrée verticalement, rognée.
pub(crate) fn blit(dst: &mut Image, src: &Image, x: u32, width: u32) {
    let y0 = dst.height.saturating_sub(src.height) / 2;
    let x0 = x + width.saturating_sub(src.width) / 2;
    for sy in 0..src.height.min(dst.height) {
        let dy = sy + y0;
        if dy >= dst.height {
            break;
        }
        let n = src.width.min(width).min(dst.width.saturating_sub(x0)) as usize;
        let s = (sy * src.width) as usize * 4;
        let d = ((dy * dst.width + x0) as usize) * 4;
        dst.rgba[d..d + n * 4].copy_from_slice(&src.rgba[s..s + n * 4]);
    }
}

/// Cadre de 2 pixels `[x0, y0, x1, y1]` tracé dans `img`, rogné à l'image.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn stroke_rect(img: &mut Image, r: [f64; 4], color: [u8; 4]) {
    let (w, h) = (img.width as i64, img.height as i64);
    let x0 = r[0].min(r[2]).round() as i64;
    let x1 = r[0].max(r[2]).round() as i64;
    let y0 = r[1].min(r[3]).round() as i64;
    let y1 = r[1].max(r[3]).round() as i64;
    let mut put = |x: i64, y: i64| {
        if (0..w).contains(&x) && (0..h).contains(&y) {
            let i = ((y * w + x) * 4) as usize;
            img.rgba[i..i + 4].copy_from_slice(&color);
        }
    };
    for t in 0..2 {
        for x in x0..=x1 {
            put(x, y0 + t);
            put(x, y1 - t);
        }
        for y in y0..=y1 {
            put(x0 + t, y);
            put(x1 - t, y);
        }
    }
}
