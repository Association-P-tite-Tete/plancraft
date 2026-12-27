//! Vues enregistrées (S06.6) : réglages d'affichage nommés (niveau, calques visibles, phase,
//! échelle, style, cadrage) rangés dans le projet. Elles ne copient pas le modèle : appliquées
//! ou dessinées, elles montrent toujours son état courant (REQ-07).
//!
//! Les vues ouvertes (`plan`…) restent des états de session ; `view.apply` y recopie les
//! réglages d'une vue enregistrée, `view.save` part de l'une d'elles.

use plancraft_model::{BuiltinView, Project, ProjectId, SavedView, ViewPhase};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::Nothing;
use crate::project::Workspace;
use crate::view::{parse_scale, PlanView, DEFAULT_VIEW};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry, Session};

fn saved_view_not_found(id: ProjectId) -> CommandError {
    CommandError::new("view_not_found")
        .param("view_id", id.to_string())
        .at("/view_id")
}

/// Vue enregistrée `id`.
pub fn find(p: &Project, id: ProjectId) -> Result<&SavedView, CommandError> {
    p.views
        .iter()
        .find(|v| v.id == id)
        .ok_or_else(|| saved_view_not_found(id))
}

/// Vue enregistrée désignée par un identifiant de vue sous forme de texte (rendu, planches).
pub fn by_view<'a>(p: &'a Project, view: &str) -> Option<&'a SavedView> {
    let id = ProjectId::parse_str(view).ok()?;
    p.views.iter().find(|v| v.id == id)
}

/// Nom déjà pris par une autre vue (sans tenir compte de la casse) : `view_name_taken` (REQ-08).
fn check_name(p: &Project, name: &str, except: Option<ProjectId>) -> Result<(), CommandError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CommandError::new("invalid_input")
            .param("detail", "nom vide")
            .at("/name"));
    }
    let taken = p
        .views
        .iter()
        .any(|v| Some(v.id) != except && v.name.to_lowercase() == name.to_lowercase());
    if taken {
        return Err(CommandError::new("view_name_taken")
            .param("name", name.to_owned())
            .at("/name"));
    }
    Ok(())
}

/// Contrôle des réglages : niveau, calques et style connus, cadrage non vide.
fn check_settings(p: &Project, v: &SavedView) -> Result<(), CommandError> {
    if let Some(id) = v.level_id {
        if !p.levels.iter().any(|l| l.id == id) {
            return Err(CommandError::new("level_not_found")
                .param("level_id", id.to_string())
                .at("/level_id"));
        }
    }
    for (i, id) in v.layers.iter().flatten().enumerate() {
        if !p.layers.iter().any(|l| l.id == *id) {
            return Err(crate::layer::layer_not_found(*id).at(format!("/layers/{i}")));
        }
    }
    if crate::view::style(&v.style_id).is_none() {
        return Err(CommandError::new("style_not_found")
            .param("style_id", v.style_id.clone())
            .at("/style_id"));
    }
    if let Some(b) = v.bbox {
        if !(b.iter().all(|x| x.is_finite()) && b[2] > b[0] && b[3] > b[1]) {
            return Err(CommandError::new("invalid_input")
                .param("detail", "cadrage vide")
                .at("/bbox"));
        }
    }
    Ok(())
}

/// Réglages d'une vue ouverte : calques visibles (tous s'il n'y a rien de masqué), cadrage de
/// la partie visible.
fn from_open_view(p: &Project, v: &PlanView) -> SavedView {
    SavedView {
        id: ProjectId::nil(),
        name: String::new(),
        builtin: None,
        level_id: v.active_level(p),
        layers: (!v.hidden_layers.is_empty()).then(|| {
            p.layers
                .iter()
                .map(|l| l.id)
                .filter(|id| !v.hidden_layers.contains(id))
                .collect()
        }),
        phase: v.phase,
        scale: v.scale,
        style_id: v.style_id.clone(),
        bbox: Some(v.visible()),
    }
}

/// Recopie les réglages d'une vue enregistrée dans une vue ouverte (REQ-02). Un niveau ou des
/// calques qui n'existent plus sont ignorés. Une vue enregistrée montre un niveau : le plan de
/// toiture est quitté (S24.23/REQ-07).
pub fn apply(p: &Project, saved: &SavedView, v: &mut PlanView) {
    v.set_roof_plan(false, p);
    if let Some(id) = saved
        .level_id
        .filter(|id| p.levels.iter().any(|l| l.id == *id))
    {
        v.level_id = Some(id);
    }
    v.hidden_layers = match &saved.layers {
        None => Vec::new(),
        Some(visible) => p
            .layers
            .iter()
            .map(|l| l.id)
            .filter(|id| !visible.contains(id))
            .collect(),
    };
    v.phase = saved.phase;
    v.scale = saved.scale;
    v.style_id = saved.style_id.clone();
    if let Some(b) = saved.bbox {
        v.fit(b);
    }
}

fn restore(doc: &str, views: Vec<SavedView>) -> Inverse {
    Inverse::new(
        ViewRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            views,
        },
    )
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SavedViewOutput {
    pub view_id: ProjectId,
}

// --- view.save -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveInput {
    /// Document visé.
    pub doc: String,
    /// Nom, unique dans le projet.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Vue ouverte dont les réglages sont repris (par défaut `plan`) ; les champs donnés
    /// ci-dessous les remplacent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_view_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Calques visibles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<Vec<ProjectId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<ViewPhase>,
    /// Échelle `1:50`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    /// Style : `standard`, `electricite`, `plomberie`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_id: Option<String>,
    /// Cadrage `[xmin, ymin, xmax, ymax]` en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bbox: Option<[f64; 4]>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_id: Option<ProjectId>,
}

pub struct ViewSave;
impl CommandInfo for ViewSave {
    type Input = SaveInput;
    type Output = SavedViewOutput;
    const NAME: &'static str = "view.save";
    const SUMMARY_KEY: &'static str = "view-save-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "roof_view_not_saved",
        "view_name_taken",
        "level_not_found",
        "layer_not_found",
        "style_not_found",
        "invalid_scale",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for ViewSave {
    fn run(
        &self,
        input: SaveInput,
        ws: &mut Workspace,
    ) -> Result<Done<SavedViewOutput>, CommandError> {
        let from = input.from_view_id.as_deref().unwrap_or(DEFAULT_VIEW);
        let open = crate::view::view(ws, &input.doc, from)
            .map_err(|e| e.at("/from_view_id"))?
            .clone();
        let scale = input.scale.as_deref().map(parse_scale).transpose()?;
        let id = input.view_id.unwrap_or_else(|| ws.new_id());
        let p = &mut ws.doc_mut(&input.doc)?.project;
        // Une vue enregistrée montre un niveau : sans niveau choisi, le plan de toiture affiché
        // deviendrait en silence le plan de l'étage. Un ancien historique (identifiant imposé) se
        // rejoue tel quel.
        if open.shows_roofs(p) && input.level_id.is_none() && input.view_id.is_none() {
            return Err(CommandError::new("roof_view_not_saved").at("/from_view_id"));
        }
        check_name(p, &input.name, None)?;
        if p.views.iter().any(|v| v.id == id) {
            return Err(CommandError::new("invalid_input")
                .param("detail", "identifiant déjà pris")
                .at("/view_id"));
        }
        let mut v = from_open_view(p, &open);
        v.id = id;
        v.name = input.name.trim().to_owned();
        if input.level_id.is_some() {
            v.level_id = input.level_id;
        }
        if input.layers.is_some() {
            v.layers = input.layers;
        }
        if input.phase.is_some() {
            v.phase = input.phase;
        }
        if let Some(s) = scale {
            v.scale = s;
        }
        if let Some(s) = input.style_id {
            v.style_id = s;
        }
        if input.bbox.is_some() {
            v.bbox = input.bbox;
        }
        check_settings(p, &v)?;
        let before = p.views.clone();
        p.views.push(v);
        Ok(Done {
            output: SavedViewOutput { view_id: id },
            inverse: restore(&input.doc, before),
        })
    }

    /// Rejeu déterministe (S26.4) : l'identifiant créé est enregistré dans l'historique.
    fn recorded_input(
        &self,
        input: &serde_json::Value,
        output: &SavedViewOutput,
    ) -> serde_json::Value {
        let mut v = input.clone();
        v["view_id"] = serde_json::Value::String(output.view_id.to_string());
        v
    }
}

// --- view.update -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    /// Vue enregistrée.
    pub view_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Niveau ; `null` : celui de la vue où elle est appliquée.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<ProjectId>")]
    pub level_id: Option<Option<ProjectId>>,
    /// Calques visibles ; `null` : tous.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<Vec<ProjectId>>")]
    pub layers: Option<Option<Vec<ProjectId>>>,
    /// Phase ; `null` : tous les objets.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<ViewPhase>")]
    pub phase: Option<Option<ViewPhase>>,
    /// Échelle `1:50`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_id: Option<String>,
    /// Cadrage ; `null` : celui de la vue où elle est appliquée.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<[f64; 4]>")]
    pub bbox: Option<Option<[f64; 4]>>,
}

pub struct ViewUpdate;
impl CommandInfo for ViewUpdate {
    type Input = UpdateInput;
    type Output = SavedViewOutput;
    const NAME: &'static str = "view.update";
    const SUMMARY_KEY: &'static str = "view-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "view_name_taken",
        "level_not_found",
        "layer_not_found",
        "style_not_found",
        "invalid_scale",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for ViewUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<SavedViewOutput>, CommandError> {
        let scale = input.scale.as_deref().map(parse_scale).transpose()?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut v = find(p, input.view_id)?.clone();
        if let Some(n) = &input.name {
            check_name(p, n, Some(v.id))?;
            v.name = n.trim().to_owned();
        }
        if let Some(l) = input.level_id {
            v.level_id = l;
        }
        if let Some(l) = input.layers {
            v.layers = l;
        }
        if let Some(ph) = input.phase {
            v.phase = ph;
        }
        if let Some(s) = scale {
            v.scale = s;
        }
        if let Some(s) = input.style_id {
            v.style_id = s;
        }
        if let Some(b) = input.bbox {
            v.bbox = b;
        }
        check_settings(p, &v)?;
        let before = p.views.clone();
        let slot = p
            .views
            .iter_mut()
            .find(|x| x.id == v.id)
            .expect("vue trouvée");
        *slot = v;
        Ok(Done {
            output: SavedViewOutput {
                view_id: input.view_id,
            },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- view.delete -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Vue enregistrée.
    pub view_id: ProjectId,
}

pub struct ViewDelete;
impl CommandInfo for ViewDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "view.delete";
    const SUMMARY_KEY: &'static str = "view-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found", "view_in_use"];
}
impl Mutation<Workspace> for ViewDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        find(p, input.view_id)?;
        // Vue posée sur une feuille (REQ-09, S11.1).
        if crate::sheet::uses_view(p, input.view_id) {
            return Err(CommandError::new("view_in_use")
                .param("view_id", input.view_id.to_string())
                .at("/view_id"));
        }
        let before = p.views.clone();
        p.views.retain(|v| v.id != input.view_id);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

// --- view.restore ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Vues enregistrées à remettre.
    pub views: Vec<SavedView>,
}

/// `view.restore` : remet les vues enregistrées (annulation des commandes `view.save`,
/// `view.update`, `view.delete`).
pub struct ViewRestore;
impl CommandInfo for ViewRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "view.restore";
    const SUMMARY_KEY: &'static str = "view-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for ViewRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.views, input.views);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

// --- view.list -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

/// Sorte de vue enregistrée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ViewKind {
    Plan,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedView {
    pub view_id: ProjectId,
    pub name: String,
    /// Sorte de vue (REQ-10).
    pub kind: ViewKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub builtin: Option<BuiltinView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Calques visibles ; absent : tous.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layers: Option<Vec<ProjectId>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<ViewPhase>,
    /// Échelle `1:50`.
    pub scale: String,
    pub style_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bbox: Option<[f64; 4]>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub views: Vec<ListedView>,
}

pub struct ViewList;
impl CommandInfo for ViewList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "view.list";
    const SUMMARY_KEY: &'static str = "view-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for ViewList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(ListOutput {
            views: p
                .views
                .iter()
                .map(|v| ListedView {
                    view_id: v.id,
                    name: v.name.clone(),
                    kind: ViewKind::Plan,
                    builtin: v.builtin,
                    level_id: v.level_id,
                    layers: v.layers.clone(),
                    phase: v.phase,
                    scale: format!("1:{}", v.scale),
                    style_id: v.style_id.clone(),
                    bbox: v.bbox,
                })
                .collect(),
        })
    }
}

// --- view.apply ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplyInput {
    /// Document visé.
    pub doc: String,
    /// Vue enregistrée à appliquer.
    pub view_id: ProjectId,
    /// Vue ouverte qui reprend ses réglages (par défaut `plan`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_view_id: Option<String>,
}

/// `view.apply` : état d'affichage seulement (session), le projet ne change pas.
pub struct ViewApply;
impl CommandInfo for ViewApply {
    type Input = ApplyInput;
    type Output = Nothing;
    const NAME: &'static str = "view.apply";
    const SUMMARY_KEY: &'static str = "view-apply-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}
impl Session<Workspace> for ViewApply {
    fn run(&self, input: ApplyInput, ws: &mut Workspace) -> Result<Nothing, CommandError> {
        let doc = ws.doc_mut(&input.doc)?;
        let saved = find(&doc.project, input.view_id)?.clone();
        let target = input.target_view_id.as_deref().unwrap_or(DEFAULT_VIEW);
        let v = doc
            .views
            .get_mut(target)
            .ok_or_else(|| crate::view::view_not_found(target).at("/target_view_id"))?;
        apply(&doc.project, &saved, v);
        Ok(Nothing {})
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ViewSave)?;
    reg.register_mutation(ViewUpdate)?;
    reg.register_mutation(ViewDelete)?;
    reg.register_mutation(ViewRestore)?;
    reg.register_query(ViewList)?;
    reg.register_session(ViewApply)
}
