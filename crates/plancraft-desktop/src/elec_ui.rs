//! Électricité à la souris (S24.8) : accroche des appareils muraux, outil Liaison et tracé des
//! liaisons, surlignage d'un circuit.
//!
//! Rien ici ne modifie le projet : l'accroche ajoute `wall_id` à l'entrée de `elec.place`
//! (REQ-02) ou propose une face en aperçu (REQ-03) ; l'outil Liaison rassemble une commande et
//! ses points puis appelle `elec.link` une fois (REQ-05). Les seuils d'accroche sont ceux de la
//! commande (`SNAP_ATTACH_DISTANCE`, `SNAP_SUGGEST_DISTANCE`, décision de Cédric en S08.1).

use plancraft_commands::elec::{self, Mounting, SNAP_ATTACH_DISTANCE, SNAP_SUGGEST_DISTANCE};
use plancraft_model::{ElecKind, Project, ProjectId};
use serde_json::{Map, Value};

/// Commande des outils d'appareils.
pub const PLACE: &str = "elec.place";
/// Identifiant de l'outil Liaison (clé `tool-elec-link`).
pub const LINK_TOOL: &str = "elec-link";
/// Points d'un arc de liaison (REQ-07).
const ARC_STEPS: usize = 16;
/// Flèche d'un arc, en fraction de la corde.
const ARC_BULGE: f64 = 0.2;

/// Sorte d'appareil des paramètres d'un outil `elec.place`.
pub fn kind(params: &Map<String, Value>) -> Option<ElecKind> {
    serde_json::from_value(params.get("kind")?.clone()).ok()
}

/// L'appareil se pose au mur.
pub fn wall_mounted(kind: ElecKind) -> bool {
    elec::entry(kind).mounting == Mounting::Wall
}

/// Champ rempli par une longueur tapée avant le clic (REQ-04) : `height` au mur, `suspension`
/// au plafond (la hauteur y suit le plafond, la commande refuse `height`).
pub fn typed_field(kind: ElecKind) -> &'static str {
    if wall_mounted(kind) {
        "height"
    } else {
        "suspension"
    }
}

/// Accroche proposée pour un appareil mural au point `p` du niveau `level_id`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WallHint {
    /// Face à moins de 200 mm : `elec.place` reçoit ce mur (REQ-02).
    Attach(ProjectId),
    /// Face entre 200 et 500 mm : pied de la ligne d'attache proposée, en aperçu (REQ-03).
    Suggest(ProjectId, [f64; 2]),
    None,
}

/// Accroche du point `p` d'après la face de mur la plus proche du niveau.
pub fn wall_hint(p: &Project, level_id: ProjectId, point: [f64; 2]) -> WallHint {
    let Some(level) = p.levels.iter().find(|l| l.id == level_id) else {
        return WallHint::None;
    };
    match elec::nearest_face(level, &p.wall_types, point, None) {
        Some((d, a, _)) if d <= SNAP_ATTACH_DISTANCE => WallHint::Attach(a.wall_id),
        Some((d, a, q)) if d <= SNAP_SUGGEST_DISTANCE => WallHint::Suggest(a.wall_id, q),
        _ => WallHint::None,
    }
}

/// Outil Liaison (REQ-05, REQ-06) : la commande cliquée d'abord, puis les points qu'elle pilote ;
/// Entrée appelle `elec.link` une fois.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinkTool {
    pub control: Option<ProjectId>,
    pub targets: Vec<ProjectId>,
}

impl LinkTool {
    /// Clic sur l'appareil `id` : la commande s'il n'y en a pas encore, sinon un point de plus
    /// (un second clic sur un point le retire).
    pub fn click(&mut self, id: ProjectId) {
        match self.control {
            None => self.control = Some(id),
            Some(c) if c == id => {}
            Some(_) => {
                if let Some(i) = self.targets.iter().position(|t| *t == id) {
                    self.targets.remove(i);
                } else {
                    self.targets.push(id);
                }
            }
        }
    }

    /// Entrée de `elec.link`, si la commande et au moins un point sont choisis.
    pub fn input(&self, doc: &str) -> Option<Value> {
        let control = self.control?;
        (!self.targets.is_empty()).then(
            || serde_json::json!({ "doc": doc, "control_id": control, "target_ids": self.targets }),
        )
    }

    /// Liaison refusée (REQ-06) : la commande reste choisie, les points sont à refaire.
    pub fn refused(&mut self) {
        self.targets.clear();
    }

    /// Liaison faite : l'outil repart de zéro.
    pub fn done(&mut self) {
        self.control = None;
        self.targets.clear();
    }

    /// Retour arrière : le dernier point, puis la commande.
    pub fn back(&mut self) {
        if self.targets.pop().is_none() {
            self.control = None;
        }
    }

    /// Appareils choisis, à surligner.
    pub fn picked(&self) -> Vec<ProjectId> {
        self.control.iter().chain(&self.targets).copied().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.control.is_none()
    }
}

/// L'objet `id` est un appareil électrique du projet.
pub fn is_device(p: &Project, id: ProjectId) -> bool {
    plancraft_commands::elec_link::device(p, id).is_some()
}

/// Liaisons du niveau `level_id` en arcs (REQ-07), de la commande vers le point commandé, en mm.
pub fn link_arcs(p: &Project, level_id: ProjectId) -> Vec<Vec<[f64; 2]>> {
    let Some(level) = p.levels.iter().find(|l| l.id == level_id) else {
        return Vec::new();
    };
    let at = |id: ProjectId| {
        level
            .electrical_devices
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.point)
    };
    plancraft_commands::elec_link::live_links(p)
        .filter_map(|k| Some(arc(at(k.control_id)?, at(k.target_id)?)))
        .collect()
}

/// Arc de `a` à `b`, bombé à gauche de la corde.
pub fn arc(a: [f64; 2], b: [f64; 2]) -> Vec<[f64; 2]> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let mid = [
        (a[0] + b[0]) / 2.0 - dy * ARC_BULGE,
        (a[1] + b[1]) / 2.0 + dx * ARC_BULGE,
    ];
    // Courbe de Bézier quadratique dont le sommet passe par `mid` : contrôle à 2·mid − (a+b)/2.
    let c = [
        2.0 * mid[0] - (a[0] + b[0]) / 2.0,
        2.0 * mid[1] - (a[1] + b[1]) / 2.0,
    ];
    (0..=ARC_STEPS)
        .map(|i| {
            let t = i as f64 / ARC_STEPS as f64;
            let u = 1.0 - t;
            [
                u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0],
                u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1],
            ]
        })
        .collect()
}

/// Couleur du métier Électricité (jeton `trade.electricity`), pour les liaisons.
pub fn link_rgba() -> [u8; 4] {
    plancraft_commands::theme::rgba(
        "trade.electricity",
        plancraft_commands::theme::Resolved::Light,
    )
    .expect("jeton trade.electricity")
}

impl crate::Desktop {
    /// Mur d'accroche d'un appareil mural posé par l'entrée `params` de `elec.place`, à moins de
    /// 200 mm (REQ-02).
    pub(crate) fn elec_attach(&self, params: &Map<String, Value>) -> Option<ProjectId> {
        kind(params).filter(|k| wall_mounted(*k))?;
        let point: [f64; 2] = serde_json::from_value(params.get("point")?.clone()).ok()?;
        let level = self.active_level()?;
        let doc = self.doc.clone()?;
        let ws = self.ws();
        match wall_hint(&ws.doc(&doc).ok()?.project, level, point) {
            WallHint::Attach(w) => Some(w),
            _ => None,
        }
    }

    /// Accroche proposée sous le curseur, outil d'appareil mural actif (REQ-03) : du curseur
    /// au pied de la ligne d'attache sur la face, en mm.
    pub fn elec_suggestion(&self) -> Option<Vec<[f64; 2]>> {
        let crate::Tool::Gesture(t) = &self.tool else {
            return None;
        };
        if t.command != PLACE || !kind(&t.params).is_some_and(wall_mounted) {
            return None;
        }
        let cursor = self.cursor?;
        let level = self.active_level()?;
        let doc = self.doc.clone()?;
        let ws = self.ws();
        match wall_hint(&ws.doc(&doc).ok()?.project, level, cursor) {
            WallHint::Suggest(_, q) => Some(vec![cursor, q]),
            _ => None,
        }
    }

    /// Liaisons du niveau actif en arcs (mm), outil Liaison actif seulement (REQ-07).
    pub fn link_arcs(&self) -> Vec<Vec<[f64; 2]>> {
        if !matches!(self.tool, crate::Tool::Link(_)) {
            return Vec::new();
        }
        let (Some(level), Some(doc)) = (self.active_level(), self.doc.clone()) else {
            return Vec::new();
        };
        let ws = self.ws();
        ws.doc(&doc)
            .map(|d| link_arcs(&d.project, level))
            .unwrap_or_default()
    }

    /// Entrée avec l'outil Liaison : un seul `elec.link` (REQ-05) ; refusé, la commande reste
    /// choisie et le message est traduit (REQ-06).
    pub(crate) fn link_finish(&mut self) -> Result<(), crate::UiError> {
        let crate::Tool::Link(t) = &self.tool else {
            return Ok(());
        };
        let doc = self.doc_or_err()?;
        let Some(input) = t.input(&doc) else {
            return Ok(());
        };
        let out = self.execute("elec.link", input);
        if let crate::Tool::Link(t) = &mut self.tool {
            match &out {
                Ok(_) => t.done(),
                Err(_) => t.refused(),
            }
        }
        out.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liaison_commande_puis_points() {
        let ids: Vec<ProjectId> = (1..=3u128).map(ProjectId::from_u128).collect();
        let mut t = LinkTool::default();
        assert!(t.input("d").is_none());
        t.click(ids[0]);
        t.click(ids[0]);
        assert!(t.input("d").is_none());
        t.click(ids[1]);
        t.click(ids[2]);
        let v = t.input("d").expect("entrée");
        assert_eq!(v["target_ids"].as_array().map(Vec::len), Some(2));
        t.click(ids[2]);
        assert_eq!(t.targets, vec![ids[1]]);
        t.refused();
        assert_eq!(t.control, Some(ids[0]));
        assert!(t.targets.is_empty());
    }

    #[test]
    fn arc_part_et_arrive_aux_appareils() {
        let a = arc([0.0, 0.0], [1000.0, 0.0]);
        assert_eq!(a.len(), ARC_STEPS + 1);
        assert_eq!(a[0], [0.0, 0.0]);
        assert_eq!(a[ARC_STEPS], [1000.0, 0.0]);
        // Sommet bombé à gauche de la corde.
        assert!((a[ARC_STEPS / 2][1] - 200.0).abs() < 1e-9);
    }
}
