//! Sélection multiple et édition à la souris (S24.17) : rectangle de sélection, Maj+clic,
//! poignées de l'ensemble choisi (déplacer, tourner, étirer), copier-coller et menu contextuel.
//!
//! La coquille (bureau ou navigateur) passe l'appui et le relâchement du bouton gauche
//! ([`Desktop::press`], [`Desktop::release`]) et les mouvements ([`Desktop::pointer`]) ; tout le
//! reste se décide ici, une seule fois pour les deux. Le glissement des poignées, la saisie au
//! clavier et l'appel unique au relâchement sont ceux du moteur commun ([`handles`]).

use plancraft_commands::edit_move::{copyable, deletable, movable, rotatable, selectable};
use plancraft_geom::transform::Transform;
use plancraft_model::{Project, ProjectId};
use plancraft_render::selection_box::SelectionBox;
use plancraft_render::tools::snap;
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::handles::{Drag, Handle, HandleKind, HandleUnit};
use crate::{gesture, Desktop, Pointer, Strokes, Tool, UiError, NUDGE_MM, ROTATE_STEP_DEG};

/// Déplacement (pixels) au-delà duquel un appui devient un glissement.
pub const DRAG_SLOP_PX: f64 = 4.0;
/// Côté des poignées dessinées, en pixels, quelle que soit l'échelle.
pub const SIZE_PX: f64 = 10.0;
/// Rayon du repère d'une remarque ouverte, en pixels.
const ISSUE_PX: f64 = 14.0;
/// Distance (pixels) à laquelle une poignée se saisit.
const GRAB_PX: f64 = 8.0;
/// Hauteur (pixels) de la poignée de rotation au-dessus de la sélection.
const ROTATE_GAP_PX: f64 = 28.0;
/// Pas de la rotation à la souris, en degrés (REQ-06).
const ROTATE_SNAP_DEG: f64 = 15.0;
/// Décalage d'une copie faite sans curseur, en mm.
const COPY_OFFSET: [f64; 2] = [500.0, -500.0];
/// Nombres d'exemplaires proposés par le menu Réseau.
const ARRAY_COUNTS: [u32; 5] = [2, 3, 4, 5, 10];

/// Préfixe des actions Marquer comme existant ou neuf (S24.19).
const MARK_ACTION: &str = "phase:";
/// Outils ouverts par le menu contextuel : axe d'une symétrie, pas d'un réseau.
const MIRROR_TOOL: &str = "edit-mirror";
const ARRAY_TOOL: &str = "edit-array";

/// Vrai pour un outil ouvert par le menu contextuel : il s'arrête après son appel.
pub(crate) fn is_edit_tool(id: &str) -> bool {
    id == MIRROR_TOOL || id == ARRAY_TOOL
}

/// Bouton gauche enfoncé.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Press {
    /// En attente : un clic, sauf si le pointeur s'éloigne.
    Pending([f64; 2]),
    /// Sur une poignée saisie : un clic la garde en main, un glissement la relâche.
    Handle([f64; 2]),
    /// Sur l'éventail d'outils (S14.15) : relâché sur la même cible, il la touche.
    Fan([f64; 2]),
    /// Trait de l'outil Croquis (S14.16) : relâché, il est reconnu.
    Sketch,
    /// Sur une bascule (sens d'une porte), saisie à cette distance : faite au relâchement, sans
    /// déplacement ni abandon.
    Toggle([f64; 2], f64),
    /// Appui déjà traité : le relâchement ne fait rien.
    Done,
}

/// Entrée du menu contextuel de la sélection (REQ-11), traduite.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MenuEntry {
    /// Action passée à [`Desktop::edit_action`].
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<MenuEntry>,
}

/// Tracé par-dessus la vue, en mm : épaisseur en pixels et couleur.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlaid {
    pub strokes: Strokes,
    pub width: f64,
    pub rgba: [u8; 4],
}

/// Emprise des éléments `ids`, tous d'un même niveau.
fn bounds(p: &Project, ids: &[ProjectId]) -> Option<[f64; 4]> {
    p.levels
        .iter()
        .flat_map(|l| plancraft_commands::describe::level_objects(p, l))
        .filter(|o| ids.contains(&o.id))
        .map(|o| o.bbox)
        .reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })
}

fn blank(kind: HandleKind, role: &str, point: [f64; 2], command: &str, field: &str) -> Handle {
    Handle {
        kind,
        role: Some(role.to_owned()),
        point,
        axis: None,
        command: command.to_owned(),
        field: field.to_owned(),
        value: None,
        also: None,
        step: None,
        input: Map::new(),
        center: None,
        base: None,
        scale: None,
        range: None,
        range_error: None,
        unit: HandleUnit::Length,
        relative: false,
    }
}

/// Désordres parmi `ids`.
fn defects(p: &Project, ids: &[ProjectId]) -> Vec<ProjectId> {
    let found = p.defects.iter().map(|d| d.id);
    found.filter(|id| ids.contains(id)).collect()
}

/// Cotes et repères d'altitude posés parmi `ids`, supprimés par `dimension.delete`.
fn dimensions(p: &Project, ids: &[ProjectId]) -> Vec<ProjectId> {
    p.dimensions
        .values()
        .flat_map(|vd| {
            let marks = vd.level_marks.iter().map(|m| m.id);
            vd.manual.iter().map(|d| d.id).chain(marks)
        })
        .filter(|id| ids.contains(id))
        .collect()
}

fn object(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// Poignées de l'ensemble `ids` : déplacer au centre, tourner au-dessus, étirer aux deux bouts
/// d'un mur seul. Une baie ou une niche seule garde ses propres poignées (S24.4).
pub fn group_handles(doc: &str, p: &Project, ids: &[ProjectId], px_per_mm: f64) -> Vec<Handle> {
    let moved = movable(p, ids);
    let turned = rotatable(p, ids);
    if turned.is_empty() {
        return Vec::new();
    }
    let Some(b) = bounds(p, &moved) else {
        return Vec::new();
    };
    let c = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0].map(|v| (v * 100.0).round() / 100.0);
    let mut out = vec![Handle {
        input: object(json!({ "doc": doc, "ids": moved })),
        relative: true,
        ..blank(HandleKind::Move, "move", c, "edit.move", "vector")
    }];
    if turned.len() == moved.len() {
        let top = [c[0], b[3] + ROTATE_GAP_PX / px_per_mm.max(1e-9)];
        out.push(Handle {
            center: Some(c),
            step: Some(ROTATE_SNAP_DEG),
            unit: HandleUnit::Angle,
            input: object(json!({ "doc": doc, "ids": turned, "center": c })),
            ..blank(
                HandleKind::Rotate,
                "rotate",
                top,
                "edit.rotate",
                "angle_deg",
            )
        });
    }
    if let [id] = ids {
        if let Some(w) = p.levels.iter().flat_map(|l| &l.walls).find(|w| w.id == *id) {
            for (point, field) in [(w.start, "start"), (w.end, "end")] {
                out.push(Handle {
                    input: object(json!({ "doc": doc, "wall_id": id })),
                    ..blank(HandleKind::Move, "stretch", point, "wall.update", field)
                });
            }
        }
    }
    out
}

/// Transformation d'une poignée d'ensemble en cours de glissement, pour l'aperçu.
fn motion(d: &Drag) -> Option<Transform> {
    let v = d.value();
    match d.handle.kind {
        HandleKind::Move if d.handle.relative => {
            let v: [f64; 2] = serde_json::from_value(v).ok()?;
            Some(Transform::translation(v))
        }
        HandleKind::Rotate if d.handle.command == "edit.rotate" => {
            Some(Transform::rotation(d.handle.center?, v.as_f64()?))
        }
        _ => None,
    }
}

impl Desktop {
    pub(crate) fn project_of_doc<T>(&self, read: impl FnOnce(&Project) -> T) -> Option<T> {
        let doc = self.doc.as_ref()?;
        let ws = self.ws();
        ws.doc(doc).ok().map(|d| read(&d.project))
    }

    pub(crate) fn px_per_mm(&self) -> f64 {
        self.view().map(|v| v.px_per_mm()).unwrap_or(1.0).max(1e-9)
    }

    /// Poignées de l'ensemble sélectionné (REQ-05 à REQ-07).
    pub(crate) fn edit_handles(&self) -> Vec<Handle> {
        let ids = self.selected_ids();
        let (Some(doc), false) = (self.doc.clone(), ids.is_empty()) else {
            return Vec::new();
        };
        let k = self.px_per_mm();
        self.project_of_doc(|p| group_handles(&doc, p, &ids, k))
            .unwrap_or_default()
    }

    /// Poignée sous le pixel `px`, la plus proche.
    pub(crate) fn handle_at(&mut self, px: [f64; 2], grab_px: f64) -> Option<Handle> {
        let mut all = self.selection_handles();
        all.extend(self.roof_handles());
        all.into_iter()
            .filter_map(|h| {
                let s = self.to_screen(h.point)?;
                let d = (s[0] - px[0]).hypot(s[1] - px[1]);
                (d <= grab_px).then_some((d, h))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, h)| h)
    }

    /// Bouton gauche enfoncé au pixel `px` : saisit une poignée, ou commence un rectangle de
    /// sélection si le pointeur s'éloigne ensuite.
    pub fn press(&mut self, px: [f64; 2]) -> Result<(), UiError> {
        self.press_near(px, GRAB_PX)
    }

    /// Comme [`Self::press`], une poignée se saisissant à `grab_px` pixels au plus.
    pub(crate) fn press_near(&mut self, px: [f64; 2], grab_px: f64) -> Result<(), UiError> {
        self.hide_keyboard_cursor();
        if self.fan_target(px).is_some() {
            self.press = Some(Press::Fan(px));
            return Ok(());
        }
        self.press = Some(Press::Pending(px));
        self.marquee = None;
        self.sync_tool();
        if matches!(self.tool, Tool::Sketch(_)) && self.drag.is_none() && !self.elsewhere(px) {
            self.press = Some(Press::Sketch);
            self.sketch_down(px);
            return Ok(());
        }
        if self.drag.is_some() || !matches!(self.tool, Tool::Select) || self.elsewhere(px) {
            return Ok(());
        }
        let Some(h) = self.handle_at(px, grab_px) else {
            return Ok(());
        };
        if h.kind == HandleKind::Toggle {
            self.press = Some(Press::Toggle(px, grab_px));
            return Ok(());
        }
        self.press = Some(Press::Handle(px));
        self.grab(h, px)
    }

    /// Saisit `h` et garde les contours de la sélection pour l'aperçu (REQ-09).
    fn grab(&mut self, h: Handle, px: [f64; 2]) -> Result<(), UiError> {
        let stretch = h.role.as_deref() == Some("stretch");
        let point = h.point;
        self.begin_handle(h, px)?;
        if stretch {
            // L'extrémité elle-même suit le pointeur, pour s'accrocher juste.
            if let Some(d) = self.drag.take() {
                self.drag = Some(Drag::begin(d.handle, point, d.unit));
            }
        }
        let mut ids = self.selected_ids();
        let parts: Vec<ProjectId> = self
            .project_of_doc(|p| {
                p.levels
                    .iter()
                    .flat_map(|l| &l.walls)
                    .filter(|w| ids.contains(&w.id))
                    .flat_map(|w| {
                        let niches = w.niches.iter().map(|n| n.id);
                        w.openings.iter().map(|o| o.id).chain(niches)
                    })
                    .collect()
            })
            .unwrap_or_default();
        ids.extend(parts);
        self.ghost = self
            .frame
            .as_ref()
            .map(|f| f.outlines(&ids))
            .unwrap_or_default();
        Ok(())
    }

    /// Point retenu pour une poignée glissée : l'extrémité d'un mur s'accroche aux autres murs.
    pub(crate) fn drag_point(&self, world: [f64; 2]) -> [f64; 2] {
        let stretch = self
            .drag
            .as_ref()
            .is_some_and(|d| d.handle.role.as_deref() == Some("stretch"));
        let (true, false, Some(level)) = (stretch, self.snap_suspended, self.active_level()) else {
            return world;
        };
        let targets = self.snap_targets(level);
        snap(world, &targets, crate::SNAP_PX / self.px_per_mm())
    }

    /// Mouvement avec le bouton enfoncé : étire le rectangle de sélection. Rend faux s'il ne
    /// concerne pas la sélection.
    pub(crate) fn drag_marquee(&mut self, px: [f64; 2], world: [f64; 2]) -> bool {
        let Some(Press::Pending(from)) = self.press else {
            return false;
        };
        if self.drag.is_some() || !matches!(self.tool, Tool::Select) || self.elsewhere(from) {
            return false;
        }
        if let Some(m) = &mut self.marquee {
            m.to = world;
            return true;
        }
        if (px[0] - from[0]).hypot(px[1] - from[1]) <= DRAG_SLOP_PX {
            return false;
        }
        if let Some(from) = self.to_world(from) {
            self.marquee = Some(SelectionBox { from, to: world });
        }
        true
    }

    /// Bouton gauche relâché : un clic, la fin d'un rectangle ou d'un glissement de poignée.
    /// `shift` : ajoute à la sélection ou en retire (REQ-03) ; avec un outil de structure, reprend
    /// un contour (S24.5/REQ-02).
    pub fn release(&mut self, px: [f64; 2], shift: bool) -> Result<(), UiError> {
        let Some(press) = self.press.take() else {
            return Ok(());
        };
        // Maj+clic avec un outil de structure : reprise d'un contour (S24.5).
        self.shift = shift;
        let marquee = self.marquee.take();
        let near = |from: [f64; 2]| (px[0] - from[0]).hypot(px[1] - from[1]) <= DRAG_SLOP_PX;
        match press {
            Press::Done => Ok(()),
            Press::Sketch => self.sketch_up(px),
            Press::Fan(from) => match self.fan_target(from) {
                Some(t) if Some(&t) == self.fan_target(px).as_ref() => self.fan_tap(t),
                _ => Ok(()),
            },
            Press::Toggle(from, grab_px) => match self.handle_at(from, grab_px) {
                Some(h) if h.kind == HandleKind::Toggle && near(from) => self.begin_handle(h, from),
                _ => Ok(()),
            },
            // Clic sur une poignée : elle reste en main, pour viser ou taper la valeur.
            Press::Handle(from) if near(from) => Ok(()),
            Press::Handle(_) => match self.drag {
                Some(_) => self.pointer(Pointer::Click(px)),
                None => Ok(()), // abandonnée par Échap
            },
            Press::Pending(from) => {
                if let (Some(mut m), Some(world)) = (marquee, self.to_world(px)) {
                    m.to = world;
                    return self.select_box(&m, shift);
                }
                if !near(from) {
                    return Ok(());
                }
                let picks = matches!(self.tool, Tool::Select) || self.applies_to_selection();
                if shift && picks && self.drag.is_none() {
                    return self.toggle_at(px);
                }
                self.pointer(Pointer::Click(px))
            }
        }
    }

    /// Bouton relâché hors de la vue, ou geste interrompu.
    pub fn cancel_press(&mut self) {
        self.sketch_cancel();
        self.press = None;
        self.marquee = None;
    }

    /// Rectangle en cours.
    pub fn marquee(&self) -> Option<&SelectionBox> {
        self.marquee.as_ref()
    }

    /// Choisit les éléments du rectangle ; `add` les ajoute à la sélection (REQ-01, REQ-02).
    pub fn select_box(&mut self, area: &SelectionBox, add: bool) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        let hits = self
            .frame
            .as_ref()
            .map(|f| f.pick_box(area))
            .unwrap_or_default();
        let ids = self
            .project_of_doc(|p| selectable(p, &hits))
            .unwrap_or_default();
        let mode = if add { "add" } else { "replace" };
        self.execute(
            "selection.set",
            json!({ "doc": doc, "object_ids": ids, "mode": mode }),
        )?;
        Ok(())
    }

    /// Maj+clic : l'élément visé entre dans la sélection ou en sort (REQ-03).
    fn toggle_at(&mut self, px: [f64; 2]) -> Result<(), UiError> {
        let Some(id) = self.pick_unlocked(px) else {
            return Ok(());
        };
        let doc = self.doc_or_err()?;
        self.execute(
            "selection.set",
            json!({ "doc": doc, "object_ids": [id], "mode": "toggle" }),
        )?;
        Ok(())
    }

    /// Élément sous le pixel, toiture comprise ; rien s'il est sur un calque verrouillé (REQ-04).
    pub(crate) fn pick_unlocked(&mut self, px: [f64; 2]) -> Option<ProjectId> {
        let world = self.to_world(px)?;
        let hit = self.pick_drawn(px);
        let id = self.roof_or(world, hit)?;
        let locked = self
            .project_of_doc(|p| {
                plancraft_commands::describe::find_object(p, id)
                    .is_some_and(|o| plancraft_commands::layer::is_locked(p, id, o.category))
            })
            .unwrap_or(false);
        (!locked).then_some(id)
    }

    /// Tracés de la sélection par-dessus la vue : aperçu du glissement (REQ-09), rectangle,
    /// poignées.
    pub(crate) fn selection_overlay(&self, px_per_mm: f64) -> Vec<Overlaid> {
        use plancraft_render::interactive::{preview_rgba, selection_rgba};
        let mut out = Vec::new();
        if let Some(d) = &self.drag {
            let strokes = match motion(d) {
                Some(t) => self
                    .ghost
                    .iter()
                    .map(|l| l.iter().map(|q| t.point(*q)).collect())
                    .collect(),
                None => self.stretch_line(d).into_iter().collect(),
            };
            out.push(Overlaid {
                strokes,
                width: 2.0,
                rgba: preview_rgba(),
            });
        }
        if let Some(m) = &self.marquee {
            out.push(Overlaid {
                strokes: m.strokes(px_per_mm),
                width: 1.5,
                rgba: preview_rgba(),
            });
        }
        if matches!(self.tool, Tool::Select) && self.drag.is_none() {
            let r = SIZE_PX / 2.0 / px_per_mm.max(1e-9);
            let strokes = self
                .selection_handles()
                .iter()
                .map(|h| crate::handles::marker(h, r))
                .collect();
            out.push(Overlaid {
                strokes,
                width: 2.0,
                rgba: selection_rgba(),
            });
        }
        out.extend(self.issue_overlay(px_per_mm));
        out.extend(self.demolition.clone());
        out.extend(self.demolish_cursor(px_per_mm));
        out.extend(self.keyboard_overlay(px_per_mm));
        out.retain(|o| !o.strokes.is_empty());
        out
    }

    /// Repère de la remarque ouverte (S14.17/REQ-06) : une cible, si son niveau est affiché.
    fn issue_overlay(&self, px_per_mm: f64) -> Option<Overlaid> {
        let m = self.issue_mark.as_ref()?;
        let shown = {
            let ws = self.ws();
            let p = &ws.doc(&m.doc).ok()?.project;
            let v = plancraft_commands::view::view(&ws, &m.doc, crate::PLAN_VIEW).ok()?;
            !v.shows_roofs(p) && v.active_level(p) == Some(m.level)
        };
        if !shown || self.doc.as_deref() != Some(&m.doc) {
            return None;
        }
        let r = ISSUE_PX / px_per_mm.max(1e-9);
        let at = |x: f64, y: f64| [m.point[0] + r * x, m.point[1] + r * y];
        let ring = (0..=32)
            .map(|k| f64::from(k) * std::f64::consts::TAU / 32.0)
            .map(|a| at(a.cos(), a.sin()))
            .collect();
        Some(Overlaid {
            strokes: vec![
                ring,
                vec![at(-1.5, 0.0), at(1.5, 0.0)],
                vec![at(0.0, -1.5), at(0.0, 1.5)],
            ],
            width: 3.0,
            rgba: plancraft_render::interactive::selection_rgba(),
        })
    }

    /// Mur étiré : de l'extrémité fixe au point visé.
    fn stretch_line(&self, d: &Drag) -> Option<Vec<[f64; 2]>> {
        if d.handle.role.as_deref() != Some("stretch") {
            return None;
        }
        let id: ProjectId = serde_json::from_value(d.handle.input["wall_id"].clone()).ok()?;
        let to: [f64; 2] = serde_json::from_value(d.value()).ok()?;
        self.project_of_doc(|p| {
            let w = p
                .levels
                .iter()
                .flat_map(|l| &l.walls)
                .find(|w| w.id == id)?;
            let fixed = if d.handle.field == "start" {
                w.end
            } else {
                w.start
            };
            Some(vec![fixed, to])
        })?
    }

    /// Touches de l'ensemble sélectionné : Suppr (REQ-14), flèches et `r` quand la sélection
    /// n'est pas faite que d'objets de bibliothèque ([`Desktop::key`] s'en charge alors).
    pub(crate) fn selection_key(&mut self, key: &str) -> Result<bool, UiError> {
        if self.selected_ids().is_empty() {
            return Ok(false);
        }
        if matches!(key, "Delete" | "Backspace") {
            return self.edit_action("delete").map(|_| true);
        }
        let ids = self.selected_ids();
        if self.selected_objects().len() == ids.len() {
            return Ok(false);
        }
        let v = match key {
            "ArrowLeft" => [-NUDGE_MM, 0.0],
            "ArrowRight" => [NUDGE_MM, 0.0],
            "ArrowUp" => [0.0, NUDGE_MM],
            "ArrowDown" => [0.0, -NUDGE_MM],
            "r" | "R" => {
                let Some(h) = self
                    .edit_handles()
                    .into_iter()
                    .find(|h| h.kind == HandleKind::Rotate)
                else {
                    return Ok(false);
                };
                let mut input = h.input;
                let sign = if key == "r" { 1.0 } else { -1.0 };
                input.insert("angle_deg".into(), json!(sign * ROTATE_STEP_DEG));
                self.execute(&h.command, Value::Object(input))?;
                return Ok(true);
            }
            _ => return Ok(false),
        };
        let doc = self.doc_or_err()?;
        let ids = self
            .project_of_doc(|p| movable(p, &ids))
            .unwrap_or_default();
        if ids.is_empty() {
            return Ok(false);
        }
        self.execute("edit.move", json!({ "doc": doc, "ids": ids, "vector": v }))?;
        Ok(true)
    }

    /// Menu contextuel de la sélection au pixel `px` (REQ-11). Un élément hors de la sélection
    /// devient la sélection ; rien sous le pointeur et rien de choisi : menu vide.
    pub fn context_menu(&mut self, px: [f64; 2]) -> Result<Vec<MenuEntry>, UiError> {
        if self.doc.is_none()
            || self.drag.is_some()
            || !matches!(self.tool, Tool::Select)
            || self.elsewhere(px)
        {
            self.touch.aimed();
            return Ok(Vec::new());
        }
        let hit = self.pick_unlocked(px);
        self.touch.aimed();
        if let Some(id) = hit {
            let ids = self.selected_ids();
            // Une pièce sous un ensemble choisi ne le remplace pas.
            let room = self
                .project_of_doc(|p| {
                    let mut rooms = p.levels.iter().flat_map(|l| &l.rooms);
                    rooms.any(|r| r.id == id)
                })
                .unwrap_or(false);
            if !ids.contains(&id) && !(room && !ids.is_empty()) {
                let doc = self.doc_or_err()?;
                self.execute(
                    "selection.set",
                    json!({ "doc": doc, "object_ids": [id], "mode": "replace" }),
                )?;
            }
        }
        let ids = self.selected_ids();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let (copy, delete, phased) = self
            .project_of_doc(|p| {
                (
                    !copyable(p, &ids).is_empty(),
                    !deletable(p, &ids).is_empty()
                        || !defects(p, &ids).is_empty()
                        || !dimensions(p, &ids).is_empty(),
                    !crate::renovation::phased(p, &ids).is_empty(),
                )
            })
            .unwrap_or_default();
        let translate = |key: &str, params: Value| {
            plancraft_commands::i18n::translate(&self.lang, key, &object(params))
        };
        let entry = |id: &str, shortcut: Option<&str>, enabled| MenuEntry {
            id: id.to_owned(),
            label: translate(&format!("edit-menu-{id}"), json!({})),
            shortcut: shortcut.map(str::to_owned),
            enabled,
            children: Vec::new(),
        };
        // Marquer comme existant ou comme neuf (S24.19/REQ-06).
        let mark = |created: &str| MenuEntry {
            id: format!("{MARK_ACTION}{created}"),
            label: translate(&format!("renovation-mark-{created}"), json!({})),
            shortcut: None,
            enabled: phased,
            children: Vec::new(),
        };
        let mut array = entry("array", None, copy);
        array.children = ARRAY_COUNTS
            .iter()
            .map(|n| MenuEntry {
                id: format!("array:{n}"),
                label: translate("edit-menu-array-count", json!({ "count": n })),
                shortcut: None,
                enabled: copy,
                children: Vec::new(),
            })
            .collect();
        Ok(vec![
            entry("duplicate", Some("CmdOrCtrl+D"), copy),
            entry("mirror", None, copy),
            array,
            entry("delete", Some("Delete"), delete),
            mark("existing"),
            mark("new"),
            entry("properties", None, true),
        ])
    }

    /// Action du menu contextuel ou d'un raccourci : `copy` (Ctrl+C), `paste` (Ctrl+V),
    /// `duplicate` (Ctrl+D), `delete` (Suppr), `mirror`, `array:<n>`, `properties`,
    /// `phase:existing`, `phase:new`.
    pub fn edit_action(&mut self, action: &str) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        let ids = self.selected_ids();
        if !matches!(action, "paste" | "copy" | "properties") {
            self.show_edited(&ids)?;
        }
        let copied = || {
            self.project_of_doc(|p| copyable(p, &ids))
                .unwrap_or_default()
        };
        match action {
            "paste" => return self.paste(&doc),
            _ if ids.is_empty() => return Ok(()),
            "copy" => {
                let ids = copied();
                if !ids.is_empty() {
                    self.execute("edit.copy", json!({ "doc": doc, "ids": ids }))?;
                }
            }
            "duplicate" => {
                let ids = copied();
                if !ids.is_empty() {
                    let out = self.execute(
                        "edit.duplicate",
                        json!({ "doc": doc, "ids": ids, "offset": COPY_OFFSET }),
                    )?;
                    self.select_created(&doc, &out)?;
                }
            }
            "delete" => {
                let (ids, defects, dimensions) = self
                    .project_of_doc(|p| (deletable(p, &ids), defects(p, &ids), dimensions(p, &ids)))
                    .unwrap_or_default();
                if defects.is_empty() && dimensions.is_empty() {
                    if !ids.is_empty() {
                        self.execute("edit.delete", json!({ "doc": doc, "ids": ids }))?;
                    }
                    return Ok(());
                }
                // Un désordre (S24.19) ou une cote a sa propre commande : groupées, elles
                // s'annulent en une fois (S24.17/REQ-14).
                let label = plancraft_commands::i18n::translate(
                    &self.lang,
                    "edit-menu-delete",
                    &Map::new(),
                );
                self.execute("history.begin_group", json!({ "doc": doc, "label": label }))?;
                let done = self.delete_all(&doc, &ids, &defects, &dimensions);
                self.execute("history.end_group", json!({ "doc": doc }))?;
                done?;
            }
            "mirror" => {
                let ids = copied();
                self.start_edit_tool(
                    MIRROR_TOOL,
                    "edit.mirror",
                    "axis",
                    json!({ "ids": ids, "copy": false }),
                );
            }
            "properties" => {
                let mut layout = self.layout()?;
                show_inspector(&mut layout);
                self.execute("ui.layout.set", layout)?;
            }
            a if a.starts_with(MARK_ACTION) => self.mark_phase(&a[MARK_ACTION.len()..])?,
            a => {
                let Some(count) = a.strip_prefix("array:").and_then(|n| n.parse::<u32>().ok())
                else {
                    return Ok(());
                };
                let ids = copied();
                self.start_edit_tool(
                    ARRAY_TOOL,
                    "edit.array",
                    "step",
                    json!({ "ids": ids, "kind": "linear", "count": count }),
                );
            }
        }
        Ok(())
    }

    /// Supprime les cotes `dimensions`, les désordres `defects`, puis les éléments `ids` ;
    /// s'arrête au premier refus. Les cotes d'abord : celles d'un mur supprimé partent avec lui.
    fn delete_all(
        &mut self,
        doc: &str,
        ids: &[ProjectId],
        defects: &[ProjectId],
        dimensions: &[ProjectId],
    ) -> Result<(), UiError> {
        for id in dimensions {
            self.execute(
                "dimension.delete",
                json!({ "doc": doc, "dimension_id": id }),
            )?;
        }
        for id in defects {
            self.execute("defect.delete", json!({ "doc": doc, "defect_id": id }))?;
        }
        if !ids.is_empty() {
            self.execute("edit.delete", json!({ "doc": doc, "ids": ids }))?;
        }
        Ok(())
    }

    /// Outil à deux points sur la sélection : axe de symétrie ou pas du réseau.
    fn start_edit_tool(
        &mut self,
        id: &'static str,
        command: &'static str,
        field: &str,
        params: Value,
    ) {
        if params["ids"].as_array().is_none_or(|i| i.is_empty()) {
            return;
        }
        let segment = plancraft_commands::tools::Gesture::Segment;
        let mut t = gesture::GestureTool::new(id, command, segment, vec![field.to_owned()]);
        t.params = object(params);
        t.unit = self.length_unit();
        self.aim(&mut t);
        self.tool = Tool::Gesture(Box::new(t));
        self.share_tool(None);
    }

    /// Colle le presse-papiers, centré sur le curseur (REQ-10), et sélectionne les copies.
    fn paste(&mut self, doc: &str) -> Result<(), UiError> {
        let clip = self
            .registry
            .execute("edit.clipboard", json!({}), &mut self.ws())
            .map(|o| o.output)
            .unwrap_or_default();
        let bbox: Option<[f64; 4]> = serde_json::from_value(clip["bbox"].clone()).ok();
        let offset = match (self.cursor, bbox) {
            (Some(c), Some(b)) => [c[0] - (b[0] + b[2]) / 2.0, c[1] - (b[1] + b[3]) / 2.0]
                .map(|v| (v * 100.0).round() / 100.0),
            _ => COPY_OFFSET,
        };
        let mut input = json!({ "doc": doc, "offset": offset });
        if let Some(level) = self.active_level() {
            input["level_id"] = json!(level);
        }
        let out = self.execute("edit.paste", input)?;
        let created: Vec<ProjectId> =
            serde_json::from_value(out["created"].clone()).unwrap_or_default();
        self.show_edited(&created)?;
        self.select_created(doc, &out)
    }

    /// Le plan de toiture ne dessine pas certains des objets `ids` : montre leur niveau avant de
    /// les modifier (S24.23).
    fn show_edited(&mut self, ids: &[ProjectId]) -> Result<(), UiError> {
        if !self.roof_plan() {
            return Ok(());
        }
        let level = self.project_of_doc(|p| {
            let roof = |id| p.levels.iter().any(|l| l.roofs.iter().any(|r| r.id == id));
            plancraft_commands::visibility::objects(p)
                .iter()
                .find(|(id, level, _)| level.is_some() && ids.contains(id) && !roof(*id))
                .and_then(|(_, level, _)| *level)
        });
        match level.flatten() {
            Some(level) => self.set_level(level),
            None => Ok(()),
        }
    }

    /// Sélectionne les éléments créés par une copie.
    pub(crate) fn select_created(&mut self, doc: &str, out: &Value) -> Result<(), UiError> {
        if out["created"].as_array().is_none_or(|c| c.is_empty()) {
            return Ok(());
        }
        self.execute(
            "selection.set",
            json!({ "doc": doc, "object_ids": out["created"], "mode": "replace" }),
        )?;
        Ok(())
    }
}

/// Ouvre le panneau des propriétés à sa place, ou à droite s'il était fermé, et l'active.
fn show_inspector(layout: &mut Value) {
    const PANEL: &str = "inspector";
    let slot = layout["slots"]
        .as_object()
        .and_then(|s| {
            s.iter()
                .find(|(_, ids)| ids.as_array().is_some_and(|i| i.iter().any(|x| x == PANEL)))
                .map(|(k, _)| k.clone())
        })
        .unwrap_or_else(|| {
            if let Some(ids) = layout["slots"]["right"].as_array_mut() {
                ids.insert(0, PANEL.into());
            } else {
                layout["slots"]["right"] = json!([PANEL]);
            }
            "right".to_owned()
        });
    layout["active"][slot.as_str()] = PANEL.into();
}
