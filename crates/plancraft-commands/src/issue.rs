//! Remarques liées aux objets et échanges BCF 3.0 (S12.11).
//!
//! Une remarque (`Issue`) porte un sujet, des commentaires et des points de vue (caméra,
//! objets sélectionnés par GlobalId IFC, capture). Les objets du projet ont pour GlobalId
//! celui de l'export IFC (dérivé de leur identifiant) : la liaison se fait par ce GlobalId, et un
//! GlobalId absent du projet est gardé (REQ-05). Commandes : `issue.create`, `issue.list`,
//! `issue.open` (caméra et sélection dans la vue 3D, REQ-04), `issue.restore` (inverse
//! commun), `bcf.export` et `bcf.import`.

use std::collections::{BTreeMap, HashMap, HashSet};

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

/// Niveau désigné par un GlobalId IFC : la page de revue y rattache une remarque sans objet.
fn level_by(p: &Project, guid: &str) -> Option<ProjectId> {
    let id = ProjectId::from_bytes(parse_global_id(guid)?);
    p.levels.iter().any(|l| l.id == id).then_some(id)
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
        let found = crate::describe::locate(&d.project, &ids);
        for (k, id) in ids.iter().enumerate() {
            if !found.contains_key(id) {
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
    /// Premier commentaire écrit, sinon la description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Niveau de la remarque : celui du premier objet lié, sinon celui qu'elle désigne ou celui où
    /// est la caméra.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Endroit montré sur ce niveau, en mm, quand la caméra regarde vers le bas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub issues: Vec<IssueSummary>,
}

/// Objets du projet que désignent des GlobalId, avec leur niveau : le projet est parcouru une
/// fois, quel que soit le nombre de remarques.
struct Objects<'a> {
    p: &'a Project,
    levels: HashMap<ProjectId, ProjectId>,
}

impl<'a> Objects<'a> {
    fn of<'g>(p: &'a Project, guids: impl Iterator<Item = &'g String>) -> Self {
        let ids: Vec<ProjectId> = guids
            .filter_map(|g| parse_global_id(g).map(ProjectId::from_bytes))
            .collect();
        let found = crate::describe::locate(p, &ids);
        let levels = found.into_iter().map(|(id, (_, l))| (id, l)).collect();
        Self { p, levels }
    }

    fn of_issues(p: &'a Project, issues: &[Issue]) -> Self {
        Self::of(p, issues.iter().flat_map(guids))
    }

    /// Objets désignés, sans doublon et dans l'ordre, puis GlobalId sans objet ni niveau.
    fn links<'g>(&self, guids: impl Iterator<Item = &'g String>) -> (Vec<ProjectId>, Vec<String>) {
        let (mut ids, mut missing) = (Vec::new(), Vec::new());
        let mut seen = HashSet::new();
        for g in guids.filter(|g| seen.insert(g.as_str())) {
            match parse_global_id(g).map(ProjectId::from_bytes) {
                Some(id) if self.levels.contains_key(&id) => ids.push(id),
                Some(_) if level_by(self.p, g).is_some() => {}
                _ => missing.push(g.clone()),
            }
        }
        (ids, missing)
    }
}

fn guids(i: &Issue) -> impl Iterator<Item = &String> {
    i.viewpoints.iter().flat_map(|v| &v.ifc_guids)
}

/// Texte d'une remarque : premier commentaire écrit, sinon sa description.
fn text(i: &Issue) -> Option<String> {
    i.comments
        .iter()
        .find_map(|c| c.text.clone())
        .or_else(|| i.description.clone())
}

/// Endroit montré par la caméra d'un point de vue : là où sa visée touche le plancher de `level`,
/// si elle regarde vers le bas.
fn point_of(p: &Project, v: &IssueViewpoint, level: ProjectId) -> Option<[f64; 2]> {
    let c = v.camera.as_ref()?;
    let floor = p.levels.iter().find(|l| l.id == level)?.elevation;
    let [dx, dy, dz] = c.direction;
    let k = (floor - c.position[2]) / dz;
    let down = dz < -0.2 * (dx * dx + dy * dy + dz * dz).sqrt();
    let at = [c.position[0] + k * dx, c.position[1] + k * dy];
    (down && k >= 0.0 && at.iter().all(|x| x.is_finite())).then_some(at)
}

/// Niveau d'une remarque : celui du premier objet lié, celui qu'elle désigne, sinon le plus haut
/// sous la caméra.
fn level_of(objects: &Objects, i: &Issue, ids: &[ProjectId]) -> Option<ProjectId> {
    let p = objects.p;
    ids.first()
        .and_then(|id| objects.levels.get(id).copied())
        .or_else(|| guids(i).find_map(|g| level_by(p, g)))
        .or_else(|| {
            let z = i
                .viewpoints
                .iter()
                .find_map(|v| v.camera.as_ref())?
                .position[2];
            p.levels
                .iter()
                .filter(|l| l.elevation <= z)
                .max_by(|a, b| a.elevation.total_cmp(&b.elevation))
                .map(|l| l.id)
        })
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
        let objects = Objects::of_issues(p, &p.issues);
        Ok(ListOutput {
            issues: p
                .issues
                .iter()
                .map(|i| {
                    let (object_ids, missing_guids) = objects.links(guids(i));
                    let level_id = level_of(&objects, i, &object_ids);
                    IssueSummary {
                        text: text(i),
                        point: level_id
                            .and_then(|l| i.viewpoints.iter().find_map(|v| point_of(p, v, l))),
                        level_id,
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
        let (ids, missing) =
            Objects::of(&d.project, vp.ifc_guids.iter()).links(vp.ifc_guids.iter());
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
    /// Captures laissées de côté : absentes du fichier, ni PNG ni JPEG, illisibles ou trop grandes.
    /// Leur remarque est gardée.
    pub skipped_snapshots: usize,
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
    Ok(bcf::Archive {
        issues,
        snapshots,
        skipped_snapshots: 0,
    })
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
        // Le détail technique nomme le fichier en cause dans l'archive.
        BcfError::TooLarge(detail) => CommandError::new("bcf_too_large")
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
        "bcf_too_large",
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
        let objects = Objects::of_issues(&d.project, &issues);
        for i in &issues {
            let (ids, missing) = objects.links(guids(i));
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
        let mut at: HashMap<ProjectId, usize> =
            (before.iter().enumerate().map(|(k, i)| (i.id, k))).collect();
        for i in issues.clone() {
            let list = &mut d.project.issues;
            match at.get(&i.id) {
                Some(k) => list[*k] = i,
                None => {
                    at.insert(i.id, list.len());
                    list.push(i);
                }
            }
        }
        Ok(Done {
            output: ImportOutput {
                topics,
                linked,
                skipped_snapshots: archive.skipped_snapshots,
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
