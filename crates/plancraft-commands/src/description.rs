//! Descriptif des travaux (S11.5) : texte par niveau et par pièce, composé depuis le modèle avec
//! des gabarits de phrases traduisibles (`phrase-*`), sans modèle génératif (REQ-03).
//!
//! Chaque pièce reçoit un paragraphe par rubrique renseignée : sol, murs, plafond (finitions,
//! S06.7), équipements (objets posés dans la pièce) et travaux (murs et baies démolis ou neufs
//! qui la bordent, S16.2) ; une pièce sans rien reçoit une phrase neutre (REQ-07). Un paragraphe
//! porte l'empreinte des faits qui l'ont produit : à la régénération, un paragraphe corrigé est
//! gardé, et signalé si cette empreinte a changé (REQ-05).

use std::collections::BTreeMap;

use plancraft_model::{
    Description, DescriptionParagraph, DescriptionPhase, DescriptionRubric, Level, Project,
    ProjectId, ViewPhase, WallCategory, WallSide,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::command::Inverse;
use crate::material::{finish, room_facing, Holder};
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Mutation, Query, Registry};

/// Catégories d'objets décrites comme équipements, dans l'ordre du texte.
const EQUIPMENT: [&str; 7] = [
    "plumbing",
    "furniture",
    "cabinet",
    "worktop",
    "appliance",
    "electrical",
    "hvac",
];

fn tr(lang: &str, key: &str, args: Value) -> String {
    let map = match args {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    crate::i18n::translate(lang, key, &map)
}

/// Empreinte FNV-1a 64 bits d'une source, en hexadécimal.
fn fingerprint(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Nom affiché du matériau `id`, sinon l'identifiant.
pub fn material_name(p: &Project, id: &str) -> String {
    crate::material::all(p)
        .into_iter()
        .find(|m| m.material_id == id)
        .map_or_else(|| id.to_owned(), |m| m.name)
}

fn list(lang: &str, items: &[String]) -> String {
    let sep = tr(lang, "phrase-list-separator", json!({}));
    items.join(&sep)
}

/// Paragraphe produit par le modèle : rubrique, texte, source.
struct Fresh {
    rubric: DescriptionRubric,
    text: String,
    source: String,
}

/// Faits et phrases d'une pièce, dans l'ordre des rubriques.
fn room_paragraphs(
    p: &Project,
    level: &Level,
    room: &plancraft_model::Room,
    lang: &str,
    phase: DescriptionPhase,
) -> Vec<Fresh> {
    let mut out = Vec::new();
    let mut push = |rubric, text: String, source: String| {
        out.push(Fresh {
            rubric,
            text,
            source,
        });
    };
    let face_paragraph = |face: &str, key: &str| {
        finish(p, Holder::Room(level, room.id), face).map(|m| {
            (
                tr(lang, key, json!({"material": material_name(p, &m)})),
                format!("{face}:{m}"),
            )
        })
    };
    if let Some((text, source)) = face_paragraph("floor", "phrase-floor") {
        push(DescriptionRubric::Floor, text, source);
    }
    // Murs : faces tournées vers la pièce, murs démolis exclus.
    let mut walls: Vec<String> = Vec::new();
    let mut works: BTreeMap<&'static str, usize> = BTreeMap::new();
    for w in &level.walls {
        let sides: Vec<WallSide> = [WallSide::Left, WallSide::Right]
            .into_iter()
            .filter(|s| room_facing(p, level, w, *s) == Some(room.id))
            .collect();
        if sides.is_empty() {
            continue;
        }
        let ph = p.phase_of(w.id);
        let partition = w.category == WallCategory::Partition;
        if ph.demolished {
            *works
                .entry(if partition {
                    "partition-demolished"
                } else {
                    "wall-demolished"
                })
                .or_default() += 1;
        } else {
            for s in &sides {
                let face = match s {
                    WallSide::Left => "left",
                    WallSide::Right => "right",
                };
                if let Some(m) = finish(p, Holder::Wall(level, w), face) {
                    if !walls.contains(&m) {
                        walls.push(m);
                    }
                }
            }
            if ph.created == plancraft_model::CreatedPhase::New {
                *works
                    .entry(if partition {
                        "partition-new"
                    } else {
                        "wall-new"
                    })
                    .or_default() += 1;
            }
        }
        for o in &w.openings {
            let op = p.phase_of(o.id);
            let window = o.kind.is_window();
            let key = match (op.created, op.demolished || ph.demolished, window) {
                (_, true, false) if !ph.demolished => "door-demolished",
                (_, true, true) if !ph.demolished => "window-demolished",
                (plancraft_model::CreatedPhase::New, false, false) => "door-new",
                (plancraft_model::CreatedPhase::New, false, true) => "window-new",
                _ => continue,
            };
            *works.entry(key).or_default() += 1;
        }
    }
    walls.sort();
    if !walls.is_empty() {
        let names: Vec<String> = walls.iter().map(|m| material_name(p, m)).collect();
        let text = tr(
            lang,
            "phrase-walls",
            json!({"materials": list(lang, &names)}),
        );
        push(
            DescriptionRubric::Walls,
            text,
            format!("walls:{}", walls.join(",")),
        );
    }
    if let Some((text, source)) = face_paragraph("ceiling", "phrase-ceiling") {
        push(DescriptionRubric::Ceiling, text, source);
    }
    // Équipements : objets dont le centre est dans la pièce.
    let mut named: BTreeMap<String, usize> = BTreeMap::new();
    let mut counted: BTreeMap<&'static str, usize> = BTreeMap::new();
    for o in crate::describe::level_objects(p, level) {
        if !EQUIPMENT.contains(&o.category) {
            continue;
        }
        let b = o.bbox;
        if !plancraft_geom::ceiling::contains(
            &room.polygon,
            [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0],
        ) {
            continue;
        }
        match o.summary.get("name").and_then(Value::as_str) {
            Some(n) => *named.entry(n.to_owned()).or_default() += 1,
            None => *counted.entry(o.category).or_default() += 1,
        }
    }
    if !named.is_empty() || !counted.is_empty() {
        let mut items: Vec<String> = named
            .iter()
            .map(|(n, c)| {
                if *c > 1 {
                    tr(lang, "phrase-item-times", json!({"name": n, "count": c}))
                } else {
                    n.clone()
                }
            })
            .collect();
        for cat in EQUIPMENT {
            if let Some(c) = counted.get(cat) {
                items.push(tr(
                    lang,
                    &format!("phrase-equipment-{cat}"),
                    json!({"count": c}),
                ));
            }
        }
        let source = format!(
            "equipment:{}|{}",
            named
                .iter()
                .map(|(n, c)| format!("{n}*{c}"))
                .collect::<Vec<_>>()
                .join(","),
            counted
                .iter()
                .map(|(n, c)| format!("{n}*{c}"))
                .collect::<Vec<_>>()
                .join(",")
        );
        push(
            DescriptionRubric::Equipment,
            tr(
                lang,
                "phrase-equipment",
                json!({"items": list(lang, &items)}),
            ),
            source,
        );
    }
    // Travaux.
    if phase == DescriptionPhase::Projected && !works.is_empty() {
        const ORDER: [&str; 8] = [
            "wall-demolished",
            "partition-demolished",
            "door-demolished",
            "window-demolished",
            "wall-new",
            "partition-new",
            "door-new",
            "window-new",
        ];
        let items: Vec<String> = ORDER
            .iter()
            .filter_map(|k| {
                works
                    .get(k)
                    .map(|c| tr(lang, &format!("phrase-works-{k}"), json!({"count": c})))
            })
            .collect();
        let source = format!(
            "works:{}",
            works
                .iter()
                .map(|(k, c)| format!("{k}*{c}"))
                .collect::<Vec<_>>()
                .join(",")
        );
        push(
            DescriptionRubric::Works,
            tr(lang, "phrase-works", json!({"items": list(lang, &items)})),
            source,
        );
    }
    if out.is_empty() {
        out.push(Fresh {
            rubric: DescriptionRubric::Empty,
            text: tr(lang, "phrase-empty", json!({})),
            source: "empty".into(),
        });
    }
    out
}

fn paragraph_id(room: ProjectId, rubric: DescriptionRubric) -> String {
    format!("{room}/{}", rubric.as_str())
}

/// Langue des phrases : demandée, sinon celle du descriptif, sinon celle du projet.
fn language(p: &Project, wanted: Option<&str>) -> String {
    let l = wanted
        .map(str::to_owned)
        .or_else(|| p.description.as_ref().map(|d| d.language.clone()))
        .unwrap_or_else(|| crate::notes::language(p));
    l.split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Descriptif généré depuis le modèle, fusionné avec les corrections du descriptif `previous`
/// (REQ-05).
pub fn generate(
    p: &Project,
    previous: Option<&Description>,
    lang: &str,
    phase: DescriptionPhase,
) -> Description {
    let mut named = p.clone();
    named.language = lang.to_owned();
    let model = match phase {
        DescriptionPhase::Existing => {
            crate::phase::visible_project(&named, Some(ViewPhase::Existing)).into_owned()
        }
        DescriptionPhase::Projected => named,
    };
    let old: BTreeMap<&str, &DescriptionParagraph> = previous
        .map(|d| {
            d.paragraphs
                .iter()
                .map(|x| (x.paragraph_id.as_str(), x))
                .collect()
        })
        .unwrap_or_default();
    let mut paragraphs = Vec::new();
    let mut seen = Vec::new();
    for level in &model.levels {
        for room in &level.rooms {
            for f in room_paragraphs(&model, level, room, lang, phase) {
                let id = paragraph_id(room.id, f.rubric);
                let source = fingerprint(&f.source);
                let mut x = DescriptionParagraph {
                    paragraph_id: id.clone(),
                    level_id: level.id,
                    room_id: room.id,
                    rubric: f.rubric,
                    text: f.text.clone(),
                    generated: f.text,
                    source: source.clone(),
                    edited: false,
                    stale: false,
                };
                if let Some(o) = old.get(id.as_str()).filter(|o| o.edited) {
                    x.text = o.text.clone();
                    x.edited = true;
                    x.stale = o.stale || o.source != source;
                }
                seen.push(id);
                paragraphs.push(x);
            }
        }
    }
    // Paragraphes corrigés dont la pièce ou la rubrique a disparu : gardés et à relire.
    for o in previous
        .map(|d| d.paragraphs.as_slice())
        .unwrap_or_default()
    {
        if o.edited && !seen.contains(&o.paragraph_id) {
            let mut x = o.clone();
            x.stale = true;
            let at = paragraphs
                .iter()
                .rposition(|y| y.room_id == x.room_id || y.level_id == x.level_id)
                .map_or(paragraphs.len(), |i| i + 1);
            paragraphs.insert(at, x);
        }
    }
    Description {
        language: lang.to_owned(),
        phase,
        paragraphs,
    }
}

// --- Sections ---------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ListedParagraph {
    pub paragraph_id: String,
    pub rubric: DescriptionRubric,
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub edited: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct RoomSection {
    pub room_id: ProjectId,
    /// Nom de la pièce ; pièce disparue : libellé neutre.
    pub name: String,
    pub paragraphs: Vec<ListedParagraph>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct LevelSection {
    pub level_id: ProjectId,
    pub name: String,
    pub rooms: Vec<RoomSection>,
}

/// Paragraphes rangés par niveau et par pièce (REQ-01).
pub fn sections(p: &Project, d: &Description) -> Vec<LevelSection> {
    let mut out: Vec<LevelSection> = Vec::new();
    for x in &d.paragraphs {
        if out.last().is_none_or(|l| l.level_id != x.level_id) {
            let name = p.levels.iter().find(|l| l.id == x.level_id).map_or_else(
                || tr(&d.language, "description-level-removed", json!({})),
                |l| l.name.clone(),
            );
            out.push(LevelSection {
                level_id: x.level_id,
                name,
                rooms: Vec::new(),
            });
        }
        let level = out.last_mut().expect("niveau posé");
        if level.rooms.last().is_none_or(|r| r.room_id != x.room_id) {
            let name = p
                .levels
                .iter()
                .flat_map(|l| &l.rooms)
                .find(|r| r.id == x.room_id)
                .map_or_else(
                    || tr(&d.language, "description-room-removed", json!({})),
                    |r| r.name.clone(),
                );
            level.rooms.push(RoomSection {
                room_id: x.room_id,
                name,
                paragraphs: Vec::new(),
            });
        }
        level
            .rooms
            .last_mut()
            .expect("pièce posée")
            .paragraphs
            .push(ListedParagraph {
                paragraph_id: x.paragraph_id.clone(),
                rubric: x.rubric,
                text: x.text.clone(),
                edited: x.edited,
                stale: x.stale,
            });
    }
    out
}

fn restore(ws: &Workspace, doc: &str) -> Result<Inverse, CommandError> {
    Ok(Inverse::new(
        DescriptionRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            description: ws.doc(doc)?.project.description.clone(),
        },
    ))
}

// --- description.restore -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Descriptif à remettre ; absent : aucun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Description>,
}

/// `description.restore` : remet le descriptif (annulation de `description.generate` et
/// `description.edit`).
pub struct DescriptionRestore;
impl CommandInfo for DescriptionRestore {
    type Input = RestoreInput;
    type Output = crate::file::Nothing;
    const NAME: &'static str = "description.restore";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{}"#,
    }];
    const SUMMARY_KEY: &'static str = "description-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for DescriptionRestore {
    fn run(
        &self,
        input: RestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<crate::file::Nothing>, CommandError> {
        let inverse = restore(ws, &input.doc)?;
        ws.doc_mut(&input.doc)?.project.description = input.description;
        Ok(Done {
            output: crate::file::Nothing {},
            inverse,
        })
    }
}

// --- description.generate ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GenerateInput {
    /// Document visé.
    pub doc: String,
    /// Langue des phrases (`fr`, `en`) ; par défaut celle du descriptif, sinon du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// `projected` (par défaut, avec les travaux) ou `existing` (état avant travaux).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<DescriptionPhase>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct GenerateOutput {
    /// Paragraphes par niveau et par pièce.
    pub sections: Vec<LevelSection>,
    /// Paragraphes corrigés dont la source a changé : à relire (REQ-05).
    pub stale: Vec<String>,
}

/// `description.generate` : compose (ou recompose) le descriptif depuis le modèle, en gardant
/// les paragraphes corrigés (REQ-01, REQ-05).
pub struct DescriptionGenerate;
impl CommandInfo for DescriptionGenerate {
    type Input = GenerateInput;
    type Output = GenerateOutput;
    const NAME: &'static str = "description.generate";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"sections": [], "stale": []}"#,
    }];
    const SUMMARY_KEY: &'static str = "description-generate-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
}
impl Mutation<Workspace> for DescriptionGenerate {
    fn run(
        &self,
        input: GenerateInput,
        ws: &mut Workspace,
    ) -> Result<Done<GenerateOutput>, CommandError> {
        let inverse = restore(ws, &input.doc)?;
        let p = &ws.doc(&input.doc)?.project;
        let lang = language(p, input.language.as_deref());
        if !crate::i18n::has_key(&lang, "phrase-empty") {
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("reason", "language_unavailable")
                .at("/language"));
        }
        let phase = input
            .phase
            .or_else(|| p.description.as_ref().map(|d| d.phase))
            .unwrap_or_default();
        let d = generate(p, p.description.as_ref(), &lang, phase);
        let output = GenerateOutput {
            sections: sections(p, &d),
            stale: d
                .paragraphs
                .iter()
                .filter(|x| x.stale)
                .map(|x| x.paragraph_id.clone())
                .collect(),
        };
        ws.doc_mut(&input.doc)?.project.description = Some(d);
        Ok(Done { output, inverse })
    }
}

// --- description.edit --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditInput {
    /// Document visé.
    pub doc: String,
    /// Paragraphe corrigé (`description.generate`).
    pub paragraph_id: String,
    /// Nouveau texte.
    pub text: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct EditOutput {
    pub paragraph_id: String,
}

/// `description.edit` : corrige un paragraphe ; il est marqué corrigé et n'est plus à relire
/// (REQ-04).
pub struct DescriptionEdit;
impl CommandInfo for DescriptionEdit {
    type Input = EditInput;
    type Output = EditOutput;
    const NAME: &'static str = "description.edit";
    const SUMMARY_KEY: &'static str = "description-edit-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "paragraph_not_found"];
}
impl Mutation<Workspace> for DescriptionEdit {
    fn run(&self, input: EditInput, ws: &mut Workspace) -> Result<Done<EditOutput>, CommandError> {
        let inverse = restore(ws, &input.doc)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let x = p
            .description
            .as_mut()
            .and_then(|d| {
                d.paragraphs
                    .iter_mut()
                    .find(|x| x.paragraph_id == input.paragraph_id)
            })
            .ok_or_else(|| {
                CommandError::new("paragraph_not_found")
                    .param("paragraph_id", input.paragraph_id.clone())
                    .at("/paragraph_id")
            })?;
        x.text = input.text.trim().to_owned();
        x.edited = true;
        x.stale = false;
        Ok(Done {
            output: EditOutput {
                paragraph_id: input.paragraph_id,
            },
            inverse,
        })
    }
}

// --- description.export ------------------------------------------------------------------------

/// Format d'export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Docx,
    Odt,
    Md,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportInput {
    /// Document visé.
    pub doc: String,
    /// Fichier écrit.
    pub path: String,
    /// `docx`, `odt` ou `md`.
    pub format: ExportFormat,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExportOutput {
    pub path: String,
    pub bytes: u64,
}

/// Document à écrire : titre, puis niveaux (titre 1), pièces (titre 2) et paragraphes.
pub struct Outline {
    pub title: String,
    /// Langue du texte (`fr`, `en`).
    pub language: String,
    pub levels: Vec<LevelSection>,
}

/// Plan du descriptif enregistré, ou d'un descriptif généré à la volée s'il n'y en a pas.
pub fn outline(p: &Project) -> Outline {
    let d = p.description.clone().unwrap_or_else(|| {
        let lang = language(p, None);
        generate(p, None, &lang, DescriptionPhase::Projected)
    });
    Outline {
        title: tr(
            &d.language,
            "description-document-title",
            json!({"project": p.name}),
        ),
        language: d.language.clone(),
        levels: sections(p, &d),
    }
}

/// `description.export` : écrit le descriptif en DOCX, ODT ou Markdown (REQ-06).
pub struct DescriptionExport;
impl CommandInfo for DescriptionExport {
    type Input = ExportInput;
    type Output = ExportOutput;
    const NAME: &'static str = "description.export";
    const SUMMARY_KEY: &'static str = "description-export-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "write_failed"];
}
impl Query<Workspace> for DescriptionExport {
    fn run(&self, input: ExportInput, ws: &Workspace) -> Result<ExportOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let o = outline(p);
        let bytes = match input.format {
            ExportFormat::Md => crate::text_document::markdown(&o),
            ExportFormat::Docx => crate::text_document::docx(&o),
            ExportFormat::Odt => crate::text_document::odt(&o),
        };
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| {
                CommandError::new("write_failed")
                    .param("path", input.path.clone())
                    .param("detail", e.detail)
                    .at("/path")
            })?;
        Ok(ExportOutput {
            path: input.path,
            bytes: bytes.len() as u64,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(DescriptionRestore)?;
    reg.register_mutation(DescriptionGenerate)?;
    reg.register_mutation(DescriptionEdit)?;
    reg.register_query(DescriptionExport)
}
