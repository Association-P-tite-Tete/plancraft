//! Outil Croquis (S14.16) : un trait à main levée, la proposition de `sketch.recognize`, puis
//! Valider (la commande proposée, avec les valeurs affichées) ou Refaire.

use plancraft_commands::i18n;
use plancraft_model::snap::SnapSettings;
use plancraft_model::ProjectId;
use serde_json::{json, Map, Value};

use crate::{Desktop, Tool, UiError};

/// Nom de l'outil et de sa commande.
pub const SKETCH_TOOL: &str = "sketch";
const RECOGNIZE: &str = "sketch.recognize";

/// Accroche à l'écran, en pixels de référence : au-delà de cette distance vue, une extrémité de
/// mur est trop loin pour être visée, même à moins de 150 mm.
const SNAP_PX: f64 = 24.0;
/// Trait plus court à l'écran : un simple appui, sans effet.
const TAP_PX: f64 = 6.0;

/// Mur ou cloison proposé.
#[derive(Debug, Clone, PartialEq)]
struct Proposal {
    command: String,
    input: Value,
    points: [[f64; 2]; 2],
    length_mm: f64,
    /// L'arrivée est posée sur un mur et non le départ : c'est elle qui reste en place.
    end_fixed: bool,
    /// Projet et niveau du trait : la proposition ne vaut que pour eux.
    doc: String,
    level: ProjectId,
    /// Extrémités de mur que le segment rejoint.
    supports: Vec<[f64; 2]>,
    /// Réglages d'accrochage appliqués au trait.
    magnet: SnapSettings,
}

#[derive(Debug, Clone, Default)]
pub struct SketchTool {
    pub params: Map<String, Value>,
    /// Trait reconnu, en mm.
    stroke: Vec<[f64; 2]>,
    /// Trait en cours, en mm ; vide, aucun.
    draft: Vec<[f64; 2]>,
    /// Le trait en cours a dépassé l'appui : il prend la place de la proposition, qui revient s'il
    /// est abandonné.
    drawn: bool,
    proposal: Option<Proposal>,
    /// Longueur tapée à la place de celle du trait, en mm.
    typed: Option<f64>,
}

impl SketchTool {
    pub fn new(params: Map<String, Value>) -> Self {
        Self {
            params,
            ..Self::default()
        }
    }

    /// Trait à dessiner, en mm.
    pub fn stroke(&self) -> &[[f64; 2]] {
        if self.drawn {
            &self.draft
        } else {
            &self.stroke
        }
    }

    /// Proposition montrée : un trait en cours la cache.
    fn shown(&self) -> Option<&Proposal> {
        self.proposal.as_ref().filter(|_| !self.drawn)
    }

    /// Une proposition attend Valider ou Refaire.
    pub fn proposed(&self) -> bool {
        self.shown().is_some()
    }

    /// Un trait est en cours, ou une proposition attend.
    pub fn started(&self) -> bool {
        !self.draft.is_empty() || self.proposal.is_some()
    }

    /// Longueur proposée, en mm.
    pub fn length(&self) -> Option<f64> {
        self.shown().map(|p| p.length_mm)
    }

    /// Segment proposé.
    pub fn segment(&self) -> Option<[[f64; 2]; 2]> {
        self.shown().map(|p| p.points)
    }

    /// Refaire : efface le trait et la proposition (REQ-07).
    pub fn clear(&mut self) {
        *self = Self::new(std::mem::take(&mut self.params));
    }

    /// Abandonne le trait en cours ; la proposition d'avant revient.
    fn drop_draft(&mut self) {
        self.draft.clear();
        self.drawn = false;
    }

    fn resize(&mut self, mm: f64) {
        let Some(p) = &mut self.proposal else {
            return;
        };
        let [a, b] = p.points;
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        p.points = if p.end_fixed {
            [[b[0] - mm * u[0], b[1] - mm * u[1]], b]
        } else {
            [a, [a[0] + mm * u[0], a[1] + mm * u[1]]]
        };
        p.input["points"] = json!(p.points);
        p.length_mm = mm;
        self.typed = Some(mm);
    }
}

impl Desktop {
    fn sketch(&self) -> Option<&SketchTool> {
        match &self.tool {
            Tool::Sketch(t) => Some(t),
            _ => None,
        }
    }

    fn sketch_mut(&mut self) -> Option<&mut SketchTool> {
        match &mut self.tool {
            Tool::Sketch(t) => Some(t),
            _ => None,
        }
    }

    /// Bouton enfoncé ou stylet posé : un trait commence. Il ne remplace la proposition qu'au-delà
    /// d'un appui, puis pour de bon une fois levé : un toucher ou un pincement la laisse.
    pub(crate) fn sketch_down(&mut self, px: [f64; 2]) {
        let world = self.to_world(px);
        if let (Some(t), Some(p)) = (self.sketch_mut(), world) {
            t.draft = vec![p];
            t.drawn = false;
        }
    }

    pub(crate) fn sketch_move(&mut self, world: [f64; 2]) {
        let tap = TAP_PX * self.touch.scale() / self.px_per_mm();
        let Some(t) = self.sketch_mut() else {
            return;
        };
        let Some(first) = t.draft.first().copied() else {
            return;
        };
        t.drawn |= (world[0] - first[0]).hypot(world[1] - first[1]) > tap;
        if t.draft.last() != Some(&world) {
            t.draft.push(world);
        }
    }

    /// Trait terminé : il est reconnu, ou effacé avec la raison (REQ-08).
    pub(crate) fn sketch_up(&mut self, px: [f64; 2]) -> Result<(), UiError> {
        let [w, h] = self.area.map(f64::from);
        if !(0.0..=w).contains(&px[0]) || !(0.0..=h).contains(&px[1]) {
            self.sketch_cancel();
            return Ok(());
        }
        if let Some(world) = self.to_world(px) {
            self.sketch_move(world);
        }
        let Some(t) = self.sketch_mut() else {
            return Ok(());
        };
        if !t.drawn {
            t.drop_draft();
            return Ok(());
        }
        let stroke = std::mem::take(&mut t.draft);
        t.clear();
        t.stroke = stroke;
        self.sketch_recognize()
    }

    /// Geste interrompu (deuxième doigt, contact ou bouton levé hors de la vue) : le trait s'efface.
    pub(crate) fn sketch_cancel(&mut self) {
        if let Some(t) = self.sketch_mut() {
            t.drop_draft();
        }
    }

    /// Projet changé ailleurs que par le trait : la proposition d'un autre niveau s'efface ; elle se
    /// recalcule depuis le trait si son mur d'appui a bougé ou disparu, ou si l'accrochage change.
    pub(crate) fn sketch_sync(&mut self) {
        let Some(p) = self.sketch().and_then(|t| t.proposal.as_ref()) else {
            return;
        };
        if self.doc.as_ref() != Some(&p.doc) || self.active_level() != Some(p.level) {
            if let Some(t) = self.sketch_mut() {
                t.clear();
            }
            return;
        }
        let changed = self.project_of_doc(|project| project.snap != p.magnet);
        let ends = if p.supports.is_empty() {
            Vec::new()
        } else {
            plancraft_commands::sketch::wall_ends(&self.ws(), &p.doc, p.level)
        };
        if changed == Some(true) || !p.supports.iter().all(|s| ends.contains(s)) {
            // Refusé, le trait est déjà effacé.
            let _ = self.sketch_recognize();
        }
    }

    /// Demande à `sketch.recognize` le segment du trait, avec les réglages de la barre.
    pub(crate) fn sketch_recognize(&mut self) -> Result<(), UiError> {
        let (doc, level) = (self.doc_or_err()?, self.active_level());
        let Some(level) = level else {
            return Ok(());
        };
        let snap = SNAP_PX * self.touch.scale() / self.px_per_mm();
        let suspended = self.snap_suspended;
        let magnet = self.project_of_doc(|p| p.snap.clone()).unwrap_or_default();
        let Some(t) = self.sketch().filter(|t| !t.stroke.is_empty()) else {
            return Ok(());
        };
        let typed = t.typed;
        let mut input = Value::Object(t.params.clone());
        input["doc"] = json!(doc);
        input["level_id"] = json!(level);
        input["points"] = json!(t.stroke);
        input["snap"] = json!(if suspended {
            0.0
        } else {
            snap.min(plancraft_commands::sketch::RECOGNIZE_SNAP)
        });
        let out = self.execute(RECOGNIZE, input);
        let Some(t) = self.sketch_mut() else {
            return Ok(());
        };
        let out = match out {
            Ok(out) => out,
            Err(e) => {
                t.clear();
                return Err(e);
            }
        };
        let snapped = |end: &str| out["snapped"][end] == true;
        let points: [[f64; 2]; 2] =
            serde_json::from_value(out["input"]["points"].clone()).unwrap_or_default();
        let supports = [("start", points[0]), ("end", points[1])];
        t.proposal = Some(Proposal {
            command: out["command"].as_str().unwrap_or_default().to_owned(),
            points,
            doc,
            level,
            magnet,
            supports: supports
                .into_iter()
                .filter(|(end, _)| snapped(end))
                .map(|(_, p)| p)
                .collect(),
            length_mm: out["length_mm"].as_f64().unwrap_or_default(),
            end_fixed: snapped("end") && !snapped("start"),
            input: out["input"].clone(),
        });
        if let Some(mm) = typed {
            t.resize(mm);
        }
        Ok(())
    }

    /// Longueur tapée dans la barre de commande : l'extrémité accrochée à un mur reste en place.
    pub(crate) fn sketch_length(&mut self, text: &str) -> Result<(), UiError> {
        let mm = plancraft_render::tools::parse_length(text, self.length_unit())
            .filter(|mm| *mm > 0.0)
            .ok_or_else(|| {
                self.ui_error(
                    "invalid_length",
                    "commandbar-invalid-length",
                    json!({ "text": text }),
                )
            })?;
        match self.sketch_mut().filter(|t| t.proposed()) {
            Some(t) => {
                t.resize(mm);
                Ok(())
            }
            None => Err(self.ui_error("no_segment", "commandbar-no-segment", json!({}))),
        }
    }

    /// Valider : la commande proposée, avec les valeurs affichées (REQ-06).
    pub(crate) fn sketch_accept(&mut self) -> Result<(), UiError> {
        let Some(p) = self.sketch().and_then(|t| t.proposal.clone()) else {
            return Ok(());
        };
        let mut input = p.input;
        self.apply_defaults(&p.command, &mut input);
        self.pose(SKETCH_TOOL, &p.command, input)?;
        if let Some(t) = self.sketch_mut() {
            t.clear();
        }
        Ok(())
    }

    /// Entrée valide, Échap refait ; sans rien à refaire, Échap quitte l'outil.
    pub(crate) fn sketch_key(&mut self, key: &str) -> Result<(), UiError> {
        let started = self.sketch().is_some_and(SketchTool::started);
        match key {
            "Enter" => return self.sketch_accept(),
            "Escape" if !started => self.select_tool(),
            // Trait en cours : lui seul s'abandonne.
            "Escape" if self.sketch().is_some_and(|t| t.drawn) => self.sketch_cancel(),
            "Escape" | "Backspace" => {
                if let Some(t) = self.sketch_mut() {
                    t.clear();
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Segment proposé et sa longueur, écrits comme l'aperçu d'une proposition.
    pub(crate) fn sketch_drawing(&self) -> Option<([[f64; 2]; 2], String)> {
        let t = self.sketch()?;
        let [a, b] = t.segment()?;
        let text =
            plancraft_commands::view::format_length(t.length()?, self.length_unit(), &self.lang);
        Some(([a, b], text))
    }

    /// La proposition double un mur du niveau : dit dans la barre, sans empêcher de valider.
    pub(crate) fn sketch_note(&self) -> Option<String> {
        let p = self.sketch()?.shown()?;
        let doubled = self.project_of_doc(|project| {
            plancraft_commands::sketch::already_built(project, p.level, p.points)
        })?;
        doubled.then(|| i18n::translate(&self.lang, "sketch-overlap", &Default::default()))
    }

    /// Les angles du trait se calent sur ceux du projet : montré et changé dans la barre.
    pub(crate) fn sketch_angles(&self) -> Option<bool> {
        self.sketch()?;
        self.project_of_doc(|p| p.snap.modes.angle)
    }

    pub(crate) fn sketch_hint(&self) -> Option<&'static str> {
        let t = self.sketch()?;
        Some(if t.proposed() {
            "sketch-hint-check"
        } else {
            "sketch-hint-draw"
        })
    }

    /// Niveau actif, obligatoire pour prendre l'outil.
    pub(crate) fn sketch_tool(&self, params: Map<String, Value>) -> Result<Tool, UiError> {
        self.doc_or_err()?;
        if self.active_level().is_none() {
            return Err(UiError {
                code: "level_not_found".into(),
                message: i18n::translate(&self.lang, "app-no-level", &Default::default()),
                path: None,
            });
        }
        Ok(Tool::Sketch(Box::new(SketchTool::new(params))))
    }
}
