//! Désordres constatés en visite (S21.3) : `defect.add`, `defect.update`, `defect.delete`,
//! `defect.list`, `defect.restore`.
//!
//! Un désordre est un repère numéroté posé sur le plan d'un niveau, avec type, gravité,
//! commentaire, photos et direction de prise de vue. Les photos sont gardées telles quelles
//! dans le paquet du projet (ressources) ; le rapport de visite (`visit.report`) n'en reprend
//! que les pixels et n'écrit leur position GPS que sur demande.

use std::collections::BTreeMap;
use std::sync::Arc;

use plancraft_model::{sha256_hex, Asset, Defect, DefectKind, Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::Inverse;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Mutation, Query, Registry};

fn defect_not_found(id: ProjectId) -> CommandError {
    CommandError::new("defect_not_found")
        .param("defect_id", id.to_string())
        .at("/defect_id")
}

fn invalid(path: &str, reason: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("reason", reason.to_owned())
        .at(path.to_owned())
}

fn check(severity: u8, view_dir: Option<f64>) -> Result<(), CommandError> {
    if !(1..=3).contains(&severity) {
        return Err(invalid("/severity", "severity_out_of_range"));
    }
    if view_dir.is_some_and(|d| !d.is_finite()) {
        return Err(invalid("/view_dir_deg", "not_finite"));
    }
    Ok(())
}

/// Direction ramenée dans `[0, 360)`.
fn norm(d: f64) -> f64 {
    let r = d.rem_euclid(360.0);
    if r >= 360.0 {
        0.0
    } else {
        r
    }
}

fn clean(s: Option<String>) -> Option<String> {
    s.map(|c| c.trim().to_owned()).filter(|c| !c.is_empty())
}

/// Annulation : remet les désordres et les ressources du projet.
fn restore(ws: &Workspace, doc: &str) -> Result<Inverse, CommandError> {
    let p = &ws.doc(doc)?.project;
    Ok(Inverse::new(
        DefectRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            defects: p.defects.clone(),
            assets: p.assets.clone(),
        },
    ))
}

/// Lit, contrôle et range les photos `paths` dans le document ; rend leurs ressources.
fn add_photos(
    ws: &mut Workspace,
    doc: &str,
    paths: &[String],
    existing: &[String],
) -> Result<Vec<String>, CommandError> {
    let max = ws.max_asset_bytes;
    let mut loaded = Vec::new();
    for (i, path) in paths.iter().enumerate() {
        let bytes = ws
            .env()
            .read_file(path)
            .map_err(|e| e.into_command_error().at(format!("/photos/{i}")))?;
        let unsupported = || {
            CommandError::new("unsupported_image")
                .param("path", path.clone())
                .at(format!("/photos/{i}"))
        };
        let kind = plancraft_io::underlay::sniff(&bytes).ok_or_else(unsupported)?;
        if kind == plancraft_io::underlay::Kind::Pdf {
            return Err(unsupported());
        }
        if bytes.len() as u64 > max {
            return Err(CommandError::new("asset_too_large")
                .param("size", bytes.len() as u64)
                .param("max", max)
                .at(format!("/photos/{i}")));
        }
        // Décodée en entier : une image illisible manquerait au rapport de visite sans un mot.
        if plancraft_io::underlay::decode_image(&bytes).is_err() {
            return Err(unsupported());
        }
        let name = path
            .rsplit(['/', '\\'])
            .next()
            .filter(|n| !n.is_empty())
            .map(str::to_owned);
        loaded.push((sha256_hex(&bytes), kind.media_type(), name, bytes));
    }
    let direct = !ws.replaying();
    let d = ws.doc(doc)?;
    // Une photo de l'historique a pu être admise avant ce contrôle : le rejeu la garde.
    for (i, id) in existing.iter().enumerate().filter(|_| direct) {
        // Une photo déjà portée par un désordre a été contrôlée à son ajout.
        let known = d.project.defects.iter().any(|x| x.photos.contains(id));
        let bad = |b: &Arc<Vec<u8>>| plancraft_io::underlay::decode_image(b).is_err();
        if !known && d.assets.get(id).is_some_and(bad) {
            return Err(CommandError::new("unsupported_image")
                .param("path", id.clone())
                .at(format!("/asset_ids/{i}")));
        }
    }
    let d = ws.doc_mut(doc)?;
    for (i, id) in existing.iter().enumerate() {
        // Octets gardés dans le paquet ; la fiche de la ressource est refaite si une annulation
        // l'a retirée (rejeu).
        let kind = d
            .assets
            .get(id)
            .and_then(|b| plancraft_io::underlay::sniff(b).map(|k| (k, b.len() as u64)))
            .filter(|(k, _)| *k != plancraft_io::underlay::Kind::Pdf);
        let Some((kind, size)) = kind else {
            return Err(CommandError::new("asset_not_found")
                .param("asset_id", id.clone())
                .at(format!("/asset_ids/{i}")));
        };
        d.project.assets.entry(id.clone()).or_insert(Asset {
            media_type: kind.media_type().to_owned(),
            size,
            name: None,
        });
    }
    let mut ids: Vec<String> = existing.to_vec();
    for (id, media_type, name, bytes) in loaded {
        let size = bytes.len() as u64;
        d.assets
            .entry(id.clone())
            .or_insert_with(|| Arc::new(bytes));
        d.project.assets.entry(id.clone()).or_insert(Asset {
            media_type: media_type.to_owned(),
            size,
            name,
        });
        ids.push(id);
    }
    Ok(ids)
}

fn find(p: &Project, id: ProjectId) -> Result<usize, CommandError> {
    p.defects
        .iter()
        .position(|d| d.id == id)
        .ok_or_else(|| defect_not_found(id))
}

// --- defect.restore ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub defects: Vec<Defect>,
    /// Ressources du projet à remettre.
    pub assets: BTreeMap<String, Asset>,
}

/// `defect.restore` : remet les désordres et les ressources (annulation des commandes
/// `defect.*`).
pub struct DefectRestore;
impl CommandInfo for DefectRestore {
    type Input = RestoreInput;
    type Output = crate::file::Nothing;
    const NAME: &'static str = "defect.restore";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "defects": [], "assets": {}}"#,
        output: r#"{}"#,
    }];
    const SUMMARY_KEY: &'static str = "defect-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for DefectRestore {
    fn run(
        &self,
        input: RestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<crate::file::Nothing>, CommandError> {
        let inverse = restore(ws, &input.doc)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        p.defects = input.defects;
        p.assets = input.assets;
        Ok(Done {
            output: crate::file::Nothing {},
            inverse,
        })
    }
}

// --- defect.add --------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Position en plan `[x, y]`, en mm.
    pub position: [f64; 2],
    pub kind: DefectKind,
    /// Gravité : 1 (mineure), 2 (moyenne), 3 (grave).
    pub severity: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Photos à joindre : fichiers de l'hôte (PNG, JPEG, WebP, TIFF).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub photos: Vec<String>,
    /// Photos déjà dans le projet (`asset.add`), jointes avant celles de `photos`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asset_ids: Vec<String>,
    /// Direction de prise de vue en plan, en degrés, sens trigonométrique depuis l'axe +X.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_dir_deg: Option<f64>,
    /// Identifiant imposé (rejeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defect_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AddOutput {
    pub defect_id: ProjectId,
    /// Numéro du repère.
    pub number: u32,
    /// Photos jointes (ressources du projet).
    pub photos: Vec<String>,
}

/// `defect.add` : pose un repère de désordre numéroté (REQ-01), avec ses photos (REQ-02) et sa
/// direction de prise de vue (REQ-04).
pub struct DefectAdd;
impl CommandInfo for DefectAdd {
    type Input = AddInput;
    type Output = AddOutput;
    const NAME: &'static str = "defect.add";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "position": [1000, 1000], "kind": "crack", "severity": 2}"#,
        output: r#"{"defect_id": "01a24f84-4c00-7000-8000-000000000003", "number": 1, "photos": []}"#,
    }];
    const SUMMARY_KEY: &'static str = "defect-add-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "unsupported_image",
        "asset_not_found",
        "asset_too_large",
        "file_not_found",
        "io_error",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for DefectAdd {
    fn run(&self, input: AddInput, ws: &mut Workspace) -> Result<Done<AddOutput>, CommandError> {
        check(input.severity, input.view_dir_deg)?;
        let p = &ws.doc(&input.doc)?.project;
        if !p.levels.iter().any(|l| l.id == input.level_id) {
            return Err(CommandError::new("level_not_found")
                .param("level_id", input.level_id.to_string())
                .at("/level_id"));
        }
        let id = input.defect_id.unwrap_or_else(|| ws.new_id());
        if ws
            .doc(&input.doc)?
            .project
            .defects
            .iter()
            .any(|d| d.id == id)
        {
            return Err(invalid("/defect_id", "id_taken"));
        }
        let inverse = restore(ws, &input.doc)?;
        let photos = add_photos(ws, &input.doc, &input.photos, &input.asset_ids)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let number = p.defects.iter().map(|d| d.number).max().unwrap_or(0) + 1;
        p.defects.push(Defect {
            id,
            number,
            level_id: input.level_id,
            position: input.position,
            kind: input.kind,
            severity: input.severity,
            comment: clean(input.comment),
            photos: photos.clone(),
            view_dir_deg: input.view_dir_deg.map(norm),
        });
        Ok(Done {
            output: AddOutput {
                defect_id: id,
                number,
                photos,
            },
            inverse,
        })
    }

    /// Rejeu sans relire les fichiers : les photos sont désignées par leur ressource.
    fn recorded_input(&self, input: &Value, output: &AddOutput) -> Value {
        let mut v = input.clone();
        if let Some(o) = v.as_object_mut() {
            o.remove("photos");
            o.insert("asset_ids".into(), serde_json::json!(output.photos));
            o.insert("defect_id".into(), output.defect_id.to_string().into());
        }
        v
    }
}

// --- defect.update -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub defect_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<DefectKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<u8>,
    /// Commentaire ; vide : effacé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Photos à ajouter : fichiers de l'hôte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub add_photos: Vec<String>,
    /// Photos à ajouter, déjà dans le projet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asset_ids: Vec<String>,
    /// Photos à retirer du repère (ressources).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove_photos: Vec<String>,
    /// Direction de prise de vue ; `null` l'efface.
    #[serde(
        default,
        deserialize_with = "crate::template::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub view_dir_deg: Option<Option<f64>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DefectOutput {
    pub defect_id: ProjectId,
    /// Photos du repère après modification (ressources).
    pub photos: Vec<String>,
}

/// `defect.update` : modifie un désordre ; son numéro ne change pas.
pub struct DefectUpdate;
impl CommandInfo for DefectUpdate {
    type Input = UpdateInput;
    type Output = DefectOutput;
    const NAME: &'static str = "defect.update";
    const SUMMARY_KEY: &'static str = "defect-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "defect_not_found",
        "unsupported_image",
        "asset_not_found",
        "asset_too_large",
        "file_not_found",
        "io_error",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for DefectUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<DefectOutput>, CommandError> {
        let i = find(&ws.doc(&input.doc)?.project, input.defect_id)?;
        let current = ws.doc(&input.doc)?.project.defects[i].clone();
        check(
            input.severity.unwrap_or(current.severity),
            input.view_dir_deg.flatten(),
        )?;
        let inverse = restore(ws, &input.doc)?;
        let added = add_photos(ws, &input.doc, &input.add_photos, &input.asset_ids)?;
        let d = &mut ws.doc_mut(&input.doc)?.project.defects[i];
        if let Some(p) = input.position {
            d.position = p;
        }
        if let Some(k) = input.kind {
            d.kind = k;
        }
        if let Some(s) = input.severity {
            d.severity = s;
        }
        if let Some(c) = input.comment {
            d.comment = clean(Some(c));
        }
        d.photos.retain(|p| !input.remove_photos.contains(p));
        for a in added {
            if !d.photos.contains(&a) {
                d.photos.push(a);
            }
        }
        if let Some(v) = input.view_dir_deg {
            d.view_dir_deg = v.map(norm);
        }
        let photos = d.photos.clone();
        Ok(Done {
            output: DefectOutput {
                defect_id: input.defect_id,
                photos,
            },
            inverse,
        })
    }

    /// Rejeu sans relire les fichiers : les photos ajoutées sont désignées par leur ressource.
    fn recorded_input(&self, input: &Value, output: &DefectOutput) -> Value {
        let mut v = input.clone();
        if let Some(o) = v.as_object_mut() {
            if o.remove("add_photos").is_some() {
                o.insert("asset_ids".into(), serde_json::json!(output.photos));
            }
        }
        v
    }
}

// --- defect.delete -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub defect_id: ProjectId,
}

/// `defect.delete` : retire un désordre ; les autres gardent leur numéro.
pub struct DefectDelete;
impl CommandInfo for DefectDelete {
    type Input = DeleteInput;
    type Output = crate::file::Nothing;
    const NAME: &'static str = "defect.delete";
    const SUMMARY_KEY: &'static str = "defect-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "defect_not_found"];
}
impl Mutation<Workspace> for DefectDelete {
    fn run(
        &self,
        input: DeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<crate::file::Nothing>, CommandError> {
        let i = find(&ws.doc(&input.doc)?.project, input.defect_id)?;
        let inverse = restore(ws, &input.doc)?;
        ws.doc_mut(&input.doc)?.project.defects.remove(i);
        Ok(Done {
            output: crate::file::Nothing {},
            inverse,
        })
    }
}

// --- defect.list -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Niveau ; absent : tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedPhoto {
    pub asset_id: String,
    pub media_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedDefect {
    pub defect_id: ProjectId,
    pub number: u32,
    pub level_id: ProjectId,
    pub position: [f64; 2],
    /// Pièce où se trouve le repère, calculée d'après sa position (S24.19/REQ-09) ; un repère
    /// posé sur un mur va à la pièce la plus proche. Absente : hors de toute pièce.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Nom de cette pièce.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_name: Option<String>,
    pub kind: DefectKind,
    /// Type dans la langue du projet.
    pub kind_label: String,
    pub severity: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    pub photos: Vec<ListedPhoto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view_dir_deg: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub defects: Vec<ListedDefect>,
}

/// Distance au contour d'une pièce en deçà de laquelle un repère posé hors d'elle (sur un mur)
/// lui est rattaché, en mm.
const ROOM_REACH: f64 = 500.0;

/// Pièce du repère `d` : celle qui le contient, sinon la plus proche à [`ROOM_REACH`] près.
fn room_of<'a>(p: &'a Project, d: &Defect) -> Option<&'a plancraft_model::Room> {
    use plancraft_geom::{ceiling::contains, siteplan::closest_on_segment};
    let level = p.levels.iter().find(|l| l.id == d.level_id)?;
    let gap = |r: &plancraft_model::Room| {
        r.polygon
            .iter()
            .flat_map(|ring| ring.iter().zip(ring.iter().cycle().skip(1)))
            .map(|(a, b)| {
                let q = closest_on_segment(d.position, *a, *b);
                (q[0] - d.position[0]).hypot(q[1] - d.position[1])
            })
            .fold(f64::INFINITY, f64::min)
    };
    let inside = level
        .rooms
        .iter()
        .find(|r| contains(&r.polygon, d.position));
    inside.or_else(|| {
        level
            .rooms
            .iter()
            .map(|r| (gap(r), r))
            .filter(|(g, _)| *g <= ROOM_REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, r)| r)
    })
}

/// Type d'un désordre dans la langue `lang`.
pub fn kind_label(lang: &str, k: DefectKind) -> String {
    crate::i18n::translate(
        lang,
        &format!("defect-kind-{}", k.as_str()),
        &serde_json::Map::new(),
    )
}

/// `defect.list` : désordres par numéro, avec leurs photos et leur commentaire (ce que
/// l'interface montre au clic d'un repère, REQ-03).
pub struct DefectList;
impl CommandInfo for DefectList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "defect.list";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"defects": []}"#,
    }];
    const SUMMARY_KEY: &'static str = "defect-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for DefectList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let lang = crate::notes::language(p);
        let mut defects: Vec<&Defect> = p
            .defects
            .iter()
            .filter(|d| input.level_id.is_none_or(|l| d.level_id == l))
            .collect();
        defects.sort_by_key(|d| d.number);
        Ok(ListOutput {
            defects: defects
                .into_iter()
                .map(|d| (d, room_of(p, d)))
                .map(|(d, room)| ListedDefect {
                    defect_id: d.id,
                    number: d.number,
                    level_id: d.level_id,
                    position: d.position,
                    room_id: room.map(|r| r.id),
                    room_name: room.map(|r| r.name.clone()),
                    kind: d.kind,
                    kind_label: kind_label(&lang, d.kind),
                    severity: d.severity,
                    comment: d.comment.clone(),
                    photos: d
                        .photos
                        .iter()
                        .map(|id| {
                            let a = p.assets.get(id);
                            ListedPhoto {
                                asset_id: id.clone(),
                                media_type: a.map(|a| a.media_type.clone()).unwrap_or_default(),
                                name: a.and_then(|a| a.name.clone()),
                            }
                        })
                        .collect(),
                    view_dir_deg: d.view_dir_deg,
                })
                .collect(),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(DefectRestore)?;
    reg.register_mutation(DefectAdd)?;
    reg.register_mutation(DefectUpdate)?;
    reg.register_mutation(DefectDelete)?;
    reg.register_query(DefectList)
}
