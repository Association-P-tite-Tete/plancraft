//! Éditeur de feuilles (S24.11) : une feuille ouverte en onglet (S24.3) se compose à la souris.
//!
//! Un clic sur une fenêtre de vue ou un tableau le sélectionne et le prend ; le pointeur le
//! promène (aperçu local) et le clic suivant le pose : un seul appel, `viewport.update` ou
//! `sheet.table.move`, positions arrondies au 0,1 mm (S24.11/REQ-07, REQ-10). Une vue ou une
//! nomenclature choisie dans le panneau Feuilles se pose au point cliqué (`viewport.add`,
//! `schedule.place`, REQ-04, REQ-09). Échap abandonne. Coordonnées en mm papier, `y` vers le
//! haut ; l'image de la feuille la montre entière, centrée dans sa moitié.

use plancraft_commands::ui_views::{Tab, ViewKind};
use plancraft_model::{ProjectId, Sheet};
use serde::Serialize;
use serde_json::{json, Value};

use crate::views::PaneRect;
use crate::{Desktop, UiError};

/// Taille par défaut d'une fenêtre de vue déposée, en mm papier.
pub const DROP_SIZE_MM: [f64; 2] = [120.0, 90.0];

/// Sorte d'élément posé sur une feuille.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Viewport,
    Table,
}

/// Élément d'une feuille : cadre `[x, y, largeur, hauteur]` en mm, coin bas gauche.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SheetItem {
    pub kind: ItemKind,
    pub id: String,
    pub rect: [f64; 4],
    /// La fenêtre rogne le dessin de sa vue (avertissement `viewport_clipped`, REQ-08).
    pub clipped: bool,
    /// Un nom de repère est trop grand pour la fenêtre (avertissement `marker_name_hidden`).
    pub name_hidden: bool,
}

/// Ce que le prochain clic pose sur la feuille.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Placing {
    View(String),
    Schedule(String),
}

#[derive(Debug, Clone, PartialEq)]
struct Drag {
    item: SheetItem,
    start: [f64; 2],
    cursor: [f64; 2],
}

/// État de l'éditeur de feuilles (interface seulement, rien dans le projet).
#[derive(Debug, Clone, Default)]
pub struct SheetEdit {
    placing: Option<Placing>,
    drag: Option<Drag>,
    selected: Option<(ItemKind, String)>,
}

/// Passage mm papier ↔ pixels de la moitié qui montre la feuille.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paper {
    pub size: [f64; 2],
    pub pane: [f64; 2],
    pub k: f64,
}

impl Paper {
    pub fn new(size: [f64; 2], pane: [u32; 2]) -> Self {
        let pane = [f64::from(pane[0].max(1)), f64::from(pane[1].max(1))];
        let k = (pane[0] / size[0]).min(pane[1] / size[1]);
        Self { size, pane, k }
    }
    /// Pixel de la moitié → mm papier.
    pub fn to_mm(&self, px: [f64; 2]) -> [f64; 2] {
        [
            (px[0] - self.pane[0] / 2.0) / self.k + self.size[0] / 2.0,
            (self.pane[1] / 2.0 - px[1]) / self.k + self.size[1] / 2.0,
        ]
    }
    /// mm papier → pixel de la moitié.
    pub fn to_px(&self, mm: [f64; 2]) -> [f64; 2] {
        [
            self.pane[0] / 2.0 + (mm[0] - self.size[0] / 2.0) * self.k,
            self.pane[1] / 2.0 - (mm[1] - self.size[1] / 2.0) * self.k,
        ]
    }
}

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn contains(r: [f64; 4], p: [f64; 2]) -> bool {
    p[0] >= r[0] && p[0] <= r[0] + r[2] && p[1] >= r[1] && p[1] <= r[1] + r[3]
}

/// Fenêtres de vue puis tableaux de la feuille, avec leur cadre en mm.
pub fn items(p: &plancraft_model::Project, sheet: &Sheet) -> Vec<SheetItem> {
    let mut out: Vec<SheetItem> = sheet
        .viewports
        .iter()
        .map(|vp| SheetItem {
            kind: ItemKind::Viewport,
            id: vp.id.to_string(),
            rect: vp.rect_mm,
            clipped: plancraft_commands::sheet::clipped(p, vp),
            name_hidden: !plancraft_commands::sheet::hidden_names(p, vp).is_empty(),
        })
        .collect();
    for t in &sheet.tables {
        let drawn = plancraft_render::schedule::table_items(p, sheet, t);
        let b = plancraft_render::scene::bbox(drawn.iter().flat_map(|i| i.shape.points().iter()));
        // Tableau vide : un repère de 20 mm sous son coin haut gauche.
        let rect = if b[2] > b[0] && b[3] > b[1] {
            [b[0], b[1], b[2] - b[0], b[3] - b[1]]
        } else {
            [t.position_mm[0], t.position_mm[1] - 20.0, 40.0, 20.0]
        };
        out.push(SheetItem {
            kind: ItemKind::Table,
            id: t.id.to_string(),
            rect,
            clipped: false,
            name_hidden: false,
        });
    }
    out
}

impl Desktop {
    fn sheet_of(&self, tab: &Tab) -> Option<Sheet> {
        let id: ProjectId = tab.id.as_deref()?.parse().ok()?;
        let doc = self.doc.as_ref()?;
        let ws = self.ws();
        let p = &ws.doc(doc).ok()?.project;
        p.sheets.iter().find(|s| s.id == id).cloned()
    }

    /// Feuille de l'onglet actif (gauche, sinon droite).
    fn open_sheet(&self) -> Option<(PaneRect, Sheet)> {
        self.panes()
            .into_iter()
            .filter(|p| p.tab.kind == ViewKind::Sheet)
            .find_map(|p| self.sheet_of(&p.tab).map(|s| (p, s)))
    }

    /// Prépare la pose d'une vue (`view`) ou d'une nomenclature (`schedule`) au prochain clic
    /// sur la feuille ouverte (REQ-04, REQ-09) ; `None` annule.
    pub fn sheet_place(&mut self, placing: Option<Placing>) {
        self.sheet_edit.drag = None;
        self.sheet_edit.placing = placing;
    }

    /// Pose demandée par le panneau Feuilles : `kind` vaut `view` ou `schedule` ; sans `kind`,
    /// la pose en attente est annulée.
    pub fn sheet_place_ui(&mut self, kind: Option<&str>, id: Option<&str>) -> Result<(), UiError> {
        let placing = match (kind, id) {
            (None, _) => None,
            (Some("view"), Some(id)) => Some(Placing::View(id.to_owned())),
            (Some("schedule"), Some(id)) => Some(Placing::Schedule(id.to_owned())),
            _ => {
                return Err(self.ui_error(
                    "invalid_input",
                    "error-invalid-input",
                    json!({ "command": "ui_sheet_place", "field": "kind", "detail": "view | schedule" }),
                ))
            }
        };
        self.sheet_place(placing);
        Ok(())
    }

    /// État de l'éditeur pour l'interface : feuille ouverte, élément sélectionné, pose en
    /// attente, cadres des éléments et nomenclatures du projet.
    pub fn sheet_state(&self) -> Value {
        let Some((_, sheet)) = self.open_sheet() else {
            return Value::Null;
        };
        let doc = self.doc.clone().unwrap_or_default();
        let ws = self.ws();
        let Ok(d) = ws.doc(&doc) else {
            return Value::Null;
        };
        let p = &d.project;
        let schedules: Vec<Value> = p
            .schedules
            .iter()
            .map(|s| json!({ "schedule_id": s.id.to_string(), "name": s.name }))
            .collect();
        json!({
            "sheet_id": sheet.id.to_string(),
            "items": items(p, &sheet),
            "selected": self.sheet_edit.selected.as_ref().map(|(k, id)| json!({ "kind": k, "id": id })),
            "placing": self.sheet_edit.placing,
            "dragging": self.sheet_edit.drag.is_some(),
            "schedules": schedules,
        })
    }

    /// Échap pendant une pose ou un déplacement : abandon. `true` si la touche est prise.
    pub(crate) fn sheet_key(&mut self, key: &str) -> bool {
        let busy = self.sheet_edit.drag.is_some() || self.sheet_edit.placing.is_some();
        if key == "Escape" && busy {
            self.sheet_edit.drag = None;
            self.sheet_edit.placing = None;
            return true;
        }
        false
    }

    /// Pointeur sur la moitié d'une feuille, `local` relatif à cette moitié.
    pub(crate) fn sheet_pointer(
        &mut self,
        pane: &PaneRect,
        local: [f64; 2],
        click: bool,
    ) -> Result<(), UiError> {
        let Some(sheet) = self.sheet_of(&pane.tab) else {
            return Ok(());
        };
        let paper = Paper::new(sheet.size(), [pane.width, self.area[1]]);
        let mm = paper.to_mm(local);
        if let Some(drag) = &mut self.sheet_edit.drag {
            drag.cursor = mm;
            if !click {
                return Ok(());
            }
            let drag = self.sheet_edit.drag.take().expect("glissement");
            return self.drop_item(&drag);
        }
        if !click {
            return Ok(());
        }
        let doc = self.doc_or_err()?;
        let point = [round(mm[0]), round(mm[1])];
        match self.sheet_edit.placing.take() {
            Some(Placing::View(view_id)) => {
                let [w, h] = sheet.size();
                let rect = [
                    point[0],
                    point[1],
                    DROP_SIZE_MM[0].min(w - point[0]).max(1.0),
                    DROP_SIZE_MM[1].min(h - point[1]).max(1.0),
                ];
                let out = self.execute(
                    "viewport.add",
                    json!({ "doc": doc, "sheet_id": sheet.id, "view_id": view_id, "rect_mm": rect }),
                )?;
                self.sheet_edit.selected = out["viewport_id"]
                    .as_str()
                    .map(|id| (ItemKind::Viewport, id.to_owned()));
                return Ok(());
            }
            Some(Placing::Schedule(schedule_id)) => {
                let out = self.execute(
                    "schedule.place",
                    json!({ "doc": doc, "schedule_id": schedule_id, "sheet_id": sheet.id, "position": point }),
                )?;
                self.sheet_edit.selected = out["table_id"]
                    .as_str()
                    .map(|id| (ItemKind::Table, id.to_owned()));
                return Ok(());
            }
            None => {}
        }
        let hit = {
            let ws = self.ws();
            let p = &ws.doc(&doc).map_err(|e| self.error(&e))?.project;
            let all = items(p, &sheet);
            // Tableaux d'abord : ils sont souvent posés sur une fenêtre de vue.
            all.iter().rev().find(|i| contains(i.rect, mm)).cloned()
        };
        self.sheet_edit.selected = hit.as_ref().map(|i| (i.kind, i.id.clone()));
        self.sheet_edit.drag = hit.map(|item| Drag {
            item,
            start: mm,
            cursor: mm,
        });
        Ok(())
    }

    fn drop_item(&mut self, drag: &Drag) -> Result<(), UiError> {
        let d = [
            drag.cursor[0] - drag.start[0],
            drag.cursor[1] - drag.start[1],
        ];
        if d[0].hypot(d[1]) < 0.05 {
            return Ok(());
        }
        let doc = self.doc_or_err()?;
        let r = drag.item.rect;
        match drag.item.kind {
            ItemKind::Viewport => {
                let rect = [round(r[0] + d[0]), round(r[1] + d[1]), r[2], r[3]];
                self.execute(
                    "viewport.update",
                    json!({ "doc": doc, "viewport_id": drag.item.id, "rect_mm": rect }),
                )?;
            }
            ItemKind::Table => {
                // Coin haut gauche du tableau.
                let ws = self.ws();
                let p = &ws.doc(&doc).map_err(|e| self.error(&e))?.project;
                let at = p
                    .sheets
                    .iter()
                    .flat_map(|s| s.tables.iter())
                    .find(|t| t.id.to_string() == drag.item.id)
                    .map(|t| t.position_mm);
                drop(ws);
                if let Some(at) = at {
                    self.execute(
                        "sheet.table.move",
                        json!({ "doc": doc, "table_id": drag.item.id,
                                "position": [round(at[0] + d[0]), round(at[1] + d[1])] }),
                    )?;
                }
            }
        }
        Ok(())
    }

    /// Cadres tracés par-dessus l'image de la feuille : sélection, aperçu du déplacement,
    /// fenêtres qui rognent leur vue ou un nom en couleur d'alerte (REQ-08). Rectangles en pixels de la
    /// moitié `[x0, y0, x1, y1]` avec leur couleur.
    pub fn sheet_overlay(&self, pane: &PaneRect) -> Vec<([f64; 4], [u8; 4])> {
        let Some(sheet) = self.sheet_of(&pane.tab) else {
            return Vec::new();
        };
        let Some(doc) = self.doc.clone() else {
            return Vec::new();
        };
        let ws = self.ws();
        let Ok(d) = ws.doc(&doc) else {
            return Vec::new();
        };
        let paper = Paper::new(sheet.size(), [pane.width, self.area[1]]);
        let px = |r: [f64; 4]| {
            let a = paper.to_px([r[0], r[1] + r[3]]);
            let b = paper.to_px([r[0] + r[2], r[1]]);
            [a[0], a[1], b[0], b[1]]
        };
        let mut out = Vec::new();
        for i in items(&d.project, &sheet) {
            if i.clipped || i.name_hidden {
                out.push((px(i.rect), ALERT));
            }
            if self
                .sheet_edit
                .selected
                .as_ref()
                .is_some_and(|(k, id)| *k == i.kind && *id == i.id)
            {
                out.push((px(i.rect), SELECTED));
            }
        }
        if let Some(drag) = &self.sheet_edit.drag {
            let r = drag.item.rect;
            let moved = [
                r[0] + drag.cursor[0] - drag.start[0],
                r[1] + drag.cursor[1] - drag.start[1],
                r[2],
                r[3],
            ];
            out.push((px(moved), SELECTED));
        }
        out
    }
}

/// Couleur d'alerte (jeton `warn` du thème clair).
pub const ALERT: [u8; 4] = [0xB4, 0x23, 0x18, 0xFF];
/// Couleur de sélection (jeton `accent`).
pub const SELECTED: [u8; 4] = [0x25, 0x63, 0xEB, 0xFF];
