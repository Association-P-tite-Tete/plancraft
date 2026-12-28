//! Propositions de modification (S13.2) : l'assistant prépare une suite de commandes sur une
//! copie du projet, la montre, et ne l'applique qu'après l'accord de l'utilisateur.
//!
//! - `proposal.create` exécute les étapes par le registre sur une copie du document (REQ-01) ;
//!   l'original n'est pas touché. Les entrées enregistrées des étapes (identifiants générés
//!   compris) sont gardées : l'application recrée les mêmes objets, avec les mêmes identifiants.
//! - `proposal.preview` (dans `plancraft-render`, qui sait rendre) montre la copie et ses
//!   différences avec l'original ([`diff`], REQ-02, REQ-03).
//! - `proposal.apply` demande la validation (point `apply`, avec l'aperçu de la proposition,
//!   REQ-05), puis rejoue les étapes sur le projet courant dans un seul groupe d'historique
//!   (REQ-04, REQ-09) ; si le projet a changé depuis la création, les objets modifiés des deux
//!   côtés sont signalés, et une étape qui ne passe plus rend `proposal_conflict` sans rien
//!   modifier (REQ-08). Un refus laisse le projet et la proposition tels quels (REQ-06).
//! - `proposal.discard` supprime la proposition (REQ-07).
//!
//! Les propositions sont un état de session du document ([`Document::proposals`]), jamais
//! enregistré dans le fichier.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use plancraft_model::{Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::command::Kind;
use crate::confined::{within, Reach};
use crate::confirm::{ConfirmChoice, ConfirmMode, ConfirmPoint, Confirmation, Preview};
use crate::describe::level_objects;
use crate::file::Nothing;
use crate::history::retarget;
use crate::project::{Document, Workspace};
use crate::{CommandError, CommandInfo, Origin, Registry, Session};

/// Étape d'une proposition : une commande modifiante du registre et son entrée.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposalStep {
    /// Nom de la commande (nature `write`).
    pub command: String,
    /// Entrée de la commande ; son champ `doc` est remplacé par le document de la proposition.
    #[serde(default = "empty_object")]
    pub input: Value,
}

fn empty_object() -> Value {
    json!({})
}

/// D'où vient une proposition (S14.13/REQ-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProposalSource {
    /// Interface ou ligne de commande.
    User,
    /// Agent externe, par le serveur MCP.
    Agent,
    /// Assistant intégré (`assistant.ask`).
    Assistant,
}

/// Proposition en attente : étapes enregistrées, projet de départ et projet proposé.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub id: String,
    pub title: String,
    /// Origine : une proposition d'un agent ou de l'assistant garde l'origine `mcp` dans
    /// l'historique, même appliquée par un clic de l'utilisateur (S14.13/REQ-04).
    pub source: ProposalSource,
    /// Demande de l'utilisateur à l'assistant intégré.
    pub request: Option<String>,
    /// Étapes telles qu'enregistrées (identifiants générés compris), à rejouer à l'application.
    pub steps: Vec<ProposalStep>,
    /// Projet au moment de la création : sert à voir s'il a changé depuis (REQ-08).
    pub base: Project,
    /// Projet proposé : la copie après les étapes.
    pub project: Project,
    /// Ressources de la copie (une étape peut en ajouter).
    pub assets: BTreeMap<String, Arc<Vec<u8>>>,
}

/// Objet ajouté, supprimé ou modifié par une proposition.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct ChangedObject {
    pub id: ProjectId,
    /// Catégorie (`wall`, `partition`, `door`, `room`…).
    pub category: String,
    /// Niveau de l'objet.
    pub level_id: ProjectId,
}

/// Différences entre deux états d'un projet, objet par objet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Diff {
    pub added: Vec<ChangedObject>,
    pub removed: Vec<ChangedObject>,
    pub modified: Vec<ChangedObject>,
}

impl Diff {
    /// Identifiants de tous les objets touchés.
    pub fn ids(&self) -> BTreeSet<ProjectId> {
        self.added
            .iter()
            .chain(&self.removed)
            .chain(&self.modified)
            .map(|o| o.id)
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.modified.is_empty()
    }
}

type Objects = BTreeMap<ProjectId, (ChangedObject, Value)>;

fn objects(p: &Project) -> Objects {
    p.levels
        .iter()
        .flat_map(|l| level_objects(p, l))
        .map(|o| {
            let changed = ChangedObject {
                id: o.id,
                category: o.category.to_owned(),
                level_id: o.level_id,
            };
            (o.id, (changed, o.full))
        })
        .collect()
}

/// Différences de `after` par rapport à `before` (REQ-02) : objets ajoutés, supprimés et
/// modifiés (propriétés différentes), triés par identifiant.
pub fn diff(before: &Project, after: &Project) -> Diff {
    let (old, new) = (objects(before), objects(after));
    let mut d = Diff::default();
    for (id, (o, full)) in &old {
        match new.get(id) {
            None => d.removed.push(o.clone()),
            Some((n, f)) if f != full => d.modified.push(n.clone()),
            Some(_) => {}
        }
    }
    for (id, (n, _)) in &new {
        if !old.contains_key(id) {
            d.added.push(n.clone());
        }
    }
    d
}

/// Proposition `id` du document `doc`, ou `proposal_not_found`.
pub fn proposal<'a>(
    ws: &'a Workspace,
    doc: &str,
    id: &str,
) -> Result<&'a Arc<Proposal>, CommandError> {
    ws.doc(doc)?
        .proposals
        .get(id)
        .ok_or_else(|| proposal_not_found(id))
}

/// Erreur `proposal_not_found`.
pub fn proposal_not_found(id: &str) -> CommandError {
    CommandError::new("proposal_not_found")
        .param("proposal_id", id)
        .at("/proposal_id")
}

/// Espace de travail où le document `doc` montre le projet proposé (aperçu, REQ-02).
pub fn proposed_workspace(
    ws: &Workspace,
    doc: &str,
    p: &Proposal,
) -> Result<Workspace, CommandError> {
    let mut out = ws.clone();
    let d = out.doc_mut(doc)?;
    d.project = p.project.clone();
    d.assets = p.assets.clone();
    Ok(out)
}

pub(crate) fn parse<T: serde::de::DeserializeOwned>(
    name: &str,
    input: Value,
) -> Result<T, CommandError> {
    // L'entrée a déjà été validée par le schéma.
    serde_json::from_value(input).map_err(|e| {
        CommandError::new(crate::codes::INVALID_INPUT)
            .param("command", name)
            .param("field", "/")
            .param("detail", e.to_string())
    })
}

/// Entrée visant `doc` : champ `doc` remplacé, ou ajouté s'il manque.
pub(crate) fn aimed(input: &Value, doc: &str) -> Value {
    let mut v = input.clone();
    if let Some(obj) = v.as_object_mut() {
        obj.insert("doc".into(), Value::String(doc.to_owned()));
    }
    v
}

// --- proposal.create -------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Titre montré à l'utilisateur (« Ouvrir la cuisine sur le séjour »).
    #[schemars(length(min = 1))]
    pub title: String,
    /// Commandes modifiantes à exécuter dans l'ordre sur la copie.
    #[schemars(length(min = 1))]
    pub steps: Vec<ProposalStep>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateOutput {
    /// Identifiant de la proposition, à redonner à `proposal.preview`, `apply` et `discard`.
    pub proposal_id: String,
    /// Sortie de chaque étape, dans l'ordre (identifiants créés dans la copie, gardés à
    /// l'application).
    pub results: Vec<Value>,
}

pub struct ProposalCreate;
impl CommandInfo for ProposalCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "proposal.create";
    const SUMMARY_KEY: &'static str = "proposal-create-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "step_failed"];
}

fn step_failed(i: usize, command: &str, e: &CommandError) -> CommandError {
    CommandError::new("step_failed")
        .param("step", i as u64)
        .param("command", command)
        .param("cause", e.code.clone())
        .param("cause_params", Value::Object(e.params.clone()))
        .at(format!("/steps/{i}"))
}

fn create(
    reg: &Registry<Workspace>,
    input: Value,
    ws: &mut Workspace,
    origin: Option<Origin>,
) -> Result<Value, CommandError> {
    let CreateInput { doc, title, steps } = parse(ProposalCreate::NAME, input)?;
    let original = ws.doc(&doc)?;
    let base = original.project.clone();
    let mut copy = Document::new(base.clone());
    copy.assets = original.assets.clone();
    copy.views = original.views.clone();
    // Copie hors de la numérotation des documents : elle disparaît à la fin de la commande.
    let scratch = format!("{doc}#proposal");
    ws.docs.insert(scratch.clone(), copy);
    // Les étapes ne demandent rien : la validation porte sur la proposition entière.
    let saved = ws.confirmation().clone();
    ws.set_confirmation(Confirmation::default());
    let mut results = Vec::with_capacity(steps.len());
    for (i, s) in steps.iter().enumerate() {
        let kind = reg.entry(&s.command).map(|e| e.kind());
        if kind.as_ref().is_ok_and(|k| *k != Kind::Write) || crate::interface_only(&s.command) {
            let e = CommandError::new("step_not_allowed").param("command", s.command.clone());
            return Err(step_failed(i, &s.command, &e));
        }
        // Rien n'est encore accepté : l'essai lit, sans rien changer hors du projet.
        let out = within(ws, Reach::Draft, &s.command, Some(&scratch), |ws| {
            reg.execute_from(&s.command, aimed(&s.input, &scratch), ws, Origin::Ui)
        })
        .map_err(|e| step_failed(i, &s.command, &e))?;
        results.push(out.output);
    }
    ws.set_confirmation(saved);
    let copy = ws.docs.remove(&scratch).expect("copie présente");
    // Entrées enregistrées par l'historique de la copie : identifiants générés compris. La
    // suite d'une commande (pièces détectées) est dans la même opération.
    let recorded: Vec<ProposalStep> = copy
        .history
        .ops(ws.env())?
        .into_iter()
        .map(|op| ProposalStep {
            command: op.command,
            input: retarget(&op.input, &doc),
        })
        .collect();
    let id = ws.new_id().to_string();
    let proposal = Proposal {
        id: id.clone(),
        title,
        source: match origin {
            Some(Origin::Mcp) => ProposalSource::Agent,
            Some(Origin::Ui | Origin::Cli) | None => ProposalSource::User,
        },
        request: None,
        steps: recorded,
        base,
        project: copy.project,
        assets: copy.assets,
    };
    ws.doc_mut(&doc)?
        .proposals
        .insert(id.clone(), Arc::new(proposal));
    Ok(json!({ "proposal_id": id, "results": results }))
}

/// Note l'origine d'une proposition et la demande qui l'a produite (S14.13).
pub fn credit(
    ws: &mut Workspace,
    doc: &str,
    id: &str,
    source: ProposalSource,
    request: Option<String>,
) -> Result<(), CommandError> {
    let p = ws
        .doc_mut(doc)?
        .proposals
        .get_mut(id)
        .ok_or_else(|| proposal_not_found(id))?;
    let p = Arc::make_mut(p);
    p.source = source;
    p.request = request;
    Ok(())
}

/// Recrée la proposition `id` avec les étapes `steps` (paramètre modifié dans l'interface,
/// S14.13/REQ-05) par `proposal.create`, sur le projet courant ; titre et origine gardés. Rend
/// le nouvel identifiant ; une étape refusée laisse la proposition d'avant.
pub fn recreate(
    reg: &Registry<Workspace>,
    ws: &mut Workspace,
    doc: &str,
    id: &str,
    steps: Vec<ProposalStep>,
) -> Result<String, CommandError> {
    let old = proposal(ws, doc, id)?.clone();
    let out = reg.execute(
        ProposalCreate::NAME,
        json!({"doc": doc, "title": old.title, "steps": steps}),
        ws,
    )?;
    let new = out.output["proposal_id"]
        .as_str()
        .expect("proposal.create rend proposal_id")
        .to_owned();
    credit(ws, doc, &new, old.source, old.request.clone())?;
    ws.doc_mut(doc)?.proposals.remove(id);
    Ok(new)
}

/// Objets que la proposition touche ou cite et que le projet a changés ou perdus depuis sa
/// création (S14.13/REQ-09).
pub fn conflicting(p: &Proposal, current: &Project) -> BTreeSet<ProjectId> {
    fn cited(v: &Value, out: &mut BTreeSet<ProjectId>) {
        match v {
            Value::String(s) => out.extend(s.parse::<ProjectId>()),
            Value::Array(a) => a.iter().for_each(|x| cited(x, out)),
            Value::Object(m) => m.values().for_each(|x| cited(x, out)),
            _ => {}
        }
    }
    let mut theirs = diff(&p.base, &p.project).ids();
    p.steps.iter().for_each(|s| cited(&s.input, &mut theirs));
    let mine = diff(&p.base, current).ids();
    theirs.intersection(&mine).copied().collect()
}

// --- proposal.apply --------------------------------------------------------------------------

/// Point de validation de `proposal.apply` (REQ-05) : appliquer ou refuser, avec l'aperçu.
pub const APPLY_POINT: ConfirmPoint = ConfirmPoint {
    id: "apply",
    question_key: "confirm-proposal-apply",
    choices: &[
        ConfirmChoice {
            id: "apply",
            label_key: "confirm-choice-apply",
        },
        ConfirmChoice {
            id: "decline",
            label_key: "confirm-choice-decline",
        },
    ],
    default: "apply",
    preview: true,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplyInput {
    /// Document visé.
    pub doc: String,
    /// Proposition à appliquer.
    pub proposal_id: String,
}

/// Objet modifié à la fois dans le projet (depuis la création de la proposition) et par la
/// proposition (REQ-08).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Conflict {
    pub id: ProjectId,
    pub category: String,
    pub level_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ApplyOutput {
    /// Nombre d'opérations d'historique appliquées (étapes de la proposition), toutes dans un
    /// même groupe. Un refus rend l'erreur `confirmation_declined` : le projet et la
    /// proposition restent tels quels.
    pub applied: u64,
    /// Objets modifiés à la fois dans le projet depuis la création et par la proposition ;
    /// la proposition a été rejouée sur l'état courant.
    pub conflicts: Vec<Conflict>,
}

pub struct ProposalApply;
impl CommandInfo for ProposalApply {
    type Input = ApplyInput;
    type Output = ApplyOutput;
    const NAME: &'static str = "proposal.apply";
    const SUMMARY_KEY: &'static str = "proposal-apply-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "proposal_not_found",
        "proposal_conflict",
        crate::confirm::INPUT_REQUIRED,
        crate::confirm::DECLINED,
    ];
    const CONFIRMS: &'static [ConfirmPoint] = &[APPLY_POINT];
}

fn apply(
    reg: &Registry<Workspace>,
    input: Value,
    ws: &mut Workspace,
    origin: Option<Origin>,
) -> Result<Value, CommandError> {
    let ApplyInput { doc, proposal_id } = parse(ProposalApply::NAME, input)?;
    let p = proposal(ws, &doc, &proposal_id)?.clone();
    let mut params = Map::new();
    params.insert("title".into(), p.title.clone().into());
    params.insert("steps".into(), (p.steps.len() as u64).into());
    // Validation avec l'aperçu de la proposition (REQ-05) : l'image est rendue sur un espace
    // de travail où le document montre le projet proposé.
    let preview = Some(Preview {
        doc: doc.clone(),
        level_id: None,
    });
    let asking = ws.confirmation().mode == ConfirmMode::Ask
        && !ws.confirmation().answers.contains_key(APPLY_POINT.id);
    let choice = if asking {
        proposed_workspace(ws, &doc, &p)?.ask(&APPLY_POINT, params, preview)?
    } else {
        ws.ask(&APPLY_POINT, params, preview)?
    };
    if choice == "decline" {
        // Refus (REQ-06) : rien ne change, la proposition reste pour être modifiée.
        return Err(CommandError::new(crate::confirm::DECLINED).param("point", APPLY_POINT.id));
    }
    let origin = origin.map(|o| match p.source {
        ProposalSource::Agent | ProposalSource::Assistant => Origin::Mcp,
        ProposalSource::User => o,
    });
    let current = ws.doc(&doc)?.project.clone();
    // Projet changé depuis la création (REQ-08) : objets touchés des deux côtés.
    let conflicts: Vec<Conflict> = if current == p.base {
        Vec::new()
    } else {
        let mine = diff(&p.base, &current).ids();
        let theirs = diff(&p.base, &p.project);
        let mut touched: Vec<&ChangedObject> = theirs
            .added
            .iter()
            .chain(&theirs.removed)
            .chain(&theirs.modified)
            .filter(|o| mine.contains(&o.id))
            .collect();
        touched.sort();
        touched
            .into_iter()
            .map(|o| Conflict {
                id: o.id,
                category: o.category.clone(),
                level_id: o.level_id,
            })
            .collect()
    };
    // Rejeu des étapes sur l'état courant, en un seul groupe d'historique (REQ-04, REQ-09).
    // Les étapes ne redemandent rien : l'accord porte sur la proposition entière.
    let saved = ws.confirmation().clone();
    ws.set_confirmation(Confirmation::default());
    // Ressources ajoutées par la proposition, pour que leurs étapes les retrouvent.
    {
        let d = ws.doc_mut(&doc)?;
        for (k, v) in &p.assets {
            d.assets.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    ws.history_mut(&doc)?.0.begin_group(p.title.clone());
    for (i, s) in p.steps.iter().enumerate() {
        let input = retarget(&s.input, &doc);
        let r = match origin {
            Some(o) => reg.execute_from(&s.command, input, ws, o),
            None => reg.execute_unrecorded(&s.command, input, ws),
        };
        r.map_err(|e| {
            CommandError::new("proposal_conflict")
                .param("proposal_id", proposal_id.clone())
                .param("step", i as u64)
                .param("command", s.command.clone())
                .param("cause", e.code.clone())
                .param("cause_params", Value::Object(e.params.clone()))
                .at("/proposal_id")
        })?;
    }
    ws.history_mut(&doc)?.0.end_group();
    ws.set_confirmation(saved);
    ws.doc_mut(&doc)?.proposals.remove(&proposal_id);
    Ok(json!({ "applied": p.steps.len() as u64, "conflicts": conflicts }))
}

// --- proposal.discard ------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiscardInput {
    /// Document visé.
    pub doc: String,
    /// Proposition à supprimer.
    pub proposal_id: String,
}

pub struct ProposalDiscard;
impl CommandInfo for ProposalDiscard {
    type Input = DiscardInput;
    type Output = Nothing;
    const NAME: &'static str = "proposal.discard";
    const SUMMARY_KEY: &'static str = "proposal-discard-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "proposal_not_found"];
}
impl Session<Workspace> for ProposalDiscard {
    fn run(&self, input: DiscardInput, ws: &mut Workspace) -> Result<Nothing, CommandError> {
        ws.doc_mut(&input.doc)?
            .proposals
            .remove(&input.proposal_id)
            .ok_or_else(|| proposal_not_found(&input.proposal_id))?;
        Ok(Nothing {})
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_meta_from::<ProposalCreate>(Kind::Session, create)?;
    reg.register_meta_from::<ProposalApply>(Kind::Session, apply)?;
    reg.register_session(ProposalDiscard)
}
