//! Outils du métier Structure à la souris (S24.5) : reprise du contour d'une pièce (Maj+clic),
//! niveaux par défaut de l'escalier et lecture de son contrôle pendant l'aperçu.
//!
//! Les seuils de l'escalier ne sont jamais dans l'interface : le contrôle vient de `stair.check`
//! exécuté sur une copie du document (`structure_ui::stair_preview`).

use plancraft_model::{Project, ProjectId};
use serde_json::Value;

/// Commandes dont l'outil prend un contour, que Maj+clic peut reprendre d'une pièce (REQ-02).
pub const OUTLINE_COMMANDS: &[&str] = &["slab.create", "slab_opening.create", "dropceiling.create"];

/// Commande dont l'outil reprend le bord d'une trémie par Maj+clic (REQ-13).
pub const EDGE_COMMAND: &str = "railing.create";

/// Bord de trémie du niveau `level` le plus proche de `at`, à `tolerance` mm au plus (REQ-13).
pub fn opening_edge(
    p: &Project,
    level: ProjectId,
    at: [f64; 2],
    tolerance: f64,
) -> Option<[[f64; 2]; 2]> {
    let l = p.levels.iter().find(|l| l.id == level)?;
    l.slab_openings
        .iter()
        .flat_map(|o| {
            let n = o.polygon.len();
            (0..n).map(move |i| [o.polygon[i], o.polygon[(i + 1) % n]])
        })
        .map(|e| (distance(at, e), e))
        .filter(|(d, _)| *d <= tolerance)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, e)| e)
}

/// Distance d'un point à un segment.
fn distance(p: [f64; 2], [a, b]: [[f64; 2]; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1])
}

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
