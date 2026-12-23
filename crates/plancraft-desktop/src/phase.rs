//! Phases visibles (S14.12) : légende des trois états (existant conservé, démoli, neuf) dans
//! le code graphique du projet (`phase.style`, à défaut le pack du pays), phase montrée par la
//! vue plan, état que portera l'objet créé par l'outil actif.

use plancraft_commands::phase;
use plancraft_model::{CreatedPhase, PhaseState, Project, ViewPhase};
use serde::Serialize;

/// Un état de la légende.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LegendState {
    /// `kept`, `demolished` ou `new`.
    pub state: &'static str,
    /// Couleur `#RRGGBB` (REQ-03 : `phase.style` du projet, à défaut le pack du pays).
    pub color: String,
    /// Trait : `solid`, `dashed` ou `dotted`.
    pub line: String,
    /// Hachure : `none`, `solid`, `diagonal` ou `cross`.
    pub hatch: String,
    /// Contour dans l'encre (couleur trop claire pour un trait), comme dans la vue.
    pub ink_outline: bool,
    /// Nombre d'objets dans cet état.
    pub count: usize,
    /// Phase de vue que montre un clic sur cet état (REQ-04).
    pub view: &'static str,
}

/// Légende et phase de la vue plan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Phases {
    pub states: Vec<LegendState>,
    /// La légende est dépliée : le projet a au moins un objet démoli ou neuf (REQ-01).
    pub shown: bool,
    /// Phase montrée par la vue plan (`existing`, `demolition`, `project`, `overlay`) ; absente :
    /// tous les objets, sans code de phase.
    pub view_phase: Option<&'static str>,
    /// Phase active de la saisie (S24.19/REQ-04) : `existing` ou `new`.
    pub active_phase: &'static str,
    /// Bandeau de la barre d'état (clé) pendant la saisie de l'existant (S24.19/REQ-05).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banner: Option<&'static str>,
}

fn snake<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Nom d'une phase de vue.
pub fn view_name(v: ViewPhase) -> &'static str {
    match v {
        ViewPhase::Existing => "existing",
        ViewPhase::Demolition => "demolition",
        ViewPhase::Project => "project",
        ViewPhase::Overlay => "overlay",
    }
}

/// Phase de vue d'un état de la légende : l'existant conservé ouvre l'état des lieux.
pub fn view_of(state: PhaseState) -> ViewPhase {
    match state {
        PhaseState::Kept => ViewPhase::Existing,
        PhaseState::Demolished => ViewPhase::Demolition,
        PhaseState::New => ViewPhase::Project,
    }
}

/// État que porte un objet créé dans la phase active (REQ-05).
pub fn created_state(p: &Project) -> PhaseState {
    match p.info.active_phase.unwrap_or_default() {
        CreatedPhase::Existing => PhaseState::Kept,
        CreatedPhase::New => PhaseState::New,
    }
}

/// Légende du projet, la vue plan montrant `view`.
pub fn legend(p: &Project, view: Option<ViewPhase>) -> Phases {
    let code = phase::code(p);
    // Objets à phase posée (dessinés) : le plancher recalculé d'un niveau neuf n'en a pas.
    let states: Vec<PhaseState> = phase::states(p)
        .into_iter()
        .filter(|(id, _)| p.phases.contains_key(id))
        .map(|(_, s)| s)
        .collect();
    let legend: Vec<LegendState> = PhaseState::ALL
        .iter()
        .map(|&state| {
            let s = &code[&state];
            LegendState {
                state: state.as_str(),
                color: s.color.clone(),
                line: snake(&s.line),
                hatch: snake(&s.hatch),
                ink_outline: plancraft_render::mesh::light(s.rgba()),
                count: states.iter().filter(|x| **x == state).count(),
                view: view_name(view_of(state)),
            }
        })
        .collect();
    let shown = legend.iter().any(|l| l.state != "kept" && l.count > 0);
    let existing = p.info.active_phase.unwrap_or_default() == CreatedPhase::Existing;
    Phases {
        states: legend,
        shown,
        view_phase: view.map(view_name),
        active_phase: if existing { "existing" } else { "new" },
        banner: existing.then_some("renovation-banner-existing"),
    }
}
