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

/// Éléments existants de `ids` (à phase) à démolir ; `Err` : aucun, avec le premier élément neuf
/// visé.
pub fn demolishable(p: &Project, ids: &[ProjectId]) -> Result<Vec<ProjectId>, ProjectId> {
    let existing: Vec<ProjectId> = ids
        .iter()
        .copied()
        .filter(|id| p.phase_of(*id).created == CreatedPhase::Existing)
        .collect();
    match (existing.is_empty(), ids.first()) {
        (true, Some(first)) => Err(*first),
        _ => Ok(existing),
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
