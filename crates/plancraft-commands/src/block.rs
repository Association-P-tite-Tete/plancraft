//! Bibliothèque de l'utilisateur (S14.5) : blocs réutilisables d'un projet à l'autre.
//!
//! Un bloc est un mini-projet : les objets de bibliothèque, appareils électriques et meubles de
//! cuisine d'une sélection, à leurs positions relatives à un point d'insertion, avec les objets
//! importés (S12.5) et leurs maillages. Il est rangé hors de tout projet, dans le stockage de
//! l'application (`blocks/<block_id>.plancraft-block`), sous la forme d'une archive ZIP qui est
//! aussi le fichier d'export : `block.json` et `assets/<asset_id>`.
//!
//! La pose recrée chaque élément par sa commande (`library.place`, `elec.place`,
//! `kitchen.cabinet.place`) avec de nouveaux identifiants : les éléments posés sont des copies
//! indépendantes, accrochées au mur le plus proche comme une pose à la main.

use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::sync::{Arc, OnceLock};

use plancraft_model::{
    sha256_hex, Asset, Cabinet, ElecDevice, ImportedItem, PlacedObject, ProjectId, Timestamp,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::command::{CommandInfo, Done, Inverse, Mutation, Query, Session};
use crate::file::Warning;
use crate::room::{CommandSequence, SequenceInput};
use crate::{CommandError, Registry, Workspace};

/// Dossier des blocs dans le stockage de l'application.
pub const DIR: &str = "blocks";
/// Extension d'un fichier de bloc.
pub const EXTENSION: &str = "plancraft-block";
/// Marque de format de `block.json`.
pub const FORMAT: &str = "plancraft-block";
/// Version du format de bloc.
pub const VERSION: u32 = 1;
/// Type de média d'un fichier de bloc.
pub const MEDIA_TYPE: &str = "application/vnd.plancraft.block+zip";

/// Contenu d'un bloc (`block.json`). Positions en mm relatives au point d'insertion, dans le
/// repère du niveau d'origine ; les accroches aux murs sont retirées (les murs ne suivent pas).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Block {
    /// Toujours `plancraft-block`.
    pub format: String,
    /// Version du format (1).
    pub version: u32,
    pub block_id: ProjectId,
    #[schemars(length(min = 1))]
    pub name: String,
    pub created_at: Timestamp,
    /// Vignette SVG : vue de dessus des emprises.
    pub thumbnail: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<PlacedObject>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub electrical_devices: Vec<ElecDevice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cabinets: Vec<Cabinet>,
    /// Éléments accrochés à un mur dans le projet d'origine : à la pose, ils s'accrochent au mur
    /// le plus proche, ou sont signalés sans hôte (REQ-05).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosted: Vec<ProjectId>,
    /// Objets importés utilisés par le bloc ; leurs maillages sont dans `assets/` (REQ-06).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imported_items: Vec<ImportedItem>,
}

impl Block {
    fn count(&self) -> usize {
        self.objects.len() + self.electrical_devices.len() + self.cabinets.len()
    }
}

/// Bloc et ressources, tel que lu d'une archive.
struct Stored {
    block: Block,
    assets: BTreeMap<String, Vec<u8>>,
}

fn key(id: ProjectId) -> String {
    format!("{DIR}/{id}.{EXTENSION}")
}

fn not_found(id: ProjectId, at: &str) -> CommandError {
    CommandError::new("block_not_found")
        .param("block_id", id.to_string())
        .at(at.to_owned())
}

fn invalid_block(detail: impl Into<String>, at: &str) -> CommandError {
    CommandError::new("invalid_block")
        .param("detail", detail.into())
        .at(at.to_owned())
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

/// Archive ZIP du bloc : `block.json` puis les ressources.
fn write_archive(s: &Stored) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    z.start_file("block.json", opts).expect("entrée ZIP");
    let json = serde_json::to_vec_pretty(&s.block).expect("bloc sérialisable");
    z.write_all(&json).expect("écriture en mémoire");
    for (id, bytes) in &s.assets {
        z.start_file(format!("assets/{id}"), opts)
            .expect("entrée ZIP");
        z.write_all(bytes).expect("écriture en mémoire");
    }
    z.finish().expect("archive en mémoire").into_inner()
}

/// Lit et contrôle un fichier `.plancraft-block` (point d'entrée du fuzzing, S26.2) ; l'erreur
/// `invalid_block` vise le champ `/path`.
pub fn read_block_file(bytes: &[u8]) -> Result<(), CommandError> {
    read_archive(bytes, "/path").map(|_| ())
}

/// Contrôle un bloc, lu d'une archive ou donné à `block.place` : ce qu'il pose doit tenir dans
/// le format du projet, sinon le projet s'enregistre et ne s'ouvre plus.
fn check_block(block: &Block, at: &str) -> Result<(), CommandError> {
    static SCHEMA: OnceLock<jsonschema::Validator> = OnceLock::new();
    if block.format != FORMAT {
        return Err(invalid_block("format", at));
    }
    if block.version > VERSION {
        return Err(invalid_block("version", at));
    }
    if block.name.trim().is_empty() || block.count() == 0 {
        return Err(invalid_block("empty", at));
    }
    let schema = SCHEMA.get_or_init(|| {
        jsonschema::draft202012::new(&crate::schema::<Block>()).expect("schéma du bloc")
    });
    let value = serde_json::to_value(block).expect("bloc sérialisable");
    let first = schema.iter_errors(&value).next();
    first.map_or(Ok(()), |e| {
        let detail = format!("{} : {e}", e.instance_path().as_str());
        Err(invalid_block(detail, at))
    })
}

/// Lit et contrôle une archive de bloc.
fn read_archive(bytes: &[u8], at: &str) -> Result<Stored, CommandError> {
    let mut z = ZipArchive::new(Cursor::new(bytes)).map_err(|_| invalid_block("not_zip", at))?;
    // Taille décompressée bornée, toutes entrées confondues (S26.2/REQ-05).
    let mut budget = plancraft_model::MAX_DECOMPRESSED;
    let block: Block = {
        let mut f = z
            .by_name("block.json")
            .map_err(|_| invalid_block("block_json_missing", at))?;
        let declared = f.size();
        let s = plancraft_model::read_zip_entry(&mut f, declared, &mut budget)
            .map_err(|_| invalid_block("block_json_unreadable", at))?;
        serde_json::from_slice(&s).map_err(|e| invalid_block(e.to_string(), at))?
    };
    check_block(&block, at)?;
    let mut assets = BTreeMap::new();
    for item in &block.imported_items {
        let mut f = z
            .by_name(&format!("assets/{}", item.asset_id))
            .map_err(|_| invalid_block("asset_missing", at))?;
        let declared = f.size();
        let b = plancraft_model::read_zip_entry(&mut f, declared, &mut budget)
            .map_err(|_| invalid_block("asset_unreadable", at))?;
        // Empreinte différente : le projet qui recevrait cette ressource ne se rouvrirait pas.
        if sha256_hex(&b) != item.asset_id {
            return Err(invalid_block("asset_hash", at));
        }
        assets.insert(item.asset_id.clone(), b);
    }
    Ok(Stored { block, assets })
}

fn load(ws: &Workspace, id: ProjectId, at: &str) -> Result<Stored, CommandError> {
    let bytes = ws.env().data_read(&key(id)).map_err(|e| {
        if e.code == "file_not_found" {
            not_found(id, at)
        } else {
            e.into_command_error()
        }
    })?;
    read_archive(&bytes, at)
}

/// Tous les blocs de la bibliothèque (illisibles ignorés), triés par nom.
fn all(ws: &Workspace) -> Result<Vec<Block>, CommandError> {
    let entries = match ws.env().data_list(DIR) {
        Ok(e) => e,
        // Hôte sans stockage : bibliothèque vide.
        Err(e) if e.code == "unsupported" => return Ok(Vec::new()),
        Err(e) => return Err(e.into_command_error()),
    };
    let mut out: Vec<Block> = entries
        .iter()
        .filter(|(k, _)| k.ends_with(&format!(".{EXTENSION}")))
        .filter_map(|(k, _)| ws.env().data_read(k).ok())
        .filter_map(|b| read_archive(&b, "/").ok())
        .map(|s| s.block)
        .collect();
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.block_id.cmp(&b.block_id))
    });
    Ok(out)
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Bloc du même nom qu'un autre ; `overwrite` le remplace, sinon `block_name_taken` (REQ-09).
fn name_clash(
    ws: &Workspace,
    name: &str,
    except: Option<ProjectId>,
    overwrite: bool,
    at: &str,
) -> Result<Option<ProjectId>, CommandError> {
    let clash = all(ws)?
        .into_iter()
        .find(|b| same_name(&b.name, name) && Some(b.block_id) != except);
    match clash {
        Some(_) if !overwrite => Err(CommandError::new("block_name_taken")
            .param("name", name.trim().to_owned())
            .at(at.to_owned())),
        Some(b) => Ok(Some(b.block_id)),
        None => Ok(None),
    }
}

fn store(ws: &Workspace, s: &Stored) -> Result<(), CommandError> {
    ws.env()
        .data_write(&key(s.block.block_id), &write_archive(s))
        .map_err(|e| e.into_command_error())
}

// --- Vignette --------------------------------------------------------------------------------

fn rotate(p: [f64; 2], deg: f64) -> [f64; 2] {
    let (s, c) = deg.to_radians().sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

fn rect(center: [f64; 2], w: f64, d: f64, deg: f64) -> Vec<[f64; 2]> {
    [[-w, -d], [w, -d], [w, d], [-w, d]]
        .iter()
        .map(|q| {
            let r = rotate([q[0] / 2.0, q[1] / 2.0], deg);
            [center[0] + r[0], center[1] + r[1]]
        })
        .collect()
}

/// Vue de dessus des emprises du bloc, cadrée dans un carré de 96 unités.
pub fn thumbnail(b: &Block) -> String {
    let mut shapes: Vec<Vec<[f64; 2]>> = Vec::new();
    for o in &b.objects {
        shapes.push(rect(o.point, o.size[0], o.size[1], o.rotation_deg));
    }
    for c in &b.cabinets {
        shapes.push(rect(c.point, c.width, c.depth, c.rotation_deg));
    }
    for d in &b.electrical_devices {
        shapes.push(rect(d.point, 120.0, 120.0, 45.0));
    }
    let pts = shapes.iter().flatten();
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in pts {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1.0);
    let k = 84.0 / span;
    let ox = 48.0 - (lo[0] + hi[0]) / 2.0 * k;
    let oy = 48.0 + (lo[1] + hi[1]) / 2.0 * k;
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><rect width="96" height="96" fill="#f6f4ef"/><g fill="#d9d2c3" stroke="#4a4a4a" stroke-width="1">"##,
    );
    for s in &shapes {
        let pts: Vec<String> = s
            .iter()
            .map(|p| format!("{:.1},{:.1}", ox + p[0] * k, oy - p[1] * k))
            .collect();
        svg.push_str(&format!(r#"<polygon points="{}"/>"#, pts.join(" ")));
    }
    svg.push_str("</g></svg>");
    svg
}

// --- block.save ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveInput {
    /// Document d'où viennent les éléments.
    pub doc: String,
    /// Objets de bibliothèque, appareils électriques et meubles de cuisine d'un même niveau.
    #[schemars(length(min = 1))]
    pub object_ids: Vec<ProjectId>,
    /// Nom du bloc, unique dans la bibliothèque (casse ignorée).
    #[schemars(length(min = 1))]
    pub name: String,
    /// Point d'insertion `[x, y]` en mm, dans le repère du niveau : il devient l'origine du bloc.
    pub insertion_point: [f64; 2],
    /// Remplace le bloc qui porte déjà ce nom (il garde son identifiant).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overwrite: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SaveOutput {
    pub block_id: ProjectId,
    /// Éléments enregistrés.
    pub count: u64,
}

/// `block.save` (REQ-01, REQ-02, REQ-06, REQ-09) : enregistre des éléments du projet comme bloc
/// de la bibliothèque de l'utilisateur. Le projet ne change pas.
pub struct BlockSave;
impl CommandInfo for BlockSave {
    type Input = SaveInput;
    type Output = SaveOutput;
    const NAME: &'static str = "block.save";
    const SUMMARY_KEY: &'static str = "block-save-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "object_not_found",
        "block_name_taken",
        "asset_not_found",
        "invalid_input",
        "io_error",
    ];
}

impl Session<Workspace> for BlockSave {
    fn run(&self, input: SaveInput, ws: &mut Workspace) -> Result<SaveOutput, CommandError> {
        let name = input.name.trim().to_owned();
        if name.is_empty() {
            return Err(invalid(Self::NAME, "/name", "empty"));
        }
        let d = ws.doc(&input.doc)?;
        let p = &d.project;
        let origin = input.insertion_point;
        let rel = |q: [f64; 2]| [q[0] - origin[0], q[1] - origin[1]];
        let mut level: Option<ProjectId> = None;
        let mut block = Block {
            format: FORMAT.into(),
            version: VERSION,
            block_id: ProjectId::nil(),
            name: name.clone(),
            created_at: ws.now(),
            thumbnail: String::new(),
            objects: Vec::new(),
            electrical_devices: Vec::new(),
            cabinets: Vec::new(),
            hosted: Vec::new(),
            imported_items: Vec::new(),
        };
        let mut assets = BTreeMap::new();
        for (i, id) in input.object_ids.iter().enumerate() {
            let at = format!("/object_ids/{i}");
            let found = p.levels.iter().find_map(|l| {
                if let Some(o) = l.objects.iter().find(|o| o.id == *id) {
                    return Some((l.id, Some(o), None, None));
                }
                if let Some(e) = l.electrical_devices.iter().find(|e| e.id == *id) {
                    return Some((l.id, None, Some(e), None));
                }
                l.cabinets
                    .iter()
                    .find(|c| c.id == *id)
                    .map(|c| (l.id, None, None, Some(c)))
            });
            let Some((lid, o, e, c)) = found else {
                return Err(CommandError::new("object_not_found")
                    .param("object_id", id.to_string())
                    .at(at));
            };
            if level.is_some_and(|l| l != lid) {
                return Err(invalid(Self::NAME, &at, "several_levels"));
            }
            level = Some(lid);
            if block.hosted.contains(id)
                || block.objects.iter().any(|x| x.id == *id)
                || block.electrical_devices.iter().any(|x| x.id == *id)
                || block.cabinets.iter().any(|x| x.id == *id)
            {
                continue;
            }
            if let Some(o) = o {
                let mut o = o.clone();
                if o.wall.take().is_some() {
                    block.hosted.push(o.id);
                }
                o.point = rel(o.point);
                if let Some(item) = p.imported_items.iter().find(|i| i.id == o.item_id) {
                    if !block.imported_items.iter().any(|i| i.id == item.id) {
                        let bytes = d.assets.get(&item.asset_id).ok_or_else(|| {
                            CommandError::new("asset_not_found")
                                .param("asset_id", item.asset_id.clone())
                                .at(at.clone())
                        })?;
                        assets.insert(item.asset_id.clone(), bytes.as_ref().clone());
                        block.imported_items.push(item.clone());
                    }
                }
                block.objects.push(o);
            } else if let Some(e) = e {
                let mut e = e.clone();
                if e.wall.take().is_some() {
                    block.hosted.push(e.id);
                }
                e.point = rel(e.point);
                block.electrical_devices.push(e);
            } else if let Some(c) = c {
                let mut c = c.clone();
                if c.wall.take().is_some() {
                    block.hosted.push(c.id);
                }
                c.run_id = None;
                c.point = rel(c.point);
                block.cabinets.push(c);
            }
        }
        let replaced = name_clash(ws, &name, None, input.overwrite.unwrap_or(false), "/name")?;
        block.block_id = match replaced {
            Some(id) => id,
            None => ws.new_id(),
        };
        block.thumbnail = thumbnail(&block);
        let count = block.count() as u64;
        let block_id = block.block_id;
        store(ws, &Stored { block, assets })?;
        Ok(SaveOutput { block_id, count })
    }
}

// --- block.list ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Listed {
    pub block_id: ProjectId,
    pub name: String,
    /// Vignette SVG.
    pub thumbnail: String,
    pub created_at: Timestamp,
    /// Nombre d'éléments du bloc.
    pub count: u64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ListOutput {
    pub blocks: Vec<Listed>,
}

/// `block.list` (REQ-03) : blocs de la bibliothèque de l'utilisateur, par nom.
pub struct BlockList;
impl CommandInfo for BlockList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "block.list";
    const SUMMARY_KEY: &'static str = "block-list-summary";
    const ERRORS: &'static [&'static str] = &["io_error"];
}

impl Query<Workspace> for BlockList {
    fn run(&self, _: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        Ok(ListOutput {
            blocks: all(ws)?
                .into_iter()
                .map(|b| Listed {
                    block_id: b.block_id,
                    count: b.count() as u64,
                    name: b.name,
                    thumbnail: b.thumbnail,
                    created_at: b.created_at,
                })
                .collect(),
        })
    }
}

// --- block.place -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    pub doc: String,
    pub block_id: ProjectId,
    /// Niveau qui reçoit les éléments.
    pub level_id: ProjectId,
    /// Point `[x, y]` en mm où va le point d'insertion du bloc.
    pub point: [f64; 2],
    /// Rotation du bloc autour de son point d'insertion, en degrés (sens trigonométrique).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Identifiants imposés des éléments posés, dans l'ordre de la sortie (rejeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_ids: Option<Vec<ProjectId>>,
    /// Identifiants imposés des objets importés ajoutés au projet (rejeu), par identifiant
    /// d'origine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_ids: Option<BTreeMap<String, String>>,
    /// Bloc tel qu'il était à la pose (rejeu), au format de `block.json` : la bibliothèque n'est
    /// pas relue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub block: Option<Box<Block>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlaceOutput {
    /// Éléments posés : objets, puis appareils électriques, puis meubles.
    pub object_ids: Vec<ProjectId>,
    /// Objets importés ajoutés à la bibliothèque du projet : identifiant d'origine → identifiant
    /// dans le projet.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub item_ids: BTreeMap<String, String>,
    /// `block_no_host` (élément mural sans mur proche), et les avertissements des poses
    /// (`elec_outside_room`, `cabinet_conflict`).
    pub warnings: Vec<Value>,
    /// Bloc posé, sans sa vignette, gardé pour le rejeu.
    #[serde(skip)]
    #[schemars(skip)]
    placed: Option<Box<Block>>,
}

/// `block.place` (REQ-04, REQ-05, REQ-06) : pose une copie indépendante du bloc.
pub struct BlockPlace;
impl CommandInfo for BlockPlace {
    type Input = PlaceInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "block.place";
    const SUMMARY_KEY: &'static str = "block-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "block_not_found",
        "invalid_block",
        "item_not_found",
        "invalid_input",
    ];
}

fn no_host(id: ProjectId, kind: &str) -> Value {
    let mut params = serde_json::Map::new();
    params.insert("object_id".into(), Value::String(id.to_string()));
    params.insert("kind".into(), Value::String(kind.into()));
    serde_json::to_value(Warning {
        code: "block_no_host".into(),
        message_key: "warning-block-no-host".into(),
        params,
    })
    .expect("avertissement sérialisable")
}

impl Mutation<Workspace> for BlockPlace {
    fn run(
        &self,
        input: PlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        let doc = input.doc.clone();
        // Rejeu : les maillages viennent des ressources gardées avec le projet.
        let Stored { mut block, assets } = match input.block.clone() {
            None => load(ws, input.block_id, "/block_id")?,
            Some(block) => {
                check_block(&block, "/block")?;
                let kept = &ws.doc(&doc)?.assets;
                let mut assets = BTreeMap::new();
                for item in &block.imported_items {
                    let bytes = kept
                        .get(&item.asset_id)
                        .ok_or_else(|| invalid_block("asset_missing", "/block"))?;
                    assets.insert(item.asset_id.clone(), bytes.to_vec());
                }
                let block = *block;
                Stored { block, assets }
            }
        };
        {
            let p = &ws.doc(&doc)?.project;
            if !p.levels.iter().any(|l| l.id == input.level_id) {
                return Err(crate::wall::level_not_found(input.level_id));
            }
        }
        if input
            .object_ids
            .as_ref()
            .is_some_and(|ids| ids.len() != block.count())
        {
            return Err(invalid(Self::NAME, "/object_ids", "count"));
        }
        let r = input.rotation_deg.unwrap_or(0.0);
        let at = |q: [f64; 2]| {
            let v = rotate(q, r);
            [input.point[0] + v[0], input.point[1] + v[1]]
        };
        let mut imposed = input.object_ids.clone().unwrap_or_default().into_iter();
        let mut steps: Vec<Inverse> = Vec::new();
        let mut warnings = Vec::new();
        let mut object_ids = Vec::new();

        // Objets importés (REQ-06) : le même maillage déjà dans le projet est repris, sinon
        // l'objet entre dans la bibliothèque du projet avec sa ressource.
        let mut item_ids = BTreeMap::new();
        let mut added = Vec::new();
        let mut added_assets = Vec::new();
        for item in &block.imported_items {
            let fresh = format!("{}{}", crate::imported::PREFIX, ws.new_id());
            let d = ws.doc_mut(&doc)?;
            let p = &mut d.project;
            if let Some(same) = p
                .imported_items
                .iter()
                .find(|i| i.asset_id == item.asset_id && i.size == item.size)
            {
                item_ids.insert(item.id.clone(), same.id.clone());
                continue;
            }
            let id = match input.item_ids.as_ref().and_then(|m| m.get(&item.id)) {
                Some(id) => id.clone(),
                None if !p.imported_items.iter().any(|i| i.id == item.id) => item.id.clone(),
                None => fresh,
            };
            if p.imported_items.iter().any(|i| i.id == id) {
                return Err(invalid(Self::NAME, "/item_ids", "already_used"));
            }
            let bytes = assets.get(&item.asset_id).cloned().unwrap_or_default();
            if !p.assets.contains_key(&item.asset_id) {
                added_assets.push(item.asset_id.clone());
            }
            p.assets
                .entry(item.asset_id.clone())
                .or_insert_with(|| Asset {
                    media_type: crate::imported::GLB_MEDIA_TYPE.into(),
                    size: bytes.len() as u64,
                    name: Some(format!("{}.glb", item.name)),
                });
            d.assets
                .entry(item.asset_id.clone())
                .or_insert_with(|| Arc::new(bytes));
            let mut copy = item.clone();
            copy.id = id.clone();
            d.project.imported_items.push(copy);
            crate::imported::cache(d);
            item_ids.insert(item.id.clone(), id.clone());
            added.push(id);
        }

        for o in &block.objects {
            let item_id = item_ids
                .get(&o.item_id)
                .cloned()
                .unwrap_or_else(|| o.item_id.clone());
            let item = crate::library::item(&item_id)
                .ok_or_else(|| crate::library::item_not_found(&item_id, "/block_id"))?;
            let scale = (item.resizable && item.size != o.size).then(|| {
                crate::object::Scale::Axes([
                    o.size[0] / item.size[0],
                    o.size[1] / item.size[1],
                    o.size[2] / item.size[2],
                ])
            });
            let done = crate::object::LibraryPlace.run(
                crate::object::PlaceInput {
                    doc: doc.clone(),
                    item_id,
                    level_id: input.level_id,
                    point: at(o.point),
                    rotation_deg: Some(o.rotation_deg + r),
                    scale,
                    elevation: Some(o.elevation),
                    wall_id: None,
                    object_id: imposed.next(),
                },
                ws,
            )?;
            if block.hosted.contains(&o.id) && done.output.wall_id.is_none() {
                warnings.push(no_host(done.output.object_id, "object"));
            }
            object_ids.push(done.output.object_id);
            steps.push(done.inverse);
        }
        for e in &block.electrical_devices {
            let ceiling = crate::elec::entry(e.kind).mounting == crate::elec::Mounting::Ceiling;
            let done = crate::elec::ElecPlace.run(
                crate::elec::PlaceInput {
                    doc: doc.clone(),
                    level_id: input.level_id,
                    kind: e.kind,
                    point: at(e.point),
                    height: (!ceiling).then_some(e.height),
                    suspension: ceiling.then_some(e.suspension),
                    quantity: Some(e.quantity),
                    wall_id: None,
                    rotation_deg: Some(e.rotation_deg + r),
                    device_id: imposed.next(),
                },
                ws,
            )?;
            if block.hosted.contains(&e.id) && done.output.snap != crate::elec::SnapState::Attached
            {
                warnings.push(no_host(done.output.device_id, "elec"));
            }
            for w in &done.output.warnings {
                warnings.push(serde_json::to_value(w).expect("avertissement"));
            }
            object_ids.push(done.output.device_id);
            steps.push(done.inverse);
        }
        for c in &block.cabinets {
            let done = crate::kitchen::KitchenCabinetPlace.run(
                crate::kitchen::PlaceInput {
                    doc: doc.clone(),
                    level_id: input.level_id,
                    kind: c.kind,
                    width_mm: c.width,
                    wall_id: None,
                    side: None,
                    offset: None,
                    point: Some(at(c.point)),
                    rotation_deg: Some(c.rotation_deg + r),
                    fronts: Some(c.fronts.clone()),
                    height: Some(c.height),
                    depth: Some(c.depth),
                    elevation: Some(c.elevation),
                    row: None,
                    style: c.style.clone(),
                    cabinet_id: imposed.next(),
                },
                ws,
            )?;
            if block.hosted.contains(&c.id) && done.output.wall_id.is_none() {
                warnings.push(no_host(done.output.cabinet_id, "cabinet"));
            }
            for w in &done.output.warnings {
                warnings.push(serde_json::to_value(w).expect("conflit"));
            }
            object_ids.push(done.output.cabinet_id);
            steps.push(done.inverse);
        }
        // Annulation : poses défaites dans l'ordre inverse, puis objets importés retirés
        // avec la ressource que la pose a ajoutée.
        steps.reverse();
        for id in added.into_iter().rev() {
            steps.push(Inverse::new(
                crate::imported::LibraryImportedDelete::NAME,
                crate::imported::DeleteInput {
                    doc: doc.clone(),
                    library_item_id: id,
                },
            ));
        }
        steps.extend(added_assets.into_iter().map(|asset_id| {
            let doc = doc.clone();
            let remove = crate::file::RemoveInput { doc, asset_id };
            Inverse::new(crate::file::AssetRemove::NAME, remove)
        }));
        block.thumbnail.clear();
        Ok(Done {
            output: PlaceOutput {
                object_ids,
                item_ids,
                warnings,
                placed: Some(Box::new(block)),
            },
            inverse: Inverse::new(CommandSequence::NAME, SequenceInput { doc, steps }),
        })
    }

    /// Rejeu : bloc posé et identifiants attribués imposés.
    fn recorded_input(&self, input: &Value, output: &PlaceOutput) -> Value {
        let mut v = input.clone();
        v["block"] = json!(output.placed);
        v["object_ids"] = json!(output.object_ids);
        if !output.item_ids.is_empty() {
            v["item_ids"] = json!(output.item_ids);
        }
        v
    }
}

// --- block.delete ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    pub block_id: ProjectId,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DeleteOutput {}

/// `block.delete` (REQ-08) : retire un bloc de la bibliothèque ; les projets où il est posé ne
/// changent pas (les éléments posés sont des copies).
pub struct BlockDelete;
impl CommandInfo for BlockDelete {
    type Input = DeleteInput;
    type Output = DeleteOutput;
    const NAME: &'static str = "block.delete";
    const SUMMARY_KEY: &'static str = "block-delete-summary";
    const ERRORS: &'static [&'static str] = &["block_not_found", "io_error"];
}

impl Session<Workspace> for BlockDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<DeleteOutput, CommandError> {
        load(ws, input.block_id, "/block_id")?;
        ws.env()
            .data_delete(&key(input.block_id))
            .map_err(|e| e.into_command_error())?;
        Ok(DeleteOutput {})
    }
}

// --- block.export / block.import -------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportInput {
    pub block_id: ProjectId,
    /// Fichier écrit (`.plancraft-block`).
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExportOutput {
    pub path: String,
    /// Taille du fichier, en octets.
    pub bytes: u64,
}

/// `block.export` (REQ-07) : écrit le bloc dans un fichier `.plancraft-block`.
pub struct BlockExport;
impl CommandInfo for BlockExport {
    type Input = ExportInput;
    type Output = ExportOutput;
    const NAME: &'static str = "block.export";
    const SUMMARY_KEY: &'static str = "block-export-summary";
    const ERRORS: &'static [&'static str] = &["block_not_found", "invalid_block", "io_error"];
}

impl Query<Workspace> for BlockExport {
    fn run(&self, input: ExportInput, ws: &Workspace) -> Result<ExportOutput, CommandError> {
        let s = load(ws, input.block_id, "/block_id")?;
        let bytes = write_archive(&s);
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| e.into_command_error())?;
        Ok(ExportOutput {
            path: input.path,
            bytes: bytes.len() as u64,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportInput {
    /// Fichier `.plancraft-block` lu.
    pub path: String,
    /// Remplace le bloc de la bibliothèque qui porte déjà ce nom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overwrite: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ImportOutput {
    pub block_id: ProjectId,
    pub name: String,
    pub count: u64,
}

/// `block.import` (REQ-07) : ajoute à la bibliothèque le bloc d'un fichier `.plancraft-block`.
/// Le bloc garde son identifiant : réimporter le même fichier le remplace.
pub struct BlockImport;
impl CommandInfo for BlockImport {
    type Input = ImportInput;
    type Output = ImportOutput;
    const NAME: &'static str = "block.import";
    const SUMMARY_KEY: &'static str = "block-import-summary";
    const ERRORS: &'static [&'static str] = &[
        "file_not_found",
        "invalid_block",
        "block_name_taken",
        "io_error",
    ];
}

impl Session<Workspace> for BlockImport {
    fn run(&self, input: ImportInput, ws: &mut Workspace) -> Result<ImportOutput, CommandError> {
        let bytes = ws
            .env()
            .read_file(&input.path)
            .map_err(|e| e.into_command_error())?;
        let s = read_archive(&bytes, "/path")?;
        let id = s.block.block_id;
        if let Some(other) = name_clash(
            ws,
            &s.block.name,
            Some(id),
            input.overwrite.unwrap_or(false),
            "/path",
        )? {
            ws.env()
                .data_delete(&key(other))
                .map_err(|e| e.into_command_error())?;
        }
        store(ws, &s)?;
        Ok(ImportOutput {
            block_id: id,
            count: s.block.count() as u64,
            name: s.block.name,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(BlockSave)?;
    reg.register_query(BlockList)?;
    reg.register_mutation(BlockPlace)?;
    reg.register_session(BlockDelete)?;
    reg.register_query(BlockExport)?;
    reg.register_session(BlockImport)
}
