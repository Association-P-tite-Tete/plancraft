//! Désordres constatés en visite (S21.3) : `defect.add`, `defect.update`, `defect.delete`,
//! `defect.list`, `defect.restore`.
//!
//! Un désordre est un repère numéroté posé sur le plan d'un niveau, avec type, gravité,
//! commentaire, photos et direction de prise de vue. Une photo jointe perd ce que l'appareil y a
//! noté et prend un nom neutre avant d'entrer dans le paquet du projet : un projet transmis ne dit
//! pas où elle a été prise. `keep_gps` garde sa position, que le rapport de visite
//! (`visit.report`) n'écrit que sur demande.

use std::collections::BTreeMap;
use std::sync::Arc;

use base64::Engine as _;
use plancraft_geom::wall_edit::{round, round_point};
use plancraft_geom::WallFrame;
use plancraft_model::{
    sha256_hex, Asset, Defect, DefectKind, ElecAnchor, Level, Project, ProjectId, WallSide,
    WallType,
};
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

/// Noms de fichier connus des photos `ids`, par ressource.
pub(crate) fn photo_names(
    ws: &Workspace,
    doc: &str,
    ids: &[String],
) -> Result<BTreeMap<String, String>, CommandError> {
    let assets = &ws.doc(doc)?.project.assets;
    let name = |id: &String| Some((id.clone(), assets.get(id)?.name.clone()?));
    Ok(ids.iter().filter_map(name).collect())
}

/// Type de média d'une photo à joindre, nommée `label` dans l'erreur.
pub(crate) fn photo_type(
    bytes: &[u8],
    max: u64,
    label: &str,
) -> Result<&'static str, CommandError> {
    let unsupported = || CommandError::new("unsupported_image").param("path", label.to_owned());
    let kind = plancraft_io::underlay::sniff(bytes).ok_or_else(unsupported)?;
    if kind == plancraft_io::underlay::Kind::Pdf {
        return Err(unsupported());
    }
    if bytes.len() as u64 > max {
        return Err(CommandError::new("asset_too_large")
            .param("size", bytes.len() as u64)
            .param("max", max));
    }
    // Décodée en entier : une image illisible manquerait au rapport de visite sans un mot.
    if plancraft_io::underlay::decode_image(bytes).is_err() {
        return Err(unsupported());
    }
    Ok(kind.media_type())
}

/// Photo contrôlée puis débarrassée de ce que l'appareil y a noté (position, date, modèle), nommée
/// `label` dans l'erreur : octets et type de média. `keep_gps` y remet la seule position.
pub(crate) fn clean_photo(
    bytes: &[u8],
    max: u64,
    label: &str,
    keep_gps: bool,
) -> Result<(Vec<u8>, &'static str), CommandError> {
    // Trop lourde ou illisible : refusée avant d'être décodée pour rien.
    let clean = match bytes.len() as u64 <= max {
        true => plancraft_io::underlay::clean_photo(bytes),
        false => None,
    };
    let Some(mut clean) = clean else {
        photo_type(bytes, max, label)?;
        return Err(CommandError::new("unsupported_image").param("path", label.to_owned()));
    };
    if let Some((lat, lon)) = plancraft_io::photo::gps(bytes).filter(|_| keep_gps) {
        // Seul un JPEG a une position lue ; sa copie nettoyée en est un aussi.
        clean.splice(2..2, plancraft_io::photo::exif_gps_segment(lat, lon));
    }
    let media_type = photo_type(&clean, max, label)?;
    Ok((clean, media_type))
}

/// Nom de fichier neutre d'une photo : celui de l'appareil ou du dossier dit parfois l'adresse ou
/// le client.
pub(crate) fn photo_file(name: &str, media_type: &str) -> String {
    let extension = media_type
        .trim_start_matches("image/")
        .replace("jpeg", "jpg");
    format!("{name}.{extension}")
}

/// Photo lue et nettoyée : octets, type de média et nom.
pub(crate) type NewPhoto = (Vec<u8>, &'static str, String);

/// Photos à joindre à un désordre.
struct NewPhotos<'a> {
    /// Fichiers de l'hôte, et le champ d'entrée qui les donne.
    paths: (&'a [String], &'a str),
    /// Contenus donnés en base64, et leur champ d'entrée.
    base64: (&'a [String], &'a str),
    keep_gps: bool,
    /// Numéro du désordre et nombre de photos qu'il porte déjà, pour les noms.
    number: u32,
    already: usize,
}

impl NewPhotos<'_> {
    /// Photos lues et nettoyées : octets, type de média et nom.
    fn read(&self, ws: &Workspace, doc: &str) -> Result<Vec<NewPhoto>, CommandError> {
        let mut raw = Vec::new();
        for (i, path) in self.paths.0.iter().enumerate() {
            let at = format!("/{}/{i}", self.paths.1);
            let read = ws.env().read_file(path);
            let bytes = read.map_err(|e| e.into_command_error().at(at.clone()))?;
            raw.push((at, Some(path), bytes));
        }
        for (i, text) in self.base64.0.iter().enumerate() {
            let at = format!("/{}/{i}", self.base64.1);
            let bytes = base64::engine::general_purpose::STANDARD.decode(text);
            let bytes = bytes.map_err(|_| invalid(&at, "not_base64"))?;
            raw.push((at, None, bytes));
        }
        let language = &ws.doc(doc)?.project.language;
        let mut photos = Vec::new();
        for (i, (at, path, bytes)) in raw.into_iter().enumerate() {
            let name = photo_name(language, self.number, self.already + i + 1);
            let label = path.map_or(name.as_str(), String::as_str);
            let (clean, media_type) = clean_photo(&bytes, ws.max_asset_bytes, label, self.keep_gps)
                .map_err(|e| e.at(at))?;
            photos.push((clean, media_type, photo_file(&name, media_type)));
        }
        Ok(photos)
    }
}

/// Nom neutre de la photo `photo` du désordre `number`, sans extension.
fn photo_name(language: &str, number: u32, photo: usize) -> String {
    let mut params = serde_json::Map::new();
    params.insert("n".into(), number.into());
    params.insert("photo".into(), photo.into());
    crate::i18n::translate(language, "defect-photo-name", &params)
}

/// Noms des ressources `ids` jointes au désordre `number`, qui porte déjà `already` photos : une
/// ressource sans nom en prend un neutre. Au rejeu, `names` a déjà les bons.
fn asset_photo_names(
    ws: &Workspace,
    doc: &str,
    ids: &[String],
    names: &BTreeMap<String, String>,
    (number, already): (u32, usize),
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut names = names.clone();
    if ws.replaying() {
        return Ok(names);
    }
    let d = ws.doc(doc)?;
    for (i, id) in ids.iter().enumerate() {
        let named = d.project.assets.get(id).is_some_and(|a| a.name.is_some());
        let bytes = d.assets.get(id).filter(|_| !named);
        if let Some(kind) = bytes.and_then(|b| plancraft_io::underlay::sniff(b)) {
            let name = photo_name(&d.project.language, number, already + i + 1);
            let name = photo_file(&name, kind.media_type());
            names.entry(id.clone()).or_insert(name);
        }
    }
    Ok(names)
}

/// Photos parmi `ids` dont le projet n'a pas la position ; `None` si elle n'était pas demandée.
fn without_gps(
    ws: &Workspace,
    doc: &str,
    ids: &[String],
    keep_gps: bool,
) -> Result<Option<usize>, CommandError> {
    let assets = &ws.doc(doc)?.assets;
    let missing = |id: &&String| {
        let bytes = assets.get(*id);
        bytes.is_none_or(|b| plancraft_io::photo::gps(b).is_none())
    };
    Ok(keep_gps.then(|| ids.iter().filter(missing).count()))
}

/// Range dans le document les photos déjà dans le paquet (`existing`), puis les photos `new`, lues
/// et nettoyées ; rend leurs ressources.
pub(crate) fn add_photos(
    ws: &mut Workspace,
    doc: &str,
    new: Vec<NewPhoto>,
    existing: &[String],
    names: &BTreeMap<String, String>,
) -> Result<Vec<String>, CommandError> {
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
        let asset = d.project.assets.entry(id.clone()).or_insert(Asset {
            media_type: kind.media_type().to_owned(),
            size,
            name: None,
        });
        if asset.name.is_none() {
            asset.name = names.get(id).cloned();
        }
    }
    let mut ids: Vec<String> = existing.to_vec();
    for (bytes, media_type, name) in new {
        let id = sha256_hex(&bytes);
        let size = bytes.len() as u64;
        d.assets
            .entry(id.clone())
            .or_insert_with(|| Arc::new(bytes));
        d.project.assets.entry(id.clone()).or_insert(Asset {
            media_type: media_type.to_owned(),
            size,
            name: Some(name),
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

// --- Rattachement à un mur (S24.19) --------------------------------------------------------------

/// Écart sous lequel un désordre est déjà à sa place contre son mur, en mm.
const IN_PLACE: f64 = 0.01;

/// Rattachement du point `p` : au mur `wall_id` s'il est donné, sinon au mur le plus proche à
/// moins de [`crate::elec::SNAP_ATTACH_DISTANCE`] de son épaisseur. Rend l'accroche et la
/// distance à la face ; le point ne bouge pas. `None` : aucun mur en face du point.
fn attach(
    level: &Level,
    types: &[WallType],
    p: [f64; 2],
    wall_id: Option<ProjectId>,
) -> Option<(ElecAnchor, f64)> {
    let mut best: Option<([f64; 2], ElecAnchor, f64)> = None;
    for w in level
        .walls
        .iter()
        .filter(|w| wall_id.is_none_or(|id| id == w.id))
    {
        let f = WallFrame::of(w, types);
        let (dx, dy) = (p[0] - f.origin[0], p[1] - f.origin[1]);
        let t = dx * f.d[0] + dy * f.d[1];
        let s = dx * f.n[0] + dy * f.n[1];
        // Les angles débordent des tracés d'au plus une épaisseur de mur.
        let (len, over) = (w.length(), f.hi - f.lo);
        if t < -over || t > len + over {
            continue;
        }
        let past = (-t).max(t - len).max(0.0);
        let away = (s - f.hi).max(f.lo - s).max(0.0);
        let middle = (f.hi + f.lo) / 2.0;
        // À égalité (raccord de deux murs), celui dont l'axe est le plus proche.
        let rank = [past.hypot(away), (s - middle).abs()];
        if wall_id.is_none() && rank[0] > crate::elec::SNAP_ATTACH_DISTANCE {
            continue;
        }
        if best.as_ref().is_some_and(|b| b.0 <= rank) {
            continue;
        }
        let (side, gap) = if s >= middle {
            (WallSide::Left, s - f.hi)
        } else {
            (WallSide::Right, f.lo - s)
        };
        let anchor = ElecAnchor {
            wall_id: w.id,
            offset: round(t),
            side,
        };
        best = Some((rank, anchor, round(gap)));
    }
    best.map(|(_, a, gap)| (a, gap))
}

/// Le point `p` du niveau `level_id` est-il en face du mur `wall_id` ? Un désordre ne se rattache
/// pas à un mur qu'il dépasse.
pub fn beside(p: &Project, level_id: ProjectId, wall_id: ProjectId, point: [f64; 2]) -> bool {
    p.levels
        .iter()
        .find(|l| l.id == level_id)
        .is_some_and(|l| attach(l, &p.wall_types, point, Some(wall_id)).is_some())
}

/// Pose le désordre `d` au point `position`. `asked` : mur demandé, `null` pour un désordre
/// libre, absent pour le mur le plus proche.
fn place(
    p: &Project,
    d: &mut Defect,
    position: [f64; 2],
    asked: Option<Option<ProjectId>>,
) -> Result<(), CommandError> {
    let level = p.levels.iter().find(|l| l.id == d.level_id);
    if let Some(Some(id)) = asked {
        if !level.is_some_and(|l| l.walls.iter().any(|w| w.id == id)) {
            return Err(CommandError::new("wall_not_found")
                .param("wall_id", id.to_string())
                .at("/wall_id"));
        }
    }
    let found = match (level, asked) {
        (Some(l), None) => attach(l, &p.wall_types, position, None),
        (Some(l), Some(Some(id))) => Some(
            attach(l, &p.wall_types, position, Some(id))
                .ok_or_else(|| invalid("/wall_id", "not_beside_wall"))?,
        ),
        _ => None,
    };
    d.position = position;
    d.wall_gap = found.as_ref().map_or(0.0, |(_, gap)| *gap);
    d.wall = found.map(|(a, _)| a);
    Ok(())
}

/// Position d'un désordre rattaché, d'après la place actuelle de son mur ; `None` si le mur a
/// disparu. Un mur raccourci garde le désordre à son bout.
fn anchored(p: &Project, d: &Defect, a: &ElecAnchor) -> Option<[f64; 2]> {
    let level = p.levels.iter().find(|l| l.id == d.level_id)?;
    let w = level.walls.iter().find(|w| w.id == a.wall_id)?;
    let f = WallFrame::of(w, &p.wall_types);
    let over = f.hi - f.lo;
    let out = match a.side {
        WallSide::Left => d.wall_gap,
        WallSide::Right => -d.wall_gap,
    };
    let t = a.offset.clamp(-over, w.length() + over);
    Some(round_point(f.at(t, f.face(a.side) + out)))
}

/// Mur `wall_id` retracé de `old` à `new` (départ, fin) : la direction de prise de vue de ses
/// désordres tourne avec lui. L'étape d'annulation vient de [`follow_walls`].
pub(crate) fn turn_views(
    defects: &mut [Defect],
    wall_id: ProjectId,
    old: [[f64; 2]; 2],
    new: [[f64; 2]; 2],
) {
    let heading = |[a, b]: [[f64; 2]; 2]| (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees();
    let turned = heading(new) - heading(old);
    if turned.abs() < 1e-6 {
        return;
    }
    for d in defects.iter_mut() {
        if d.wall.as_ref().is_some_and(|a| a.wall_id == wall_id) {
            d.view_dir_deg = d.view_dir_deg.map(|v| norm(v + turned));
        }
    }
}

/// Suite de toute commande modifiante (S24.19) : les désordres rattachés aux murs qui ont bougé
/// les suivent ; ceux dont le mur a disparu restent en place, libres. Rend, par document,
/// l'étape d'annulation qui remet les désordres d'avant.
pub fn follow_walls(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let Some(old) = before.docs.get(name).map(|d| &d.project) else {
            continue;
        };
        let p = &doc.project;
        let still = old.wall_types == p.wall_types
            && old.levels.len() == p.levels.len()
            && old
                .levels
                .iter()
                .zip(&p.levels)
                .all(|(a, b)| a.id == b.id && a.walls == b.walls);
        if still || p.defects.is_empty() {
            continue;
        }
        let mut defects = p.defects.clone();
        for d in &mut defects {
            let Some(a) = &d.wall else { continue };
            // Niveau supprimé : l'annulation le rend avec ses murs.
            if !p.levels.iter().any(|l| l.id == d.level_id) {
                continue;
            }
            match anchored(p, d, a) {
                Some(q) => {
                    if (q[0] - d.position[0]).hypot(q[1] - d.position[1]) > IN_PLACE {
                        d.position = q;
                    }
                }
                None => {
                    d.wall = None;
                    d.wall_gap = 0.0;
                }
            }
        }
        doc.project.defects = defects;
        if doc.project.defects != old.defects {
            steps.push((
                name.clone(),
                Inverse::new(
                    DefectRestore::NAME,
                    RestoreInput {
                        doc: name.clone(),
                        defects: old.defects.clone(),
                        assets: old.assets.clone(),
                    },
                ),
            ));
        }
    }
    steps
}

/// Mur demandé, repris de l'historique : une opération enregistrée avant le rattachement ne
/// nomme pas de mur, et son désordre reste libre comme il l'était.
fn asked_wall(ws: &Workspace, asked: Option<Option<ProjectId>>) -> Option<Option<ProjectId>> {
    match asked {
        None if ws.replaying() => Some(None),
        a => a,
    }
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
    /// Mur auquel rattacher le désordre : il le suivra. Absent : le mur le plus proche, à moins
    /// de 200 mm ; `null` : aucun, le désordre garde sa position.
    #[serde(
        default,
        deserialize_with = "crate::template::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub wall_id: Option<Option<ProjectId>>,
    pub kind: DefectKind,
    /// Gravité : 1 (mineure), 2 (moyenne), 3 (grave).
    pub severity: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Photos à joindre : fichiers de l'hôte (PNG, JPEG, WebP, TIFF). Elles entrent dans le projet
    /// sans la position, la date ni l'appareil, avec un nom neutre.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub photos: Vec<String>,
    /// Photos à joindre, contenu en base64, pour un hôte sans fichiers comme le navigateur ;
    /// jointes après celles de `photos`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub photos_base64: Vec<String>,
    /// Garder dans le projet la position GPS des photos données par `photos` ou `photos_base64` ;
    /// retirée par défaut. Lue dans les JPEG seulement.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_gps: bool,
    /// Photos déjà dans le projet (`asset.add`), jointes avant celles de `photos`. `asset.add`
    /// en a retiré la position, sauf avec son `keep_gps`. Sans nom, elles en prennent un neutre.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asset_ids: Vec<String>,
    /// Nom de fichier des photos de `asset_ids`, par ressource (rejeu).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub asset_names: BTreeMap<String, String>,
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
    /// Avec `keep_gps`, photos ajoutées dont le projet n'a pas la position : fichier sans position,
    /// ou d'un autre type que JPEG.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photos_without_gps: Option<usize>,
    /// Mur auquel le désordre est rattaché ; absent : désordre libre.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Noms de fichier des photos, gardés pour le rejeu.
    #[serde(skip)]
    #[schemars(skip)]
    names: BTreeMap<String, String>,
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
        "wall_not_found",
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
        let p = &ws.doc(&input.doc)?.project;
        let number = p.defects.iter().map(|d| d.number).max().unwrap_or(0) + 1;
        let asset_names = asset_photo_names(
            ws,
            &input.doc,
            &input.asset_ids,
            &input.asset_names,
            (number, 0),
        )?;
        let inverse = restore(ws, &input.doc)?;
        let mut d = Defect {
            id,
            number,
            level_id: input.level_id,
            position: input.position,
            wall: None,
            wall_gap: 0.0,
            kind: input.kind,
            severity: input.severity,
            comment: clean(input.comment),
            photos: Vec::new(),
            view_dir_deg: input.view_dir_deg.map(norm),
        };
        place(p, &mut d, input.position, asked_wall(ws, input.wall_id))?;
        let new = NewPhotos {
            paths: (&input.photos, "photos"),
            base64: (&input.photos_base64, "photos_base64"),
            keep_gps: input.keep_gps,
            number,
            already: input.asset_ids.len(),
        }
        .read(ws, &input.doc)?;
        let photos = add_photos(ws, &input.doc, new, &input.asset_ids, &asset_names)?;
        d.photos = photos.clone();
        let wall_id = d.wall.as_ref().map(|a| a.wall_id);
        ws.doc_mut(&input.doc)?.project.defects.push(d);
        let names = photo_names(ws, &input.doc, &photos)?;
        let photos_without_gps = without_gps(ws, &input.doc, &photos, input.keep_gps)?;
        Ok(Done {
            output: AddOutput {
                defect_id: id,
                number,
                photos,
                photos_without_gps,
                wall_id,
                names,
            },
            inverse,
        })
    }

    /// Rejeu sans relire les fichiers : les photos sont désignées par leur ressource.
    fn recorded_input(&self, input: &Value, output: &AddOutput) -> Value {
        let mut v = input.clone();
        if let Some(o) = v.as_object_mut() {
            for field in ["photos", "photos_base64", "keep_gps"] {
                o.remove(field);
            }
            o.insert("asset_ids".into(), serde_json::json!(output.photos));
            if !output.names.is_empty() {
                o.insert("asset_names".into(), serde_json::json!(output.names));
            }
            o.insert("defect_id".into(), output.defect_id.to_string().into());
            o.insert("wall_id".into(), serde_json::json!(output.wall_id));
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
    /// Mur auquel rattacher le désordre : il le suivra. Absent : inchangé,
    /// ou le mur le plus proche si `position` est donnée ; `null` : détaché.
    #[serde(
        default,
        deserialize_with = "crate::template::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub wall_id: Option<Option<ProjectId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<DefectKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<u8>,
    /// Commentaire ; vide : effacé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Photos à ajouter : fichiers de l'hôte ; nettoyées comme dans `defect.add`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub add_photos: Vec<String>,
    /// Photos à ajouter, contenu en base64 ; après celles de `add_photos`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub add_photos_base64: Vec<String>,
    /// Garder dans le projet la position GPS des photos données par `add_photos` ou
    /// `add_photos_base64` ; retirée par défaut. Lue dans les JPEG seulement.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_gps: bool,
    /// Photos à ajouter, déjà dans le projet, comme dans `defect.add`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asset_ids: Vec<String>,
    /// Nom de fichier des photos de `asset_ids`, par ressource (rejeu).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub asset_names: BTreeMap<String, String>,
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
    /// Avec `keep_gps`, photos ajoutées dont le projet n'a pas la position : fichier sans position,
    /// ou d'un autre type que JPEG.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photos_without_gps: Option<usize>,
    /// Mur auquel le désordre est rattaché ; absent : désordre libre.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Noms de fichier des photos, gardés pour le rejeu.
    #[serde(skip)]
    #[schemars(skip)]
    names: BTreeMap<String, String>,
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
        "wall_not_found",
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
        let asset_names = asset_photo_names(
            ws,
            &input.doc,
            &input.asset_ids,
            &input.asset_names,
            (current.number, current.photos.len()),
        )?;
        let inverse = restore(ws, &input.doc)?;
        let mut placed = current.clone();
        if input.position.is_some() || input.wall_id.is_some() {
            let at = input.position.unwrap_or(current.position);
            let p = &ws.doc(&input.doc)?.project;
            place(p, &mut placed, at, asked_wall(ws, input.wall_id))?;
        }
        let new = NewPhotos {
            paths: (&input.add_photos, "add_photos"),
            base64: (&input.add_photos_base64, "add_photos_base64"),
            keep_gps: input.keep_gps,
            number: current.number,
            already: current.photos.len() + input.asset_ids.len(),
        }
        .read(ws, &input.doc)?;
        let added = add_photos(ws, &input.doc, new, &input.asset_ids, &asset_names)?;
        let photos_without_gps = without_gps(ws, &input.doc, &added, input.keep_gps)?;
        let d = &mut ws.doc_mut(&input.doc)?.project.defects[i];
        *d = placed;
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
        let wall_id = d.wall.as_ref().map(|a| a.wall_id);
        let names = photo_names(ws, &input.doc, &photos)?;
        Ok(Done {
            output: DefectOutput {
                defect_id: input.defect_id,
                photos,
                photos_without_gps,
                wall_id,
                names,
            },
            inverse,
        })
    }

    /// Rejeu sans relire les fichiers : les photos ajoutées sont désignées par leur ressource.
    fn recorded_input(&self, input: &Value, output: &DefectOutput) -> Value {
        let mut v = input.clone();
        if let Some(o) = v.as_object_mut() {
            o.remove("keep_gps");
            let fields = ["add_photos", "add_photos_base64", "asset_ids"];
            let new = fields.map(|f| o.remove(f).is_some());
            if new.contains(&true) {
                o.insert("asset_ids".into(), serde_json::json!(output.photos));
                if !output.names.is_empty() {
                    o.insert("asset_names".into(), serde_json::json!(output.names));
                }
            }
            if o.contains_key("position") {
                o.insert("wall_id".into(), serde_json::json!(output.wall_id));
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
    /// Mur auquel le désordre est rattaché ; absent : désordre libre.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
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
                    wall_id: d.wall.as_ref().map(|a| a.wall_id),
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
