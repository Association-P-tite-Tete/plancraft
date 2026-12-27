//! Remarques liées aux objets et échanges BCF 3.0 (S12.11).
//!
//! Une remarque (`Issue`) porte un sujet, des commentaires et des points de vue (caméra,
//! objets sélectionnés par GlobalId IFC, capture). Les objets du projet ont pour GlobalId
//! celui de l'export IFC (dérivé de leur identifiant) : la liaison se fait par ce GlobalId, et un
//! GlobalId absent du projet est gardé (REQ-05). Commandes : `issue.create`, `issue.list`,
//! `issue.open` (caméra et sélection dans la vue 3D, REQ-04), `issue.restore` (inverse
//! commun), `bcf.export` et `bcf.import`.

use std::collections::BTreeMap;

use plancraft_io::bcf::{self, BcfError, Snapshot};
use plancraft_io::ifc::step::{global_id, parse_global_id};
use plancraft_model::{
    Asset, Issue, IssueCamera, IssueComment, IssueViewpoint, Project, ProjectId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::view3d::{CameraPose, DEFAULT_VIEW_3D};
use crate::{
    codes, CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry, Session,
};

/// Type et statut d'une remarque créée.
const DEFAULT_TYPE: &str = "Issue";
const DEFAULT_STATUS: &str = "Open";
/// Rapport largeur / hauteur des points de vue créés.
const DEFAULT_ASPECT: f64 = 16.0 / 9.0;

/// GlobalId IFC d'un objet du projet.
pub fn ifc_guid(id: ProjectId) -> String {
    global_id(*id.as_bytes())
}

/// Objet du projet désigné par un GlobalId IFC, s'il existe.
pub fn object_of(p: &Project, guid: &str) -> Option<ProjectId> {
    let id = ProjectId::from_bytes(parse_global_id(guid)?);
    crate::describe::find_object(p, id).map(|o| o.id)
}

fn issue_not_found(id: ProjectId) -> CommandError {
    CommandError::new("issue_not_found")
        .param("issue_id", id.to_string())
        .at("/issue_id")
}

// --- issue.restore ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    pub doc: String,
    /// Remarques complètes à remettre.
    pub issues: Vec<Issue>,
}

pub struct IssueRestore;
impl CommandInfo for IssueRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "issue.restore";
    const SUMMARY_KEY: &'static str = "issue-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "issues": []}"#,
        output: r#"{}"#,
    }];
}
impl Mutation<Workspace> for IssueRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.issues, input.issues);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

fn restore(doc: &str, issues: Vec<Issue>) -> Inverse {
    Inverse::new(
        IssueRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            issues,
        },
    )
}

// --- issue.create ----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    pub doc: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    /// Objets concernés ; absent : la sélection du document.
    #[serde(default)]
    pub object_ids: Option<Vec<ProjectId>>,
    /// Premier commentaire.
    #[serde(default)]
    pub comment: Option<String>,
    /// Auteur (`PlanCraft` par défaut).
    #[serde(default)]
    pub author: Option<String>,
    /// Capture : ressource du projet déjà chargée (`asset.add`), PNG ou JPEG.
    #[serde(default)]
    pub snapshot_asset_id: Option<String>,
    /// Signalement tel qu'il a été créé (rejeu) : identifiants, date et caméra compris.
    #[serde(default)]
    pub issue: Option<Box<Issue>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateOutput {
    pub issue_id: ProjectId,
    /// GlobalId IFC des objets liés.
    pub ifc_guids: Vec<String>,
    /// Signalement créé, gardé pour le rejeu.
    #[serde(skip)]
    #[schemars(skip)]
    recorded: Box<Issue>,
}

pub struct IssueCreate;
impl CommandInfo for IssueCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "issue.create";
    const SUMMARY_KEY: &'static str = "issue-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "object_not_found",
        "asset_not_found",
        "invalid_input",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "title": "Linteau à vérifier", "object_ids": [], "comment": "Portée à confirmer."}"#,
        output: r#"{"issue_id": "01a24f84-4c00-7000-8000-000000000003", "ifc_guids": []}"#,
    }];
}
impl Mutation<Workspace> for IssueCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        if input.title.trim().is_empty() {
            return Err(CommandError::new(codes::INVALID_INPUT)
                .param("command", Self::NAME)
                .param("field", "/title")
                .at("/title"));
        }
        let now = ws.now().0;
        let (issue_id, vp_id, c_id) = (ws.new_id(), ws.new_id(), ws.new_id());
        let d = ws.doc(&input.doc)?;
        // Rejeu : ni la sélection du moment, ni des objets supprimés depuis ne comptent.
        let ids = match &input.issue {
            Some(_) => Vec::new(),
            None => input
                .object_ids
                .clone()
                .unwrap_or_else(|| d.selection.clone()),
        };
        for (k, id) in ids.iter().enumerate() {
            if crate::describe::find_object(&d.project, *id).is_none() {
                return Err(CommandError::new("object_not_found")
                    .param("object_id", id.to_string())
                    .at(format!("/object_ids/{k}")));
            }
        }
        if let Some(a) = &input.snapshot_asset_id {
            if !d.project.assets.contains_key(a) {
                return Err(CommandError::new("asset_not_found")
                    .param("asset_id", a.clone())
                    .at("/snapshot_asset_id"));
            }
        }
        // Caméra : celle de la vue 3D du document (posée ou cadrage automatique).
        let camera = d.views_3d.get(DEFAULT_VIEW_3D).map(|v| {
            let c = v.camera(&d.project);
            let b = c.basis();
            IssueCamera {
                position: c.position,
                direction: b.forward,
                up: b.up,
                fov_deg: Some(c.fov_deg),
                view_height: None,
                aspect_ratio: DEFAULT_ASPECT,
            }
        });
        let author = input
            .author
            .clone()
            .filter(|a| !a.trim().is_empty())
            .unwrap_or_else(|| "PlanCraft".to_owned());
        let guids: Vec<String> = ids.iter().map(|id| ifc_guid(*id)).collect();
        let made = Issue {
            id: issue_id,
            title: input.title.trim().to_owned(),
            topic_type: DEFAULT_TYPE.into(),
            status: DEFAULT_STATUS.into(),
            priority: None,
            labels: Vec::new(),
            created_at: now.clone(),
            author: author.clone(),
            modified_at: None,
            modified_by: None,
            assigned_to: None,
            description: input.description.filter(|t| !t.trim().is_empty()),
            comments: input
                .comment
                .filter(|t| !t.trim().is_empty())
                .map(|text| IssueComment {
                    id: c_id,
                    date: now,
                    author,
                    text: Some(text),
                    viewpoint_id: Some(vp_id),
                })
                .into_iter()
                .collect(),
            viewpoints: vec![IssueViewpoint {
                id: vp_id,
                camera,
                ifc_guids: guids,
                snapshot_asset_id: input.snapshot_asset_id,
            }],
        };
        let issue = input.issue.unwrap_or_else(|| Box::new(made));
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if p.issues.iter().any(|i| i.id == issue.id) {
            return Err(CommandError::new(codes::INVALID_INPUT)
                .param("command", Self::NAME)
                .param("field", "/issue/id")
                .at("/issue/id"));
        }
        let before = p.issues.clone();
        p.issues.push((*issue).clone());
        Ok(Done {
            output: CreateOutput {
                issue_id: issue.id,
                ifc_guids: issue
                    .viewpoints
                    .iter()
                    .flat_map(|v| v.ifc_guids.clone())
                    .collect(),
                recorded: issue,
            },
            inverse: restore(&input.doc, before),
        })
    }

    /// Rejeu à l'identique : la date, les identifiants et la caméra ne se recalculent pas.
    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["issue"] = serde_json::to_value(&output.recorded).expect("signalement sérialisable");
        v
    }
}

// --- issue.list ------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DocInput {
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IssueSummary {
    pub issue_id: ProjectId,
    pub title: String,
    pub status: String,
    pub topic_type: String,
    pub author: String,
    pub created_at: String,
    pub comments: usize,
    pub viewpoints: usize,
    /// Objets du projet liés (tous points de vue confondus).
    pub object_ids: Vec<ProjectId>,
    /// GlobalId sans objet dans le projet.
    pub missing_guids: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub issues: Vec<IssueSummary>,
}

fn links(p: &Project, i: &Issue) -> (Vec<ProjectId>, Vec<String>) {
    let (mut ids, mut missing) = (Vec::new(), Vec::new());
    for g in i.viewpoints.iter().flat_map(|v| &v.ifc_guids) {
        match object_of(p, g) {
            Some(id) if !ids.contains(&id) => ids.push(id),
            Some(_) => {}
            None if !missing.contains(g) => missing.push(g.clone()),
            None => {}
        }
    }
    (ids, missing)
}

pub struct IssueList;
impl CommandInfo for IssueList {
    type Input = DocInput;
    type Output = ListOutput;
    const NAME: &'static str = "issue.list";
    const SUMMARY_KEY: &'static str = "issue-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"issues": []}"#,
    }];
}
impl Query<Workspace> for IssueList {
    fn run(&self, input: DocInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(ListOutput {
            issues: p
                .issues
                .iter()
                .map(|i| {
                    let (object_ids, missing_guids) = links(p, i);
                    IssueSummary {
                        issue_id: i.id,
                        title: i.title.clone(),
                        status: i.status.clone(),
                        topic_type: i.topic_type.clone(),
                        author: i.author.clone(),
                        created_at: i.created_at.clone(),
                        comments: i.comments.len(),
                        viewpoints: i.viewpoints.len(),
                        object_ids,
                        missing_guids,
                    }
                })
                .collect(),
        })
    }
}

// --- issue.open ------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenInput {
    pub doc: String,
    pub issue_id: ProjectId,
    /// Point de vue ; absent : le premier.
    #[serde(default)]
    pub viewpoint_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct OpenOutput {
    /// Vue 3D réglée.
    pub view_id: String,
    /// Caméra appliquée.
    pub camera: bool,
    /// Objets sélectionnés.
    pub object_ids: Vec<ProjectId>,
    /// GlobalId sans objet dans le projet.
    pub missing_guids: Vec<String>,
}

pub struct IssueOpen;
impl CommandInfo for IssueOpen {
    type Input = OpenInput;
    type Output = OpenOutput;
    const NAME: &'static str = "issue.open";
    const SUMMARY_KEY: &'static str = "issue-open-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "issue_not_found", "viewpoint_not_found"];
}
impl Session<Workspace> for IssueOpen {
    fn run(&self, input: OpenInput, ws: &mut Workspace) -> Result<OpenOutput, CommandError> {
        let d = ws.doc(&input.doc)?;
        let issue = d
            .project
            .issues
            .iter()
            .find(|i| i.id == input.issue_id)
            .ok_or_else(|| issue_not_found(input.issue_id))?;
        let vp = match input.viewpoint_id {
            Some(id) => issue
                .viewpoints
                .iter()
                .find(|v| v.id == id)
                .ok_or_else(|| {
                    CommandError::new("viewpoint_not_found")
                        .param("viewpoint_id", id.to_string())
                        .at("/viewpoint_id")
                })?,
            None => match issue.viewpoints.first() {
                Some(v) => v,
                None => {
                    return Ok(OpenOutput {
                        view_id: DEFAULT_VIEW_3D.into(),
                        camera: false,
                        object_ids: Vec::new(),
                        missing_guids: Vec::new(),
                    })
                }
            },
        };
        let (mut ids, mut missing) = (Vec::new(), Vec::new());
        for g in &vp.ifc_guids {
            match object_of(&d.project, g) {
                Some(id) => ids.push(id),
                None => missing.push(g.clone()),
            }
        }
        let camera = vp.camera.clone();
        let d = ws.doc_mut(&input.doc)?;
        if let (Some(c), Some(v)) = (&camera, d.views_3d.get_mut(DEFAULT_VIEW_3D)) {
            // Point visé à 10 m dans la direction de visée.
            v.camera = Some(CameraPose {
                position: c.position,
                target: [
                    c.position[0] + 10_000.0 * c.direction[0],
                    c.position[1] + 10_000.0 * c.direction[1],
                    c.position[2] + 10_000.0 * c.direction[2],
                ],
            });
            if let Some(f) = c.fov_deg {
                v.fov_deg = f.clamp(10.0, 120.0);
            }
        }
        d.selection = ids.clone();
        Ok(OpenOutput {
            view_id: DEFAULT_VIEW_3D.into(),
            camera: camera.is_some(),
            object_ids: ids,
            missing_guids: missing,
        })
    }
}

// --- bcf.export ------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportInput {
    pub doc: String,
    /// Fichier `.bcf` écrit.
    pub path: String,
    /// Remarques exportées ; absent : toutes.
    #[serde(default)]
    pub topic_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExportOutput {
    pub path: String,
    /// Nombre de sujets écrits.
    pub topics: usize,
    pub bytes: u64,
}

pub struct BcfExport;
impl CommandInfo for BcfExport {
    type Input = ExportInput;
    type Output = ExportOutput;
    const NAME: &'static str = "bcf.export";
    const SUMMARY_KEY: &'static str = "issue-bcf-export-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "issue_not_found", "io_error"];
}
impl Query<Workspace> for BcfExport {
    fn run(&self, input: ExportInput, ws: &Workspace) -> Result<ExportOutput, CommandError> {
        let d = ws.doc(&input.doc)?;
        let p = &d.project;
        let issues: Vec<&Issue> = match &input.topic_ids {
            Some(ids) => ids
                .iter()
                .map(|id| {
                    p.issues
                        .iter()
                        .find(|i| i.id == *id)
                        .ok_or_else(|| issue_not_found(*id))
                })
                .collect::<Result<_, _>>()?,
            None => p.issues.iter().collect(),
        };
        let snapshot = |id: &str| -> Option<Snapshot> {
            Some(Snapshot {
                media_type: p.assets.get(id)?.media_type.clone(),
                bytes: d.assets.get(id)?.to_vec(),
            })
        };
        let bytes = bcf::write((p.id, &p.name), &issues, &snapshot)
            .map_err(|e| CommandError::new("io_error").param("detail", e.to_string()))?;
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| e.into_command_error())?;
        Ok(ExportOutput {
            path: input.path,
            topics: issues.len(),
            bytes: bytes.len() as u64,
        })
    }
}

// --- bcf.import ------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportInput {
    pub doc: String,
    /// Fichier `.bcf` lu (BCF 3.0).
    #[serde(default)]
    pub path: Option<String>,
    /// Remarques déjà lues, à la place de `path` (rejeu). Leurs captures sont des ressources
    /// gardées avec le projet.
    #[serde(default)]
    pub issues: Option<Vec<Issue>>,
}

/// Avertissement d'import.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ImportWarning {
    /// `object_not_found` : GlobalId sans objet dans le projet (remarque gardée).
    pub code: String,
    pub issue_id: ProjectId,
    pub ifc_guid: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ImportOutput {
    /// Remarques créées ou remplacées (même GUID de sujet).
    pub topics: usize,
    /// Liens résolus vers des objets du projet.
    pub linked: usize,
    pub warnings: Vec<ImportWarning>,
    /// Remarques lues, gardées pour le rejeu.
    #[serde(skip)]
    #[schemars(skip)]
    issues: Vec<Issue>,
}

/// Remarques déjà lues, avec leurs captures prises dans les ressources `kept` du projet.
fn kept_archive(
    kept: &BTreeMap<String, std::sync::Arc<Vec<u8>>>,
    issues: Vec<Issue>,
) -> Result<bcf::Archive, CommandError> {
    let mut snapshots = BTreeMap::new();
    for (i, issue) in issues.iter().enumerate() {
        for id in issue
            .viewpoints
            .iter()
            .filter_map(|v| v.snapshot_asset_id.as_ref())
        {
            let at = format!("/issues/{i}/viewpoints");
            let bytes = kept.get(id).ok_or_else(|| {
                CommandError::new("asset_not_found")
                    .param("asset_id", id.clone())
                    .at(at.clone())
            })?;
            let media_type = bcf::media_type(bytes).ok_or_else(|| {
                CommandError::new("unsupported_image")
                    .param("path", id.clone())
                    .at(at.clone())
            })?;
            let shot = Snapshot {
                media_type: media_type.to_owned(),
                bytes: bytes.to_vec(),
            };
            snapshots.insert(id.clone(), shot);
        }
    }
    Ok(bcf::Archive { issues, snapshots })
}

/// Titre et dates des remarques et de leurs commentaires.
fn check_issues(issues: &[Issue]) -> Result<(), CommandError> {
    let bad = |i: usize, what: &str| {
        CommandError::new("invalid_bcf")
            .param("detail", format!("{what}:{}", issues[i].id))
            .at(format!("/issues/{i}"))
    };
    for (i, issue) in issues.iter().enumerate() {
        if issue.title.trim().is_empty() {
            return Err(bad(i, "title"));
        }
        let mut dates = [Some(&issue.created_at), issue.modified_at.as_ref()]
            .into_iter()
            .flatten()
            .chain(issue.comments.iter().map(|c| &c.date));
        if !dates.all(|d| is_date_time(d)) {
            return Err(bad(i, "date"));
        }
    }
    Ok(())
}

/// Date et heure ISO 8601, avec ou sans fuseau.
fn is_date_time(s: &str) -> bool {
    s.parse::<jiff::Timestamp>().is_ok() || s.parse::<jiff::civil::DateTime>().is_ok()
}

/// Lit le fichier BCF `path`.
fn read_bcf(ws: &Workspace, path: &str) -> Result<bcf::Archive, CommandError> {
    let bytes = ws
        .env()
        .read_file(path)
        .map_err(|e| e.into_command_error())?;
    bcf::read(&bytes).map_err(|e| match e {
        BcfError::Invalid(detail) => CommandError::new("invalid_bcf")
            .param("detail", detail)
            .at("/path"),
        BcfError::Unsupported(v) => CommandError::new("unsupported_version")
            .param("version", v)
            .param("supported", "3.0")
            .at("/path"),
    })
}

pub struct BcfImport;
impl CommandInfo for BcfImport {
    type Input = ImportInput;
    type Output = ImportOutput;
    const NAME: &'static str = "bcf.import";
    const SUMMARY_KEY: &'static str = "issue-bcf-import-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "invalid_bcf",
        "unsupported_version",
        "io_error",
        "file_not_found",
        "asset_not_found",
        "unsupported_image",
    ];
}
impl Mutation<Workspace> for BcfImport {
    fn run(
        &self,
        input: ImportInput,
        ws: &mut Workspace,
    ) -> Result<Done<ImportOutput>, CommandError> {
        let archive = match (input.path, input.issues) {
            (Some(path), None) => read_bcf(ws, &path)?,
            // Rejeu : les captures viennent des ressources gardées avec le projet.
            (None, Some(issues)) => kept_archive(&ws.doc(&input.doc)?.assets, issues)?,
            _ => {
                return Err(
                    crate::wall::invalid(Self::NAME, "/path").param("detail", "one_of:path,issues")
                )
            }
        };
        // Une remarque de l'historique a pu être lue avant ce contrôle : le rejeu la garde.
        if !ws.replaying() {
            check_issues(&archive.issues)?;
        }
        let issues = archive.issues;
        let d = ws.doc_mut(&input.doc)?;
        let mut linked = 0;
        let mut warnings = Vec::new();
        for i in &issues {
            let (ids, missing) = links(&d.project, i);
            linked += ids.len();
            warnings.extend(missing.into_iter().map(|g| ImportWarning {
                code: "object_not_found".into(),
                issue_id: i.id,
                ifc_guid: g,
            }));
        }
        let mut added = Vec::new();
        for (id, s) in archive.snapshots {
            let size = s.bytes.len() as u64;
            let bytes = || std::sync::Arc::new(s.bytes);
            d.assets.entry(id.clone()).or_insert_with(bytes);
            d.project.assets.entry(id.clone()).or_insert_with(|| {
                added.push(id);
                Asset {
                    media_type: s.media_type,
                    size,
                    name: None,
                }
            });
        }
        let before = d.project.issues.clone();
        let topics = issues.len();
        for i in issues.clone() {
            match d.project.issues.iter_mut().find(|x| x.id == i.id) {
                Some(x) => *x = i,
                None => d.project.issues.push(i),
            }
        }
        Ok(Done {
            output: ImportOutput {
                topics,
                linked,
                warnings,
                issues,
            },
            // Annuler retire aussi les captures que l'import a ajoutées.
            inverse: crate::file::and_remove(&input.doc, restore(&input.doc, before), added),
        })
    }

    /// Rejeu sans relire le fichier : remarques et captures telles qu'elles ont été lues.
    fn recorded_input(&self, input: &Value, output: &ImportOutput) -> Value {
        let mut v = input.clone();
        if let Some(o) = v.as_object_mut() {
            o.remove("path");
            let issues = serde_json::to_value(&output.issues).expect("remarques sérialisables");
            o.insert("issues".into(), issues);
        }
        v
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(IssueRestore)?;
    reg.register_mutation(IssueCreate)?;
    reg.register_query(IssueList)?;
    reg.register_session(IssueOpen)?;
    reg.register_query(BcfExport)?;
    reg.register_mutation(BcfImport)
}
