//! Sélection partagée (S14.1/REQ-07) : `selection.set` et `selection.get`.
//!
//! La sélection est un état d'affichage du document, partagé par toutes ses vues (plan, 3D,
//! inspecteur) et par l'agent MCP : elle n'est pas enregistrée dans le fichier et n'entre pas
//! dans l'historique. Un objet supprimé sort de la sélection à la lecture.

use plancraft_model::{Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::describe::locate;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry, Session};

/// Façon d'appliquer `selection.set`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SelectionMode {
    /// La sélection devient la liste donnée.
    #[default]
    Replace,
    /// Les objets donnés s'ajoutent.
    Add,
    /// Les objets donnés sortent.
    Remove,
    /// Chaque objet donné s'ajoute, ou sort s'il était déjà choisi (Maj+clic, S24.17).
    Toggle,
}

/// Commande de modification d'un objet de catégorie `category` (inspecteur, REQ-05, REQ-06) ;
/// `None` : catégorie sans propriétés modifiables.
pub fn update_command(category: &str) -> Option<&'static str> {
    Some(match category {
        "wall" | "partition" => "wall.update",
        "door" | "window" | "opening" => "opening.update",
        "niche" => "niche.update",
        "room" => "room.update",
        "slab" => "slab.update",
        "slab_opening" => "slab_opening.update",
        "stair" => "stair.update",
        "electrical" => "elec.update",
        "furniture" | "plumbing" => "object.update",
        "pipe" => "plumb.pipe.update",
        "defect" => "defect.update",
        "roof" => "roof.update",
        "dormer" => "dormer.update",
        "roof_window" => "roof_window.update",
        "cabinet" => "kitchen.cabinet.update",
        "worktop" => "kitchen.worktop.update",
        "appliance" => "kitchen.appliance.update",
        "hvac" => "hvac.update",
        "dimension" => "dimension.update",
        _ => return None,
    })
}

/// Objets de la sélection encore présents dans le projet, dans l'ordre.
pub fn current(p: &Project, ids: &[ProjectId]) -> Vec<ProjectId> {
    let found = locate(p, ids);
    ids.iter()
        .copied()
        .filter(|id| found.contains_key(id))
        .collect()
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Document visé.
    pub doc: String,
    /// Objets du projet (murs, ouvertures, pièces, planchers, trémies, escaliers, appareils),
    /// lucarnes, fenêtres de toit, repères de désordre, cotes et repères d'altitude posés en plan.
    pub object_ids: Vec<ProjectId>,
    /// `replace` (par défaut), `add`, `remove` ou `toggle`.
    #[serde(default)]
    pub mode: SelectionMode,
}

/// Objet sélectionné.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Selected {
    pub id: ProjectId,
    pub category: String,
    pub level_id: ProjectId,
    /// Commande qui modifie ses propriétés (inspecteur) ; absente : rien de modifiable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_command: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SelectionOutput {
    /// Objets sélectionnés, dans l'ordre de sélection.
    pub object_ids: Vec<ProjectId>,
    /// Les mêmes, avec leur catégorie, leur niveau et leur commande de modification.
    pub selection: Vec<Selected>,
}

fn output(p: &Project, ids: &[ProjectId]) -> SelectionOutput {
    let found = locate(p, ids);
    let selection = ids
        .iter()
        .filter_map(|id| {
            found
                .get(id)
                .map(|(category, level)| (*id, *category, *level))
        })
        .map(|(id, category, level_id)| Selected {
            id,
            category: category.to_owned(),
            level_id,
            update_command: update_command(category).map(str::to_owned),
        })
        .collect::<Vec<_>>();
    SelectionOutput {
        object_ids: selection.iter().map(|s| s.id).collect(),
        selection,
    }
}

/// `selection.set` : fixe la sélection du document (état d'affichage, sans annulation).
pub struct SelectionSet;
impl CommandInfo for SelectionSet {
    type Input = SetInput;
    type Output = SelectionOutput;
    const NAME: &'static str = "selection.set";
    const SUMMARY_KEY: &'static str = "selection-set-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "object_not_found"];
}

impl Session<Workspace> for SelectionSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<SelectionOutput, CommandError> {
        ws.doc(&input.doc)?;
        // Un choix, même vide, oublie la sélection mise de côté par un métier masqué (S24.21).
        if let Some(t) = ws.ui_views.get_mut(&input.doc) {
            t.set_aside = Default::default();
        }
        let d = ws.doc_mut(&input.doc)?;
        // Tous les objets vérifiés avant tout changement.
        let found = locate(&d.project, &input.object_ids);
        for (i, id) in input.object_ids.iter().enumerate() {
            if !found.contains_key(id) {
                return Err(CommandError::new("object_not_found")
                    .param("object_id", id.to_string())
                    .at(format!("/object_ids/{i}")));
            }
        }
        let mut ids = current(&d.project, &d.selection);
        match input.mode {
            SelectionMode::Replace => {
                ids.clear();
                for id in input.object_ids {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
            SelectionMode::Add => {
                for id in input.object_ids {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
            SelectionMode::Remove => ids.retain(|id| !input.object_ids.contains(id)),
            SelectionMode::Toggle => {
                for id in input.object_ids {
                    match ids.iter().position(|x| *x == id) {
                        Some(i) => drop(ids.remove(i)),
                        None => ids.push(id),
                    }
                }
            }
        }
        d.selection = ids;
        Ok(output(&d.project, &d.selection))
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Document visé.
    pub doc: String,
}

/// `selection.get` : sélection courante du document.
pub struct SelectionGet;
impl CommandInfo for SelectionGet {
    type Input = GetInput;
    type Output = SelectionOutput;
    const NAME: &'static str = "selection.get";
    const SUMMARY_KEY: &'static str = "selection-get-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for SelectionGet {
    fn run(&self, input: GetInput, ws: &Workspace) -> Result<SelectionOutput, CommandError> {
        let d = ws.doc(&input.doc)?;
        Ok(output(&d.project, &d.selection))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(SelectionSet)?;
    reg.register_query(SelectionGet)
}
