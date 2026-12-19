//! Outils du métier Structure à la souris (S24.5) : reprise du contour d'une pièce (Maj+clic),
//! niveaux par défaut de l'escalier et lecture de son contrôle pendant l'aperçu.
//!
//! Les seuils de l'escalier ne sont jamais dans l'interface : le contrôle vient de `stair.check`
//! exécuté sur une copie du document (`structure_ui::stair_preview`).

use plancraft_model::{Project, ProjectId};
use serde_json::Value;

/// Commandes dont l'outil prend un contour, que Maj+clic peut reprendre d'une pièce (REQ-02).
pub const OUTLINE_COMMANDS: &[&str] = &["slab.create", "slab_opening.create"];

/// Niveau immédiatement au-dessus de `active` (altitude la plus basse parmi les plus hautes),
/// arrivée par défaut d'un escalier (REQ-07) ; `None` sur le niveau le plus haut (REQ-14).
pub fn upper_level(p: &Project, active: ProjectId) -> Option<ProjectId> {
    let here = p.levels.iter().find(|l| l.id == active)?.elevation;
    p.levels
        .iter()
        .filter(|l| l.elevation > here)
        .min_by(|a, b| a.elevation.total_cmp(&b.elevation))
        .map(|l| l.id)
}

/// Contrôle `id` (`riser_height`, `blondel`…) d'une sortie de `stair.check`.
fn check<'a>(out: &'a Value, id: &str) -> Option<&'a Value> {
    out["checks"].as_array()?.iter().find(|c| c["id"] == id)
}

/// Valeur mesurée du contrôle `id`, en mm.
pub fn value(out: &Value, id: &str) -> Option<f64> {
    check(out, id)?["value"].as_f64()
}

/// Un contrôle signale un dépassement (REQ-09) : l'aperçu passe en avertissement.
pub fn warns(out: &Value) -> bool {
    out["checks"]
        .as_array()
        .is_some_and(|cs| cs.iter().any(|c| c["status"] == "fail"))
}

/// Polygone dans le sens trigonométrique.
pub fn counter_clockwise(mut ring: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    if crate::gesture::signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

/// Couleur d'avertissement de l'aperçu : jeton `warn`.
pub fn warn_rgba() -> [u8; 4] {
    plancraft_commands::theme::rgba("warn", plancraft_commands::theme::Resolved::Light)
        .expect("jeton warn")
}
