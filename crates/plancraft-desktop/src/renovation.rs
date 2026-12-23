//! Rénovation à la souris (S24.19) : outil Démolir, phase active de la saisie, marquage
//! existant ou neuf.
//!
//! L'outil Démolir appelle `phase.demolish` sur les seuls éléments existants : un élément neuf
//! visé seul est refusé (`phase_not_applicable`) sans toucher au projet (REQ-02), alors que
//! `phase.demolish` supprimerait un neuf (contrat S16.2). Sur une sélection, les existants sont
//! démolis en une opération et les neufs laissés tels quels (REQ-03).

use plancraft_model::{CreatedPhase, PhaseState, Project, ProjectId};

/// Commande de l'outil Démolir.
pub const DEMOLISH: &str = "phase.demolish";
/// Commande de l'outil Désordre.
pub const DEFECT: &str = "defect.add";

/// Éléments de `ids` qui portent une phase : une pièce ou un repère n'en a pas.
pub fn phased(p: &Project, ids: &[ProjectId]) -> Vec<ProjectId> {
    let states = plancraft_commands::phase::states(p);
    ids.iter()
        .copied()
        .filter(|id| states.contains_key(id))
        .collect()
}

/// Ce que l'outil Démolir refuse, quand rien de visé n'est à démolir.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Refused {
    /// Élément neuf, le premier visé.
    New(ProjectId),
    /// Tout l'existant visé est déjà démoli.
    Demolished,
}

/// Éléments existants de `ids` (à phase) encore à démolir.
pub fn demolishable(p: &Project, ids: &[ProjectId]) -> Result<Vec<ProjectId>, Refused> {
    let (existing, new): (Vec<ProjectId>, Vec<ProjectId>) = ids
        .iter()
        .copied()
        .partition(|id| p.phase_of(*id).created == CreatedPhase::Existing);
    let standing: Vec<ProjectId> = existing
        .iter()
        .copied()
        .filter(|id| !p.phase_of(*id).demolished)
        .collect();
    match (standing.is_empty(), existing.is_empty(), new.first()) {
        (true, false, _) => Err(Refused::Demolished),
        (true, true, Some(first)) => Err(Refused::New(*first)),
        _ => Ok(standing),
    }
}

/// Phase nommée par une entrée du menu contextuel (`existing` ou `new`).
pub fn parse_phase(name: &str) -> Option<CreatedPhase> {
    match name {
        "existing" => Some(CreatedPhase::Existing),
        "new" => Some(CreatedPhase::New),
        _ => None,
    }
}

/// Couleur « à démolir » du code graphique (S16.1) si l'outil Démolir peut prendre `id` :
/// élément existant pas encore démoli.
pub fn aimed_color(p: &Project, id: ProjectId) -> Option<[u8; 4]> {
    let state = plancraft_commands::phase::state_of(p, id)?;
    (state == PhaseState::Kept)
        .then(|| plancraft_commands::phase::code(p)[&PhaseState::Demolished].rgba())
}

/// Côté du carré hachuré de l'outil Démolir, en pixels.
const HATCH_PX: f64 = 16.0;
/// Écart entre le pointeur et le carré, en pixels : l'élément visé reste visible.
const HATCH_GAP_PX: f64 = 12.0;

/// Curseur hachuré de l'outil Démolir (S24.19) : un carré hachuré à 45°, en bas à droite du
/// pointeur `at`, en mm du plan.
pub fn hatched_cursor(at: [f64; 2], px_per_mm: f64) -> Vec<Vec<[f64; 2]>> {
    let q = |x: f64, y: f64| {
        let k = px_per_mm.max(1e-9);
        [
            at[0] + (HATCH_GAP_PX + x) / k,
            at[1] - (HATCH_GAP_PX + y) / k,
        ]
    };
    let s = HATCH_PX;
    let mut out = vec![vec![
        q(0.0, 0.0),
        q(s, 0.0),
        q(s, s),
        q(0.0, s),
        q(0.0, 0.0),
    ]];
    // Hachures montantes, tous les quarts de côté le long des bords gauche puis bas.
    for i in 1..8 {
        let c = f64::from(i) * s / 4.0;
        out.push(vec![
            q((c - s).max(0.0), c.min(s)),
            q(c.min(s), (c - s).max(0.0)),
        ]);
    }
    out
}
