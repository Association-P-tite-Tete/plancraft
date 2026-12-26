//! Variantes d'aménagement (S13.3) : `variant.create`, `variant.switch`, `variant.delete`,
//! `variant.restore` (annulation d'une suppression) et `variant.list`. `variant.compare`, qui
//! rend des images, vit dans `plancraft-render`.
//!
//! Le modèle (différences par élément, bascule, suivi) est dans [`plancraft_model::variant`] :
//! le corps du projet est toujours la variante courante, que toutes les commandes éditent
//! sans rien savoir des variantes. [`track`] est appelé à la fin de `room::after_mutation` :
//! il note dans la variante courante les entrées que la commande vient de changer.

use std::collections::BTreeMap;

use plancraft_model::variant::{self as model, Entry, Variant, MAX_VARIANTS};
use plancraft_model::{Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

pub fn variant_not_found(id: ProjectId) -> CommandError {
    CommandError::new("variant_not_found")
        .param("variant_id", id.to_string())
        .at("/variant_id")
}

fn broken(e: model::VariantError) -> CommandError {
    CommandError::new("invalid_project").param("detail", e.to_string())
}

/// Nom affiché d'une variante (principale : nom choisi, sinon « Principale » dans la langue du
/// projet).
pub fn name(p: &Project, id: ProjectId) -> Option<String> {
    if id == p.id {
        let lang = p.language.split('-').next().unwrap_or("fr");
        return Some(p.variants.main_name.clone().unwrap_or_else(|| {
            plancraft_i18n::translate(lang, "variant-main-name", &Default::default())
        }));
    }
    p.variants.get(id).map(|v| v.name.clone())
}

/// Espace de travail où le document `doc` montre la variante `id` (comparaison).
pub fn variant_workspace(
    ws: &Workspace,
    doc: &str,
    id: ProjectId,
) -> Result<Workspace, CommandError> {
    let p = &ws.doc(doc)?.project;
    let shown = model::materialize(p, id)
        .map_err(broken)?
        .ok_or_else(|| variant_not_found(id))?;
    let mut out = ws.clone();
    out.doc_mut(doc)?.project = shown;
    Ok(out)
}

/// Suite de toute commande modifiante (appelée par `room::after_mutation`) : pour chaque
/// document dont la variante courante n'est pas la principale, note les entrées changées.
/// `base` donne l'état de référence de chaque document : l'état d'avant la commande, ou,
/// après une bascule, l'état juste après la bascule.
pub fn track(base: &BTreeMap<String, Project>, after: &mut Workspace) {
    for (name, doc) in after.docs.iter_mut() {
        if let Some(before) = base.get(name) {
            model::track(before, &mut doc.project);
        }
    }
}

/// États de référence du suivi, pris au début de `room::after_mutation` : `before` pour un
/// document resté sur la même variante, l'état juste après la commande pour un document qui
/// vient de basculer (ses entrées non notées sont alors celles de la principale).
pub fn track_base(before: &Workspace, after: &Workspace) -> BTreeMap<String, Project> {
    let mut out = BTreeMap::new();
    for (name, doc) in &after.docs {
        if doc.project.variants.active.is_none() {
            continue;
        }
        let prev = before.docs.get(name).map(|d| &d.project);
        let switched = prev.is_none_or(|p| {
            p.variants.active != doc.project.variants.active || p.id != doc.project.id
        });
        // Annuler une bascule remet le suivi lui-même.
        if switched && after.undoing() {
            continue;
        }
        let base = if switched {
            doc.project.clone()
        } else {
            prev.expect("document présent").clone()
        };
        out.insert(name.clone(), base);
    }
    out
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct VariantOutput {
    pub variant_id: ProjectId,
}

// --- variant.create --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Nom affiché (« B — cuisine ouverte »).
    #[schemars(length(min = 1))]
    pub name: String,
    /// Variante de départ ; par défaut la variante courante (REQ-01).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<ProjectId>,
    /// Proposition de l'assistant (S13.2) : la variante est la variante de départ avec la
    /// proposition appliquée ; la variante courante n'est pas touchée (REQ-06).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal_id: Option<String>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<ProjectId>,
    /// Différences imposées avec la principale (rejeu d'une variante créée d'une proposition).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overrides: Option<BTreeMap<String, Entry>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateOutput {
    pub variant_id: ProjectId,
    /// Nombre d'entrées (éléments ou réglages) qui diffèrent de la principale.
    pub changes: u64,
    /// Différences, gardées pour le rejeu d'une variante créée d'une proposition.
    #[serde(skip)]
    #[schemars(skip)]
    recorded: Option<BTreeMap<String, Entry>>,
}

pub struct VariantCreate;
impl CommandInfo for VariantCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "variant.create";
    const SUMMARY_KEY: &'static str = "variant-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "variant_not_found",
        "proposal_not_found",
        "too_many_variants",
        "variant_name_taken",
        "invalid_input",
    ];
}

fn check_name(p: &Project, name: &str) -> Result<String, CommandError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CommandError::new("invalid_input")
            .param("reason", "empty_name")
            .at("/name"));
    }
    let main = self::name(p, p.id).unwrap_or_default();
    let taken = std::iter::once(main.as_str())
        .chain(p.variants.list.iter().map(|v| v.name.as_str()))
        .any(|n| n.to_lowercase() == name.to_lowercase());
    if taken {
        return Err(CommandError::new("variant_name_taken")
            .param("name", name.to_owned())
            .at("/name"));
    }
    Ok(name.to_owned())
}

impl Mutation<Workspace> for VariantCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let id = input.variant_id.unwrap_or_else(|| ws.new_id());
        // Proposition : projet proposé (variante courante + étapes) et ses ressources.
        let proposed = match &input.proposal_id {
            Some(pid) if input.overrides.is_none() => {
                let pr = crate::proposal::proposal(ws, &input.doc, pid)
                    .map_err(|e| e.at("/proposal_id"))?
                    .clone();
                Some(pr)
            }
            _ => None,
        };
        let d = ws.doc_mut(&input.doc)?;
        if let Some(pr) = &proposed {
            for (k, v) in &pr.assets {
                d.assets.entry(k.clone()).or_insert_with(|| v.clone());
            }
            for (k, v) in &pr.project.assets {
                d.project
                    .assets
                    .entry(k.clone())
                    .or_insert_with(|| v.clone());
            }
        }
        let p = &mut d.project;
        if 1 + p.variants.list.len() >= MAX_VARIANTS {
            return Err(CommandError::new("too_many_variants")
                .param("max", MAX_VARIANTS as u64)
                .at("/name"));
        }
        let name = check_name(p, &input.name)?;
        if model::exists(p, id) {
            return Err(CommandError::new("invalid_input")
                .param("reason", "id_taken")
                .at("/variant_id"));
        }
        let overrides = if let Some(o) = input.overrides {
            o
        } else if let Some(pr) = &proposed {
            model::diff(&model::main_flat(p), &model::flatten(&pr.project))
        } else {
            let from = input.from.unwrap_or_else(|| model::active(p));
            model::overrides(p, from).ok_or_else(|| variant_not_found(from).at("/from"))?
        };
        let changes = overrides.len() as u64;
        p.variants.list.push(Variant {
            id,
            name,
            overrides: overrides.clone(),
        });
        Ok(Done {
            output: CreateOutput {
                variant_id: id,
                changes,
                recorded: proposed.is_some().then_some(overrides),
            },
            inverse: Inverse::new(
                VariantDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    variant_id: id,
                },
            ),
        })
    }

    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        if let Some(m) = v.as_object_mut() {
            m.insert("variant_id".into(), output.variant_id.to_string().into());
            if let Some(o) = &output.recorded {
                m.remove("proposal_id");
                m.insert(
                    "overrides".into(),
                    serde_json::to_value(o).expect("différences sérialisables"),
                );
            }
        }
        v
    }
}

// --- variant.switch --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwitchInput {
    /// Document visé.
    pub doc: String,
    /// Variante à montrer et éditer (identifiant du projet : la principale).
    pub variant_id: ProjectId,
    /// État exact à remettre (annulation d'une bascule).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<Box<model::Back>>,
}

pub struct VariantSwitch;
impl CommandInfo for VariantSwitch {
    type Input = SwitchInput;
    type Output = VariantOutput;
    const NAME: &'static str = "variant.switch";
    const SUMMARY_KEY: &'static str = "variant-switch-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "variant_not_found",
        "invalid_input",
        "invalid_project",
    ];
}

/// Remet l'état `back`, dont la variante courante doit être `id`.
fn go_back(p: &mut Project, id: ProjectId, back: &model::Back) -> Result<(), CommandError> {
    let known = back.variants.active.unwrap_or(p.id) == id;
    if known && model::switch_back(p, back).map_err(broken)? {
        return Ok(());
    }
    Err(CommandError::new("invalid_input")
        .param("reason", "unknown_variants")
        .at("/back"))
}

impl Mutation<Workspace> for VariantSwitch {
    fn run(
        &self,
        input: SwitchInput,
        ws: &mut Workspace,
    ) -> Result<Done<VariantOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if !model::exists(p, input.variant_id) {
            return Err(variant_not_found(input.variant_id));
        }
        let before = p.clone();
        match &input.back {
            Some(b) => go_back(p, input.variant_id, b)?,
            None => model::switch(p, input.variant_id).map_err(broken)?,
        }
        let back = model::back(&before, p.clone()).map_err(broken)?;
        Ok(Done {
            output: VariantOutput {
                variant_id: input.variant_id,
            },
            inverse: Inverse::new(
                VariantSwitch::NAME,
                SwitchInput {
                    doc: input.doc,
                    variant_id: model::active(&before),
                    back: Some(Box::new(back)),
                },
            ),
        })
    }
}

// --- variant.delete --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Variante à supprimer (pas la principale).
    pub variant_id: ProjectId,
}

pub struct VariantDelete;
impl CommandInfo for VariantDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "variant.delete";
    const SUMMARY_KEY: &'static str = "variant-delete-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "variant_not_found",
        "cannot_delete_main",
        "invalid_project",
    ];
}

impl Mutation<Workspace> for VariantDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let id = input.variant_id;
        if id == p.id {
            return Err(CommandError::new("cannot_delete_main")
                .param("variant_id", id.to_string())
                .at("/variant_id"));
        }
        if !model::exists(p, id) {
            return Err(variant_not_found(id));
        }
        // Variante courante : bascule d'abord sur la principale (REQ-07).
        let was_active = model::active(p) == id;
        let mut back = None;
        if was_active {
            let before = p.clone();
            model::switch(p, p.id).map_err(broken)?;
            back = Some(Box::new(model::back(&before, p.clone()).map_err(broken)?));
        }
        let index = p
            .variants
            .list
            .iter()
            .position(|v| v.id == id)
            .expect("variante présente");
        let variant = p.variants.list.remove(index);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                VariantRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    variant,
                    index: index as u64,
                    activate: was_active,
                    back,
                },
            ),
        })
    }
}

// --- variant.restore -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Variante supprimée, avec ses différences.
    pub variant: Variant,
    /// Rang dans la liste des variantes.
    pub index: u64,
    /// La remettre courante.
    #[serde(default)]
    pub activate: bool,
    /// État exact à remettre quand elle était courante.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<Box<model::Back>>,
}

pub struct VariantRestore;
impl CommandInfo for VariantRestore {
    type Input = RestoreInput;
    type Output = VariantOutput;
    const NAME: &'static str = "variant.restore";
    const SUMMARY_KEY: &'static str = "variant-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input", "invalid_project"];
}

impl Mutation<Workspace> for VariantRestore {
    fn run(
        &self,
        input: RestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<VariantOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let id = input.variant.id;
        if model::exists(p, id) {
            return Err(CommandError::new("invalid_input")
                .param("reason", "variant_exists")
                .at("/variant/id"));
        }
        let index = (input.index as usize).min(p.variants.list.len());
        p.variants.list.insert(index, input.variant);
        if input.activate {
            match &input.back {
                Some(b) => go_back(p, id, b)?,
                None => model::switch(p, id).map_err(broken)?,
            }
        }
        Ok(Done {
            output: VariantOutput { variant_id: id },
            // Suppression : bascule sur la principale si elle était courante.
            inverse: Inverse::new(
                VariantDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    variant_id: id,
                },
            ),
        })
    }
}

// --- variant.list ----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct VariantInfo {
    pub variant_id: ProjectId,
    pub name: String,
    /// Variante principale (son identifiant est celui du projet).
    pub main: bool,
    /// Variante courante, montrée et éditée.
    pub active: bool,
    /// Nombre d'entrées qui diffèrent de la principale.
    pub changes: u64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub variants: Vec<VariantInfo>,
}

pub struct VariantList;
impl CommandInfo for VariantList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "variant.list";
    const SUMMARY_KEY: &'static str = "variant-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for VariantList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let active = model::active(p);
        let ids = std::iter::once(p.id).chain(p.variants.list.iter().map(|v| v.id));
        let variants = ids
            .map(|id| VariantInfo {
                variant_id: id,
                name: name(p, id).unwrap_or_default(),
                main: id == p.id,
                active: id == active,
                changes: model::overrides(p, id).map_or(0, |o| o.len() as u64),
            })
            .collect();
        Ok(ListOutput { variants })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(VariantCreate)?;
    reg.register_mutation(VariantSwitch)?;
    reg.register_mutation(VariantDelete)?;
    reg.register_mutation(VariantRestore)?;
    reg.register_query(VariantList)
}
