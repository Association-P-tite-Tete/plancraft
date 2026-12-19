//! Rénovation à la souris (S24.19) : outil Démolir, phase active de la saisie, marquage
//! existant ou neuf.
//!
//! L'outil Démolir appelle `phase.demolish` sur les seuls éléments existants : un élément neuf
//! visé seul est refusé (`phase_not_applicable`) sans toucher au projet (REQ-02), alors que
//! `phase.demolish` supprimerait un neuf (contrat S16.2). Sur une sélection, les existants sont
//! démolis en une opération et les neufs laissés tels quels (REQ-03).

use plancraft_model::{CreatedPhase, Project, ProjectId};

/// Éléments existants de `ids` à démolir ; `Err` : aucun, avec le premier élément neuf visé.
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

/// Phase active d'après son nom dans la barre d'outils (`existing` ou `new`).
pub fn parse_phase(name: &str) -> Option<CreatedPhase> {
    match name {
        "existing" => Some(CreatedPhase::Existing),
        "new" => Some(CreatedPhase::New),
        _ => None,
    }
}
