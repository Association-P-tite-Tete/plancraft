//! Import des projets `.sh3d` (S12.6) : un nouveau document avec niveaux, murs, pièces, portes,
//! fenêtres et meubles.
//!
//! - Murs : tracé, épaisseur et hauteur du fichier (hauteur par défaut du fichier, sinon du
//!   niveau). Murs courbes ramenés à leur corde, murs en pente à leur plus grande hauteur.
//! - Portes et fenêtres : posées dans le mur le plus proche du même niveau (largeur, hauteur,
//!   allège) ; sans mur assez proche ou assez long, ou en recouvrement : ignorées et comptées.
//! - Pièces : leur nom est repris par la pièce détectée qui les recouvre (S05.1).
//! - Meubles : objet de la bibliothèque le plus proche (mot du nom, puis dimensions), sinon une
//!   boîte aux mêmes dimensions (objet du projet), selon `furniture`.
//!
//! Le nom du logiciel d'origine n'apparaît nulle part : le format est désigné par son extension.

use std::sync::Arc;

use plancraft_io::mesh::{self, Material, Model3, Node, Primitive};
use plancraft_io::sh3d::{self, Home, Piece};
use plancraft_model::{
    sha256_hex, Asset, ImportedItem, Level, LevelKind, MaterialLicense, Opening, OpeningKind,
    PlacedObject, ProjectId, Room, RoomState, Slab, Wall, WallAlignment, WallCategory,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::{NewInput, ProjectNew, Workspace};
use crate::{CommandError, CommandInfo, Registry, Session};

/// Hauteur d'étage d'un fichier sans niveau ni hauteur de murs, en mm.
const DEFAULT_HEIGHT: f64 = 2500.0;
/// Écart toléré entre une porte ou fenêtre et la face de son mur, en mm.
const OPENING_TOLERANCE: f64 = 150.0;
/// Allège au-delà de laquelle une baie sans nom parlant est une fenêtre, en mm.
const WINDOW_SILL: f64 = 300.0;
/// Côté du cube de la boîte de remplacement (ressource), en mm.
const BOX_SIZE: f64 = 1000.0;

/// Traitement des meubles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FurnitureMode {
    /// Objet de la bibliothèque le plus proche, sinon une boîte.
    #[default]
    Match,
    /// Une boîte aux mêmes dimensions pour chaque meuble.
    Box,
    /// Meubles ignorés.
    Skip,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportInput {
    /// Fichier `.sh3d` lu.
    pub path: String,
    #[serde(default)]
    pub furniture: FurnitureMode,
    /// Nom du projet créé ; absent : celui du fichier, sinon le nom du fichier.
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Default, Serialize, JsonSchema)]
pub struct FurnitureReport {
    pub matched: usize,
    pub boxed: usize,
    pub skipped: usize,
}

#[derive(Debug, Default, Serialize, JsonSchema)]
pub struct ImportReport {
    pub levels: usize,
    pub walls: usize,
    pub rooms: usize,
    pub openings: usize,
    pub furniture: FurnitureReport,
    /// Éléments non repris : murs nuls, portes et fenêtres sans mur, et éléments du fichier sans
    /// équivalent (lignes, cotes, textes, caméras…), par nom.
    pub ignored: std::collections::BTreeMap<String, usize>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ImportOutput {
    /// Document créé.
    pub doc: String,
    pub report: ImportReport,
}

pub struct ImportSh3d;
impl CommandInfo for ImportSh3d {
    type Input = ImportInput;
    type Output = ImportOutput;
    const NAME: &'static str = "import.sh3d";
    const SUMMARY_KEY: &'static str = "import-sh3d-summary";
    const ERRORS: &'static [&'static str] = &["invalid_sh3d", "file_not_found", "io_error"];
    const LONG_RUNNING: bool = true;
}

fn level_kind(elevation: f64, first_above_ground: bool) -> LevelKind {
    if elevation < -500.0 {
        LevelKind::Cellar
    } else if first_above_ground {
        LevelKind::GroundFloor
    } else {
        LevelKind::Storey
    }
}

/// Catalogue : mots du nom (français, anglais) → préfixes d'identifiants d'articles.
const KEYWORDS: &[(&[&str], &[&str])] = &[
    (&["superpos", "bunk"], &["bunk-bed"]),
    (&["berceau", "crib"], &["crib"]),
    (&["canap", "sofa", "couch"], &["sofa"]),
    (&["fauteuil", "armchair"], &["armchair"]),
    (&["tabouret", "stool"], &["stool", "bar-stool"]),
    (&["chaise", "chair"], &["chair"]),
    (&["lit", "bed"], &["bed-"]),
    (&["table basse", "coffee table"], &["coffee-table"]),
    (&["bureau", "desk"], &["desk"]),
    (&["chevet", "nightstand", "bedside"], &["nightstand"]),
    (&["commode", "dresser"], &["dresser"]),
    (
        &["armoire", "penderie", "wardrobe", "closet"],
        &["wardrobe"],
    ),
    (
        &["biblioth", "étagère", "etagere", "bookcase", "shelf"],
        &["bookcase"],
    ),
    (&["baignoire", "bathtub", "bath"], &["bathtub"]),
    (&["douche", "shower"], &["shower"]),
    (&["wc", "toilet"], &["wc"]),
    (&["lavabo", "vasque", "washbasin"], &["washbasin", "basin"]),
    (&["évier", "evier", "sink"], &["kitchen-sink"]),
    (
        &["réfrigérateur", "refrigerateur", "frigo", "fridge"],
        &["fridge"],
    ),
    (&["lave-vaisselle", "dishwasher"], &["dishwasher"]),
    (&["lave-linge", "washing"], &["washing-machine"]),
    (
        &["cuisinière", "cuisiniere", "cooker", "oven", "four"],
        &["cooker"],
    ),
    (&["piano"], &["piano"]),
    (&["télé", "tele", "tv"], &["tv"]),
    (&["plante", "plant"], &["plant"]),
    (&["lampe", "lamp"], &["floor-lamp", "table-lamp"]),
    (&["table"], &["dining-table", "kitchen-table"]),
];

/// Article de la bibliothèque le plus proche : préfixes du premier mot trouvé dans le nom, puis
/// dimensions les plus proches en plan.
fn best_item(p: &Piece) -> Option<&'static crate::library::Item> {
    let text = format!(
        "{} {}",
        p.name.to_lowercase(),
        p.catalog_id.clone().unwrap_or_default().to_lowercase()
    );
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric() && c != '-' && c != 'é' && c != 'è')
        .filter(|w| !w.is_empty())
        .collect();
    let has = |k: &str| {
        if k.contains(' ') {
            text.contains(k)
        } else if k.len() <= 3 {
            words
                .iter()
                .any(|w| *w == k || w.starts_with(&format!("{k}-")))
        } else {
            text.contains(k)
        }
    };
    let (_, prefixes) = KEYWORDS.iter().find(|(ks, _)| ks.iter().any(|k| has(k)))?;
    crate::library::catalog()
        .iter()
        .filter(|i| !i.id.starts_with("test-"))
        .filter(|i| prefixes.iter().any(|x| i.id.starts_with(x)))
        .min_by(|a, b| {
            let d = |i: &crate::library::Item| {
                let (w, dp) = (p.size[0].max(1.0), p.size[1].max(1.0));
                ((i.size[0] - w) / w).abs() + ((i.size[1] - dp) / dp).abs()
            };
            d(a).total_cmp(&d(b))
        })
}

/// Cube unité (mètres, +y vertical, base au sol centrée) de la boîte de remplacement.
fn box_model() -> Model3 {
    let h = 0.5f32;
    let c = [
        [-h, 0.0, -h],
        [h, 0.0, -h],
        [h, 0.0, h],
        [-h, 0.0, h],
        [-h, 1.0, -h],
        [h, 1.0, -h],
        [h, 1.0, h],
        [-h, 1.0, h],
    ];
    let faces: [[usize; 4]; 6] = [
        [0, 1, 2, 3],
        [4, 7, 6, 5],
        [0, 4, 5, 1],
        [1, 5, 6, 2],
        [2, 6, 7, 3],
        [3, 7, 4, 0],
    ];
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for f in faces {
        let base = positions.len() as u32;
        positions.extend(f.iter().map(|k| c[*k]));
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Model3 {
        nodes: vec![Node {
            name: "box".into(),
            primitives: vec![Primitive {
                material: 0,
                positions,
                uvs: Vec::new(),
                indices,
            }],
            children: Vec::new(),
        }],
        materials: vec![Material::default()],
        textures: Vec::new(),
    }
}

/// Distance d'un point au segment `[a, b]`, et abscisse de sa projection depuis `a`.
fn project(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> (f64, f64) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len).clamp(0.0, len);
    let q = [a[0] + dx * t / len, a[1] + dy * t / len];
    ((p[0] - q[0]).hypot(p[1] - q[1]), t)
}

fn is_window(p: &Piece) -> bool {
    let n = format!(
        "{} {}",
        p.name.to_lowercase(),
        p.catalog_id.clone().unwrap_or_default().to_lowercase()
    );
    if n.contains("fenêtre") || n.contains("fenetre") || n.contains("window") {
        true
    } else if n.contains("porte") || n.contains("door") {
        false
    } else {
        p.elevation > WINDOW_SILL
    }
}

fn file_stem(path: &str) -> Option<String> {
    let f = path.rsplit(['/', '\\']).next()?;
    let s = f.rsplit_once('.').map_or(f, |(s, _)| s);
    (!s.is_empty()).then(|| s.to_owned())
}

impl Session<Workspace> for ImportSh3d {
    fn run(&self, input: ImportInput, ws: &mut Workspace) -> Result<ImportOutput, CommandError> {
        ws.progress(0, Self::SUMMARY_KEY)?;
        let bytes = ws
            .env()
            .read_file(&input.path)
            .map_err(|e| e.into_command_error())?;
        let home: Home = sh3d::read(&bytes).map_err(|e| {
            CommandError::new("invalid_sh3d")
                .param("detail", e.0)
                .at("/path")
        })?;
        ws.progress(40, Self::SUMMARY_KEY)?;
        let name = input
            .name
            .clone()
            .or_else(|| home.name.clone().filter(|n| !n.trim().is_empty()))
            .and_then(|n| file_stem(&n).or(Some(n)))
            .or_else(|| file_stem(&input.path))
            .unwrap_or_else(|| "Projet".to_owned());
        let doc = ProjectNew
            .run(
                NewInput {
                    name,
                    country: None,
                    language: None,
                    template_id: None,
                    levels: None,
                    units: None,
                },
                ws,
            )?
            .doc;
        // Identifiants tirés d'avance (le document est emprunté ensuite).
        let count = home.levels.len().max(1) + home.walls.len() + 2 * home.pieces.len() + 2;
        let mut fresh: std::collections::VecDeque<ProjectId> =
            (0..count).map(|_| ws.new_id()).collect();
        let mut next = move || fresh.pop_front().expect("identifiants tirés");
        let mut report = ImportReport {
            ignored: home.ignored.clone(),
            ..ImportReport::default()
        };
        let ignore =
            |r: &mut ImportReport, k: &str| *r.ignored.entry(k.to_owned()).or_default() += 1;
        let d = ws.doc_mut(&doc)?;
        let p = &mut d.project;
        let language = p.language.clone();
        let template = {
            let mut l = p.levels[0].clone();
            l.walls.clear();
            l.rooms.clear();
            l.objects.clear();
            l
        };
        // Niveaux (REQ-02), par altitude puis ordre du fichier.
        let mut levels = home.levels.clone();
        levels.sort_by(|a, b| {
            a.elevation
                .total_cmp(&b.elevation)
                .then(a.elevation_index.cmp(&b.elevation_index))
        });
        let mut ids: Vec<String> = Vec::new();
        p.levels.clear();
        let mut above = false;
        if levels.is_empty() {
            let id = next();
            p.levels.push(Level {
                id,
                storey_height: home.wall_height.unwrap_or(DEFAULT_HEIGHT),
                slabs: vec![Slab::for_level(id)],
                ..template.clone()
            });
            ids.push(String::new());
        }
        for l in &levels {
            let id = next();
            let first = !above && l.elevation >= -500.0;
            above |= first;
            let mut name = if l.name.trim().is_empty() {
                format!("{}", p.levels.len())
            } else {
                l.name.trim().to_owned()
            };
            if p.levels.iter().any(|x| x.name.eq_ignore_ascii_case(&name)) {
                name = format!("{name} ({})", p.levels.len() + 1);
            }
            p.levels.push(Level {
                id,
                name,
                kind: level_kind(l.elevation, first),
                elevation: l.elevation,
                storey_height: l.height.max(1.0),
                floor_thickness: l.floor_thickness.max(0.0),
                slabs: vec![Slab::for_level(id)],
                ..template.clone()
            });
            ids.push(l.id.clone());
        }
        report.levels = p.levels.len();
        let level_of = |l: &Option<String>| -> usize {
            l.as_ref()
                .and_then(|l| ids.iter().position(|x| x == l))
                .unwrap_or(0)
        };
        // Murs (REQ-03, REQ-07).
        for w in &home.walls {
            let li = level_of(&w.level);
            if (w.end[0] - w.start[0]).hypot(w.end[1] - w.start[1]) < 1.0 || w.thickness <= 0.0 {
                ignore(&mut report, "wall");
                continue;
            }
            let height = match (w.height, w.height_at_end) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            }
            .or(home.wall_height)
            .unwrap_or(p.levels[li].storey_height);
            p.levels[li].walls.push(Wall {
                id: next(),
                start: w.start,
                end: w.end,
                thickness: w.thickness,
                height: height.max(1.0),
                alignment: WallAlignment::Center,
                walltype_id: None,
                reference: None,
                category: WallCategory::Wall,
                linings: Vec::new(),
                openings: Vec::new(),
                niches: Vec::new(),
                contact: Default::default(),
                photos: Vec::new(),
                shape: None,
            });
            report.walls += 1;
        }
        // Portes et fenêtres (REQ-05) : mur le plus proche du même niveau.
        let mut box_item: Option<String> = None;
        let mut box_asset: Option<(String, Arc<Vec<u8>>)> = None;
        for pc in &home.pieces {
            let li = level_of(&pc.level);
            if pc.door_or_window {
                let level = &mut p.levels[li];
                let best = level
                    .walls
                    .iter()
                    .enumerate()
                    .map(|(k, w)| {
                        let (dist, t) = project(pc.center, w.start, w.end);
                        (k, dist - w.thickness / 2.0, t)
                    })
                    .filter(|(_, gap, _)| *gap <= pc.size[1] / 2.0 + OPENING_TOLERANCE)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                let placed = best.and_then(|(k, _, t)| {
                    let w = &mut level.walls[k];
                    let len = (w.end[0] - w.start[0]).hypot(w.end[1] - w.start[1]);
                    let width = pc.size[0];
                    if width <= 0.0 || width > len || pc.size[2] <= 0.0 {
                        return None;
                    }
                    let offset = (t - width / 2.0).clamp(0.0, len - width);
                    let overlaps = w
                        .openings
                        .iter()
                        .any(|o| offset < o.offset + o.width && o.offset < offset + width);
                    if overlaps {
                        return None;
                    }
                    let window = is_window(pc);
                    w.openings.push(Opening {
                        id: next(),
                        kind: if window {
                            OpeningKind::Single
                        } else {
                            OpeningKind::Swing
                        },
                        offset,
                        width,
                        height: pc.size[2].min(w.height),
                        hinge_side: Default::default(),
                        opens_to: Default::default(),
                        frame: 0.0,
                        sill: pc.elevation.max(0.0),
                        shutter: None,
                        setting: None,
                        arch: None,
                        lintel: None,
                    });
                    Some(())
                });
                match placed {
                    Some(()) => report.openings += 1,
                    None => ignore(&mut report, "doorOrWindow"),
                }
                continue;
            }
            // Meubles (REQ-06).
            let matched = match input.furniture {
                FurnitureMode::Skip => {
                    report.furniture.skipped += 1;
                    continue;
                }
                FurnitureMode::Box => None,
                FurnitureMode::Match => best_item(pc),
            };
            let (item_id, size) = match matched {
                Some(item) => {
                    report.furniture.matched += 1;
                    let size = if item.resizable { pc.size } else { item.size };
                    (item.id.clone(), size)
                }
                None => {
                    report.furniture.boxed += 1;
                    let id = box_item
                        .get_or_insert_with(|| format!("{}{}", crate::imported::PREFIX, next()))
                        .clone();
                    if box_asset.is_none() {
                        let glb = Arc::new(mesh::write_glb(&box_model()));
                        box_asset = Some((sha256_hex(&glb), glb));
                    }
                    (id, pc.size)
                }
            };
            p.levels[li].objects.push(PlacedObject {
                id: next(),
                item_id,
                point: pc.center,
                elevation: pc.elevation.max(0.0),
                // 0 : le devant regarde vers +y dans le projet, vers −y dans le fichier.
                rotation_deg: (pc.angle_deg + 180.0).rem_euclid(360.0),
                size: size.map(|s| s.max(1.0)),
                wall: None,
            });
        }
        if let (Some(id), Some((asset_id, glb))) = (&box_item, &box_asset) {
            let mut params = serde_json::Map::new();
            params.insert("n".into(), 1.into());
            p.imported_items.push(ImportedItem {
                id: id.clone(),
                name: crate::i18n::translate(&language, "import-sh3d-box-name", &params),
                category: "living".into(),
                size: [BOX_SIZE; 3],
                asset_id: asset_id.clone(),
                triangles: 12,
                outline: vec![
                    [-500.0, -500.0],
                    [500.0, -500.0],
                    [500.0, 500.0],
                    [-500.0, 500.0],
                ],
                license: MaterialLicense {
                    spdx: "MIT".into(),
                    author: "PlanCraft".into(),
                    source_url: String::new(),
                },
            });
            p.assets.entry(asset_id.clone()).or_insert_with(|| Asset {
                media_type: crate::imported::GLB_MEDIA_TYPE.into(),
                size: glb.len() as u64,
                name: Some("box.glb".into()),
            });
        }
        // Pièces (REQ-04) : posées avec leur nom, puis recalées sur les pièces détectées.
        let types = p.wall_types.clone();
        for (li, level) in p.levels.iter_mut().enumerate() {
            for r in home.rooms.iter().filter(|r| level_of(&r.level) == li) {
                if r.points.len() < 3 {
                    continue;
                }
                level.room_counter += 1;
                let n = level.room_counter;
                level.rooms.push(Room {
                    id: crate::room::room_id(level.id, n),
                    name: r.name.clone().unwrap_or_else(|| {
                        let mut params = serde_json::Map::new();
                        params.insert("n".into(), n.into());
                        crate::i18n::translate(&language, "room-default-name", &params)
                    }),
                    usage: None,
                    color: None,
                    polygon: vec![r.points.clone()],
                    state: RoomState::Closed,
                    ceiling: None,
                    label_point: None,
                    lot_id: None,
                });
            }
            crate::room::detect_level(level, &types, &language);
            crate::slab::sync_level(level, &types);
            report.rooms += level.rooms.len();
        }
        if let Some((asset_id, glb)) = box_asset {
            d.assets.entry(asset_id).or_insert(glb);
        }
        crate::imported::cache(d);
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(ImportOutput { doc, report })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(ImportSh3d)
}
