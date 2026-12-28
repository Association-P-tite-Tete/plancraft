//! Matériaux et finitions (S06.7) : `material.list`, `material.create`, `material.apply`,
//! `material.pick`, `material.areas` et l'inverse `material.restore`.
//!
//! Bibliothèque fournie : `data/materials.json` (créée par le projet, couleurs unies), à laquelle
//! s'ajoutent les matériaux du projet (`Project::materials`, texture en ressource et licence
//! déclarée). Les finitions (`Project::finishes`) affectent un matériau au projet, à un niveau,
//! une pièce, un objet ou une face d'objet ; pour chaque face, la cible la plus précise
//! l'emporte (REQ-04).
//!
//! Faces nommées de façon stable (elles survivent au remaillage) : `left` et `right` d'un mur ou
//! d'une cloison (côtés de son tracé, doublages compris), `floor` et `ceiling` d'une pièce, `top`
//! et `bottom` d'un plancher. Les affectations au projet, à un niveau ou à une pièce couvrent les
//! faces de finition : faces des murs, sols et plafonds des pièces ; une pièce couvre son sol,
//! son plafond et les faces des murs tournées vers elle. Les faces d'un plancher ne prennent
//! une finition que par la face ou l'objet.

use std::collections::{BTreeMap, HashMap};

use plancraft_geom::roof::RoofGeometry;
use plancraft_model::{
    Finishes, Level, MaterialLicense, Project, ProjectId, ProjectMaterial, TextureTransform, Wall,
    WallSide,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry};

/// Licences admises pour une texture (INV-4) : CC0 et CC-BY, par leur identifiant SPDX.
pub fn license_allowed(spdx: &str) -> bool {
    spdx == "CC0-1.0"
        || spdx.starts_with("CC-BY-") && !spdx.contains("-NC") && !spdx.contains("-ND")
}

/// Licence de la bibliothèque fournie.
pub fn builtin_license() -> MaterialLicense {
    MaterialLicense {
        spdx: "CC0-1.0".into(),
        author: "Projet PlanCraft".into(),
        source_url: String::new(),
    }
}

/// Familles de hachure admises.
pub const HATCHES: [&str; 4] = ["masonry", "concrete", "insulation", "wood"];

/// Matériau tel que décrit aux appelants (REQ-02).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct MaterialInfo {
    pub material_id: String,
    /// Clé de traduction du nom (bibliothèque fournie).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    /// Nom dans la langue du projet.
    pub name: String,
    pub family: String,
    /// `#rrggbb`.
    pub color: String,
    /// Texture du matériau (S06.9) ; absente : couleur unie.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texture: Option<TextureInfo>,
    pub roughness: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hatch: Option<String>,
    pub license: MaterialLicense,
    /// `builtin` (bibliothèque fournie) ou `project`.
    pub origin: String,
}

/// Côté du motif d'une texture du projet sans côté déclaré, en mm.
pub const DEFAULT_TEXTURE_SIDE_MM: f64 = 1000.0;
/// Plus grand côté d'une image de texture, en pixels (REQ-10).
pub const MAX_TEXTURE_SIDE: u32 = 4096;
/// Plus grand poids d'une image de texture, en octets (REQ-10).
pub const MAX_TEXTURE_BYTES: usize = 16 * 1024 * 1024;

/// D'où vient l'image d'une texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextureSource {
    /// Bibliothèque fournie (`assets/textures`).
    Builtin,
    /// Ressource du projet (`assets`).
    Asset,
}

/// Texture d'un matériau (S06.9/REQ-01).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TextureInfo {
    /// Identifiant de la texture fournie, ou de la ressource du projet.
    pub texture_id: String,
    pub source: TextureSource,
    /// Côté du motif, en mm.
    pub side_mm: f64,
    /// Famille de la texture fournie (`tile`, `parquet`, `brick`, `stone`, `render`,
    /// `concrete`, `wood`, `carpet`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    pub license: MaterialLicense,
}

/// Entrée du manifeste `assets/textures/manifest.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct TextureEntry {
    pub id: String,
    pub file: String,
    pub family: String,
    pub side_mm: f64,
    pub license: MaterialLicense,
}

#[derive(Deserialize)]
struct TextureManifest {
    textures: Vec<TextureEntry>,
}

/// Textures de la bibliothèque fournie (manifeste embarqué ; les images restent des fichiers).
pub fn texture_manifest() -> &'static [TextureEntry] {
    static M: std::sync::OnceLock<Vec<TextureEntry>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let m: TextureManifest =
            serde_json::from_str(include_str!("../../../assets/textures/manifest.json"))
                .expect("assets/textures/manifest.json valide");
        m.textures
    })
}

fn builtin_texture_info(t: &crate::walltype::BuiltinTexture) -> Option<TextureInfo> {
    let e = texture_manifest().iter().find(|e| e.id == t.id)?;
    Some(TextureInfo {
        texture_id: e.id.clone(),
        source: TextureSource::Builtin,
        side_mm: t.side_mm,
        family: Some(e.family.clone()),
        license: e.license.clone(),
    })
}

/// Texture du matériau `id` (bibliothèque ou projet), s'il en a une.
pub fn texture(p: &Project, id: &str) -> Option<TextureInfo> {
    if let Some(m) = p.materials.iter().find(|m| m.id == id) {
        return m.texture_asset.as_ref().map(|a| TextureInfo {
            texture_id: a.clone(),
            source: TextureSource::Asset,
            side_mm: m.texture_scale_mm.unwrap_or(DEFAULT_TEXTURE_SIDE_MM),
            family: None,
            license: m.license.clone().unwrap_or_else(builtin_license),
        });
    }
    crate::walltype::material(id)?
        .texture
        .as_ref()
        .and_then(builtin_texture_info)
}

/// Face d'une toiture pour le placement du motif : toute la couverture (S06.9/REQ-04).
pub const COVERING: &str = "covering";

/// Placement du motif réglé sur la face `face` de l'objet `id` (REQ-04, REQ-05).
pub fn texture_transform(p: &Project, id: ProjectId, face: &str) -> TextureTransform {
    p.finishes
        .textures
        .get(&id)
        .and_then(|f| f.get(face))
        .cloned()
        .unwrap_or_default()
}

/// Enregistre le placement `t` ; le placement par défaut ne garde pas d'entrée.
fn put_transform(p: &mut Project, id: ProjectId, face: &str, t: TextureTransform) {
    let all = &mut p.finishes.textures;
    if t != TextureTransform::default() {
        all.entry(id).or_default().insert(face.to_owned(), t);
    } else if let Some(faces) = all.get_mut(&id) {
        faces.remove(face);
        if faces.is_empty() {
            all.remove(&id);
        }
    }
}

/// Garde en place les motifs du mur `id`, dont le départ a bougé de `-by` mm le long du tracé :
/// ceux qui sont réglés et ceux qui se voient au placement par défaut.
pub(crate) fn shift_motif(p: &mut Project, id: ProjectId, by: f64) {
    let Some(h) = holder(p, id).filter(|_| by.abs() > 1e-6) else {
        return;
    };
    let mut faces: Vec<String> = face_textures(p, h, None)
        .into_iter()
        .map(|f| f.face)
        .collect();
    faces.extend(
        p.finishes
            .textures
            .get(&id)
            .into_iter()
            .flat_map(|f| f.keys().cloned()),
    );
    faces.sort();
    faces.dedup();
    for face in faces {
        let mut t = texture_transform(p, id, &face);
        t.offset_mm[0] = ((t.offset_mm[0] + by) * 1000.0).round() / 1000.0;
        put_transform(p, id, &face, t);
    }
}

/// Matière d'une zone de revêtement mural (S03.9).
fn zone_material(p: &Project, id: ProjectId) -> Option<String> {
    p.levels
        .iter()
        .flat_map(|l| &l.wall_finish_zones)
        .find(|z| z.id == id)
        .map(|z| z.material_id.clone())
}

/// Objet dont le motif se place : ceux de [`holder`] et les zones de revêtement mural, dont la
/// matière est un réglage de la zone et non une finition.
fn textured(p: &Project, id: ProjectId) -> Option<Holder<'_>> {
    holder(p, id).or_else(|| {
        let l = p
            .levels
            .iter()
            .find(|l| l.wall_finish_zones.iter().any(|z| z.id == id))?;
        Some(Holder::Other(id, l.id))
    })
}

/// Faces de `h` dont le motif se place : les faces nommées, toute la couverture d'un toit ou
/// d'une zone de revêtement.
fn texture_faces(p: &Project, h: Holder<'_>) -> &'static [&'static str] {
    let mut roofs = p.levels.iter().flat_map(|l| &l.roofs);
    match h {
        Holder::Other(id, _) if zone_material(p, id).is_some() => &[COVERING],
        Holder::Other(id, _) if roofs.any(|r| r.id == id) => &[COVERING],
        _ => h.faces(),
    }
}

/// Motif d'une face : matériau texturé et placement (S06.9).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct FaceTexture {
    /// Face à passer à `material.texture.set`.
    pub face: String,
    pub material_id: String,
    /// Côté du motif du matériau, en mm.
    pub side_mm: f64,
    /// Côté réglé sur la face, en mm ; absent : celui du matériau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_mm: Option<f64>,
    pub rotation_deg: f64,
    pub offset_mm: [f64; 2],
}

/// Motifs visibles de `h` : faces dont la finition a une texture ; `face` : cette face seule.
fn face_textures(p: &Project, h: Holder<'_>, face: Option<&str>) -> Vec<FaceTexture> {
    texture_faces(p, h)
        .iter()
        .filter(|f| face.is_none_or(|x| x == **f))
        .filter_map(|f| {
            let named = (*f != COVERING).then_some(*f);
            let material_id = zone_material(p, h.id()).or_else(|| {
                let (m, source) = effective(p, h, named);
                m.filter(|_| source != Source::Construction)
            })?;
            let side_mm = texture(p, &material_id)?.side_mm;
            let t = texture_transform(p, h.id(), f);
            Some(FaceTexture {
                face: (*f).to_owned(),
                material_id,
                side_mm,
                scale_mm: t.scale_mm,
                rotation_deg: t.rotation_deg,
                offset_mm: t.offset_mm,
            })
        })
        .collect()
}

fn lang(p: &Project) -> String {
    p.language
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Tous les matériaux disponibles dans le projet : bibliothèque fournie, puis ceux du projet.
pub fn all(p: &Project) -> Vec<MaterialInfo> {
    let lang = lang(p);
    let mut out: Vec<MaterialInfo> = crate::walltype::materials()
        .iter()
        .map(|m| {
            let key = format!("material-builtin-{}", m.id.replace('_', "-"));
            let name = if crate::i18n::has_key(&lang, &key) {
                crate::i18n::translate(&lang, &key, &serde_json::Map::new())
            } else {
                m.name.clone()
            };
            MaterialInfo {
                material_id: m.id.clone(),
                name_key: Some(key),
                name,
                family: m.family.clone(),
                color: m.color.clone().unwrap_or_else(|| "#cccccc".into()),
                texture: m.texture.as_ref().and_then(builtin_texture_info),
                roughness: m.roughness,
                hatch: m.hatch.clone(),
                license: builtin_license(),
                origin: "builtin".into(),
            }
        })
        .collect();
    out.extend(p.materials.iter().map(|m| MaterialInfo {
        material_id: m.id.clone(),
        name_key: None,
        name: m.name.clone(),
        family: m.family.clone(),
        color: m.color.clone(),
        texture: m.texture_asset.as_ref().map(|a| TextureInfo {
            texture_id: a.clone(),
            source: TextureSource::Asset,
            side_mm: m.texture_scale_mm.unwrap_or(DEFAULT_TEXTURE_SIDE_MM),
            family: None,
            license: m.license.clone().unwrap_or_else(builtin_license),
        }),
        roughness: m.roughness,
        hatch: m.hatch.clone(),
        license: m.license.clone().unwrap_or_else(builtin_license),
        origin: "project".into(),
    }));
    out
}

/// Couleur `#rrggbb` du matériau `id` (bibliothèque ou projet).
pub fn color(p: &Project, id: &str) -> Option<String> {
    p.materials
        .iter()
        .find(|m| m.id == id)
        .map(|m| m.color.clone())
        .or_else(|| crate::walltype::material(id).and_then(|m| m.color.clone()))
}

/// Vrai si le matériau `id` existe.
pub fn exists(p: &Project, id: &str) -> bool {
    p.materials.iter().any(|m| m.id == id) || crate::walltype::material(id).is_some()
}

fn material_not_found(id: &str, path: &str) -> CommandError {
    CommandError::new("material_not_found")
        .param("material_id", id.to_owned())
        .at(path.to_owned())
}

fn target_not_found(target: String, path: &str) -> CommandError {
    CommandError::new("target_not_found")
        .param("target", target)
        .at(path.to_owned())
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

// --- Faces ----------------------------------------------------------------------------------

/// Sorte d'objet porteur de faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Holder<'a> {
    Wall(&'a Level, &'a Wall),
    Room(&'a Level, ProjectId),
    Slab(&'a Level, ProjectId),
    /// Autre objet (ouverture, escalier, appareil…) : affectation à l'objet seulement.
    Other(ProjectId, ProjectId),
}

impl Holder<'_> {
    pub fn level_id(&self) -> ProjectId {
        match self {
            Holder::Wall(l, _) | Holder::Room(l, _) | Holder::Slab(l, _) => l.id,
            Holder::Other(_, l) => *l,
        }
    }

    pub fn id(&self) -> ProjectId {
        match self {
            Holder::Wall(_, w) => w.id,
            Holder::Room(_, id) | Holder::Slab(_, id) | Holder::Other(id, _) => *id,
        }
    }

    /// Faces nommées de l'objet.
    pub fn faces(&self) -> &'static [&'static str] {
        match self {
            Holder::Wall(..) => &["left", "right"],
            Holder::Room(..) => &["floor", "ceiling"],
            Holder::Slab(..) => &["top", "bottom"],
            Holder::Other(..) => &[],
        }
    }
}

/// Objet `id` du projet, où qu'il soit.
pub fn holder(p: &Project, id: ProjectId) -> Option<Holder<'_>> {
    for l in &p.levels {
        if let Some(w) = l.walls.iter().find(|w| w.id == id) {
            return Some(Holder::Wall(l, w));
        }
        if l.rooms.iter().any(|r| r.id == id) {
            return Some(Holder::Room(l, id));
        }
        if l.slabs.iter().any(|s| s.id == id) {
            return Some(Holder::Slab(l, id));
        }
    }
    crate::describe::find_object(p, id).map(|o| Holder::Other(o.id, o.level_id))
}

/// Côté d'un mur.
pub fn side(face: &str) -> Option<WallSide> {
    match face {
        "left" => Some(WallSide::Left),
        "right" => Some(WallSide::Right),
        _ => None,
    }
}

/// Épaisseur des doublages posés du côté `side` du mur.
pub fn lining_depth(w: &Wall, side: WallSide) -> f64 {
    w.linings
        .iter()
        .filter(|l| l.side == side)
        .map(plancraft_model::Lining::thickness)
        .fold(0.0, f64::max)
}

/// Pièce du niveau vers laquelle donne la face `side` du mur : celle qui contient un point pris
/// à 50 mm devant la face, au milieu du mur.
pub fn room_facing(p: &Project, level: &Level, w: &Wall, side: WallSide) -> Option<ProjectId> {
    room_facing_at(p, level, w, side, 0.5)
}

/// Comme [`room_facing`], à la part `along` (0 à 1) de la longueur du mur.
pub fn room_facing_at(
    p: &Project,
    level: &Level,
    w: &Wall,
    side: WallSide,
    along: f64,
) -> Option<ProjectId> {
    let f = plancraft_geom::WallFrame::of(w, &p.wall_types);
    let sgn = match side {
        WallSide::Left => 1.0,
        WallSide::Right => -1.0,
    };
    let at = f.at(
        w.length() * along,
        f.face(side) + sgn * (lining_depth(w, side) + 50.0),
    );
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, at))
        .map(|r| r.id)
}

/// Cible d'où vient un matériau effectif.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Face,
    Object,
    Room,
    Level,
    Project,
    /// Aucune finition : matériau de construction de la face, s'il est connu.
    Construction,
}

/// Matériau effectif de la face `face` (ou de l'objet sans face) et sa source (REQ-04).
pub fn effective(p: &Project, h: Holder<'_>, face: Option<&str>) -> (Option<String>, Source) {
    let f = &p.finishes;
    let id = h.id();
    if let Some(m) = face.and_then(|face| f.faces.get(&id).and_then(|fs| fs.get(face))) {
        return (Some(m.clone()), Source::Face);
    }
    if let Some(m) = f.objects.get(&id) {
        return (Some(m.clone()), Source::Object);
    }
    // Faces de finition : pièce bordée, niveau, projet.
    let finish_face = match h {
        Holder::Wall(..) => face.is_some(),
        Holder::Room(..) => true,
        _ => false,
    };
    if finish_face {
        let room = match (h, face.and_then(side)) {
            (Holder::Room(_, r), _) => Some(r),
            (Holder::Wall(l, w), Some(s)) => room_facing(p, l, w, s),
            _ => None,
        };
        if let Some(m) = room.and_then(|r| f.rooms.get(&r)) {
            return (Some(m.clone()), Source::Room);
        }
        if let Some(m) = f.levels.get(&h.level_id()) {
            return (Some(m.clone()), Source::Level);
        }
        if let Some(m) = &f.project {
            return (Some(m.clone()), Source::Project);
        }
    }
    (construction(p, h, face), Source::Construction)
}

/// Matériau de construction d'une face sans finition : couche extérieure du mur de ce côté
/// (plaque de plâtre d'un doublage), couche haute ou basse du plancher.
pub fn construction(p: &Project, h: Holder<'_>, face: Option<&str>) -> Option<String> {
    match (h, face) {
        (Holder::Wall(_, w), Some(face)) => {
            let s = side(face)?;
            if w.linings.iter().any(|l| l.side == s) {
                return Some("plasterboard".into());
            }
            let bands = w.bands(&p.wall_types);
            let b = match s {
                WallSide::Left => bands.last(),
                WallSide::Right => bands.first(),
            }?;
            b.material_id.clone()
        }
        (Holder::Slab(l, id), Some(face)) => {
            let s = l.slabs.iter().find(|s| s.id == id)?;
            let t = p
                .floor_types
                .iter()
                .find(|t| Some(t.id) == s.floortype_id)?;
            let layer = if face == "top" {
                t.layers.first()
            } else {
                t.layers.last()
            }?;
            Some(layer.material_id.clone())
        }
        _ => None,
    }
}

/// Face de finition : objet, niveau et nom de la face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceRef<'a> {
    pub holder: Holder<'a>,
    pub face: &'static str,
}

/// Toutes les faces nommées du projet : murs (deux côtés), pièces (sol, plafond), planchers
/// (dessus, dessous).
pub fn faces(p: &Project) -> Vec<FaceRef<'_>> {
    let mut out = Vec::new();
    for l in &p.levels {
        for w in &l.walls {
            for face in ["left", "right"] {
                out.push(FaceRef {
                    holder: Holder::Wall(l, w),
                    face,
                });
            }
        }
        for r in &l.rooms {
            for face in ["floor", "ceiling"] {
                out.push(FaceRef {
                    holder: Holder::Room(l, r.id),
                    face,
                });
            }
        }
        for s in &l.slabs {
            for face in ["top", "bottom"] {
                out.push(FaceRef {
                    holder: Holder::Slab(l, s.id),
                    face,
                });
            }
        }
    }
    out
}

/// Finition d'une face : matériau effectif s'il vient d'une affectation (pas de la
/// construction).
pub fn finish(p: &Project, h: Holder<'_>, face: &str) -> Option<String> {
    match effective(p, h, Some(face)) {
        (m, s) if s != Source::Construction => m,
        _ => None,
    }
}

/// Toitures calculées de chaque niveau, dans l'ordre du projet, pour [`face_area`].
pub fn roofs(p: &Project) -> HashMap<ProjectId, Vec<RoofGeometry>> {
    let levels = p.levels.iter();
    levels
        .map(|l| (l.id, crate::wall_roof::level_roofs(p, l)))
        .collect()
}

/// Surface d'une face, en m² : mur = longueur × hauteur moins les baies, et sur sa face extérieure
/// ce que la toiture prolonge ; pièce = aire du polygone ; plancher = aire nette (trémies déduites).
/// `roofs` : toitures du projet ([`roofs`]).
pub fn face_area(
    p: &Project,
    f: &FaceRef<'_>,
    roofs: &HashMap<ProjectId, Vec<RoofGeometry>>,
) -> f64 {
    let mm2 = match f.holder {
        Holder::Wall(l, w) => {
            let rises = crate::wall_roof::rises(p, l, w.id);
            let roofs = roofs.get(&l.id).map_or(&[][..], Vec::as_slice);
            let more = crate::wall_roof::prolonged(p, l, w, roofs);
            let outer = more.outer.is_some() && more.outer == side(f.face);
            let holes: f64 = w
                .openings
                .iter()
                .map(|o| {
                    let height = crate::wall_roof::height_over(l.elevation, w, &rises, o.span());
                    let h = (o.head_height().min(height) - o.sill.max(0.0)).max(0.0);
                    o.width * h
                })
                .sum();
            // Contour suivant la toiture pour un mur attaché (S03.10/REQ-05), ramené à la face
            // réelle (S03.7/REQ-06) : oblique d'un mur d'épaisseur variable, inclinée d'un faux
            // aplomb.
            let ratio = |real: f64, plain: f64| if plain > 0.0 { real / plain } else { 1.0 };
            let k = side(f.face).map_or(1.0, |s| {
                ratio(w.face_length(&p.wall_types, s), w.length())
                    * ratio(w.face_height(s), w.height)
            });
            let more = if outer { more.area } else { 0.0 };
            ((crate::wall_roof::face_area(p, l, w) + more) * k - holes).max(0.0)
        }
        Holder::Room(l, id) => l
            .rooms
            .iter()
            .find(|r| r.id == id)
            .map_or(0.0, |r| plancraft_geom::slabs::area(&r.polygon)),
        Holder::Slab(l, id) => l.slabs.iter().find(|s| s.id == id).map_or(0.0, |s| {
            plancraft_geom::slabs::area(&crate::slab_opening::net_polygon(l, s))
        }),
        Holder::Other(..) => 0.0,
    };
    mm2 / 1e6
}

/// Effectif de chaque face, pour compter les faces changées.
fn snapshot(p: &Project) -> Vec<(ProjectId, &'static str, Option<String>)> {
    faces(p)
        .into_iter()
        .map(|f| {
            (
                f.holder.id(),
                f.face,
                effective(p, f.holder, Some(f.face)).0,
            )
        })
        .collect()
}

pub(crate) fn restore(ws: &Workspace, doc: &str) -> Result<Inverse, CommandError> {
    let p = &ws.doc(doc)?.project;
    Ok(Inverse::new(
        MaterialRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            materials: p.materials.clone(),
            finishes: p.finishes.clone(),
        },
    ))
}

// --- material.restore ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub materials: Vec<ProjectMaterial>,
    pub finishes: Finishes,
}

/// `material.restore` : remet matériaux et finitions (annulation des commandes de matériaux).
pub struct MaterialRestore;
impl CommandInfo for MaterialRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "material.restore";
    const SUMMARY_KEY: &'static str = "material-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for MaterialRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let inverse = restore(ws, &input.doc)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        p.materials = input.materials;
        p.finishes = input.finishes;
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- material.list ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Famille retenue ; absente : toutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub materials: Vec<MaterialInfo>,
    /// Familles présentes, avec leur nom dans la langue du projet.
    pub families: Vec<Family>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Family {
    pub family: String,
    pub name: String,
}

pub struct MaterialList;
impl CommandInfo for MaterialList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "material.list";
    const SUMMARY_KEY: &'static str = "material-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for MaterialList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let all = all(p);
        let lang = lang(p);
        let mut families: Vec<Family> = Vec::new();
        for m in &all {
            if !families.iter().any(|f| f.family == m.family) {
                let key = format!("material-family-{}", m.family);
                let name = if crate::i18n::has_key(&lang, &key) || crate::i18n::has_key("fr", &key)
                {
                    crate::i18n::translate(&lang, &key, &serde_json::Map::new())
                } else {
                    m.family.clone()
                };
                families.push(Family {
                    family: m.family.clone(),
                    name,
                });
            }
        }
        let materials = all
            .into_iter()
            .filter(|m| input.family.as_ref().is_none_or(|f| *f == m.family))
            .collect();
        Ok(ListOutput {
            materials,
            families,
        })
    }
}

// --- material.create -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    pub name: String,
    /// Famille (`paint`, `tile`, `flooring`, `wood`…).
    pub family: String,
    /// Couleur de base, `#rrggbb`.
    pub color: String,
    /// Texture : identifiant d'une ressource du projet (`asset.add`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_asset: Option<String>,
    /// Texture : image PNG ou JPEG de l'hôte, ajoutée aux ressources du projet (S06.9/REQ-09) ;
    /// 4 096 × 4 096 px et 16 Mio au plus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_path: Option<String>,
    /// Texture déjà chargée dans le document, par son empreinte (rejeu de `texture_path`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob: Option<String>,
    /// Côté d'un motif de la texture, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_scale_mm: Option<f64>,
    /// Rugosité, de 0 (brillant) à 1 (mat) ; 0,9 par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roughness: Option<f64>,
    /// Hachure en coupe : `masonry`, `concrete`, `insulation` ou `wood`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hatch: Option<String>,
    /// Licence de la texture : obligatoire avec une texture (REQ-08).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<MaterialLicense>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CreateOutput {
    pub material_id: String,
    /// Ressource ajoutée pour la texture (`texture_path`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_asset: Option<String>,
}

/// Contrôle une image de texture (REQ-09, REQ-10) : PNG ou JPEG, taille et poids bornés ; rend
/// son type de média.
pub fn check_texture_image(bytes: &[u8], path: &str) -> Result<&'static str, CommandError> {
    let media = match plancraft_io::mesh::image_media_type(bytes) {
        Some(m @ ("image/png" | "image/jpeg")) => m,
        _ => {
            return Err(CommandError::new("unsupported_image")
                .param("path", path.to_owned())
                .at(path.to_owned()))
        }
    };
    let (w, h) = plancraft_io::underlay::image_size(bytes).map_err(|_| {
        CommandError::new("unsupported_image")
            .param("path", path.to_owned())
            .at(path.to_owned())
    })?;
    if w.max(h) > MAX_TEXTURE_SIDE || bytes.len() > MAX_TEXTURE_BYTES {
        return Err(CommandError::new("texture_too_large")
            .param("width", w)
            .param("height", h)
            .param("size", bytes.len() as u64)
            .at(path.to_owned()));
    }
    Ok(media)
}

pub struct MaterialCreate;
impl CommandInfo for MaterialCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "material.create";
    const SUMMARY_KEY: &'static str = "material-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "license_required",
        "asset_not_found",
        "texture_too_large",
        "unsupported_image",
        "image_too_many_pixels",
        "file_not_found",
        "io_error",
        "invalid_input",
    ];
}

fn valid_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

impl Mutation<Workspace> for MaterialCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        const N: &str = MaterialCreate::NAME;
        if input.name.trim().is_empty() {
            return Err(invalid(N, "/name", "nom vide"));
        }
        if input.family.trim().is_empty() {
            return Err(invalid(N, "/family", "famille vide"));
        }
        if !valid_color(&input.color) {
            return Err(invalid(N, "/color", "couleur #rrggbb attendue"));
        }
        let roughness = input.roughness.unwrap_or(0.9);
        if !(0.0..=1.0).contains(&roughness) {
            return Err(invalid(N, "/roughness", "entre 0 et 1"));
        }
        if input.texture_scale_mm.is_some_and(|s| s <= 0.0) {
            return Err(invalid(N, "/texture_scale_mm", "positif attendu"));
        }
        if let Some(h) = &input.hatch {
            if !HATCHES.contains(&h.as_str()) {
                return Err(invalid(N, "/hatch", "hachure inconnue"));
            }
        }
        let sources = [&input.texture_asset, &input.texture_path, &input.blob]
            .iter()
            .filter(|s| s.is_some())
            .count();
        if sources > 1 {
            return Err(invalid(N, "/texture_path", "single_texture_source"));
        }
        // Image de l'hôte ou ressource rejouée : contrôlée avant tout changement (REQ-10).
        let image = if let Some(path) = &input.texture_path {
            let bytes = ws
                .env()
                .read_file(path)
                .map_err(|e| e.into_command_error().at("/texture_path"))?;
            Some((
                check_texture_image(&bytes, "/texture_path")?,
                "/texture_path",
            ))
        } else if let Some(blob) = &input.blob {
            let bytes = ws
                .doc(&input.doc)?
                .assets
                .get(blob)
                .cloned()
                .ok_or_else(|| {
                    CommandError::new("asset_not_found")
                        .param("asset_id", blob.clone())
                        .at("/blob")
                })?;
            Some((check_texture_image(&bytes, "/blob")?, "/blob"))
        } else {
            None
        };
        let p = &ws.doc(&input.doc)?.project;
        if let Some(a) = &input.texture_asset {
            if !p.assets.contains_key(a) {
                return Err(CommandError::new("asset_not_found")
                    .param("asset_id", a.clone())
                    .at("/texture_asset"));
            }
        }
        // REQ-08 : une texture sans licence libre déclarée est refusée.
        let declared = input
            .license
            .as_ref()
            .filter(|l| !l.spdx.trim().is_empty() && !l.author.trim().is_empty());
        match declared {
            Some(l) if !license_allowed(l.spdx.trim()) => {
                return Err(CommandError::new("license_required")
                    .param("spdx", l.spdx.clone())
                    .at("/license/spdx"));
            }
            None if input.texture_asset.is_some() || image.is_some() => {
                return Err(CommandError::new("license_required").at("/license"));
            }
            _ => {}
        }
        let id = match input.material_id {
            Some(id) => id,
            None => format!("prj-{}", crate::describe::short_id(ws.new_id())),
        };
        if exists(&ws.doc(&input.doc)?.project, &id) {
            return Err(invalid(N, "/material_id", "identifiant déjà pris"));
        }
        let mut inverse = restore(ws, &input.doc)?;
        let mut added = None;
        let texture_asset = match image {
            Some((media, _)) => {
                let done = crate::file::AssetAdd.run(
                    crate::file::AddInput {
                        doc: input.doc.clone(),
                        path: input.texture_path.clone(),
                        base64: None,
                        blob: input.blob.clone(),
                        media_type: media.to_owned(),
                        name: input
                            .texture_path
                            .as_deref()
                            .and_then(|p| p.rsplit(['/', '\\']).next())
                            .map(str::to_owned),
                        keep_gps: false,
                    },
                    ws,
                )?;
                // Annulation : matériau retiré, puis la ressource ajoutée.
                inverse = Inverse::new(
                    crate::room::CommandSequence::NAME,
                    crate::room::SequenceInput {
                        doc: input.doc.clone(),
                        steps: vec![inverse, done.inverse],
                    },
                );
                added = Some(done.output.asset_id.clone());
                Some(done.output.asset_id)
            }
            None => input.texture_asset,
        };
        ws.doc_mut(&input.doc)?
            .project
            .materials
            .push(ProjectMaterial {
                id: id.clone(),
                name: input.name.trim().to_owned(),
                family: input.family.trim().to_owned(),
                color: input.color.to_ascii_lowercase(),
                texture_asset,
                texture_scale_mm: input.texture_scale_mm,
                roughness,
                hatch: input.hatch,
                license: declared.cloned(),
            });
        Ok(Done {
            output: CreateOutput {
                material_id: id,
                texture_asset: added,
            },
            inverse,
        })
    }

    /// Rejeu déterministe (S26.4) : l'identifiant créé est enregistré dans l'historique.
    /// L'historique garde l'identifiant et l'empreinte de l'image (`blob`) au lieu du chemin :
    /// rejeu sans relire le fichier d'origine (S01.3).
    fn recorded_input(
        &self,
        input: &serde_json::Value,
        output: &CreateOutput,
    ) -> serde_json::Value {
        let mut v = input.clone();
        if let Some(obj) = v.as_object_mut() {
            obj.insert("material_id".into(), output.material_id.clone().into());
            if let Some(a) = &output.texture_asset {
                obj.remove("texture_path");
                obj.insert("blob".into(), a.clone().into());
            }
        }
        v
    }
}

// --- material.apply --------------------------------------------------------------------------

/// Sorte de cible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    Face,
    Object,
    Room,
    Level,
    Project,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub kind: TargetKind,
    /// Objet (face, objet), pièce ou niveau ; sans objet pour le projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<ProjectId>,
    /// Face : `left`/`right` (mur), `floor`/`ceiling` (pièce), `top`/`bottom` (plancher).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplyInput {
    /// Document visé.
    pub doc: String,
    /// Matériau (bibliothèque ou projet) ; `null` retire l'affectation de la cible.
    pub material_id: Option<String>,
    pub target: Target,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ApplyOutput {
    /// Nombre de faces dont le matériau effectif a changé.
    pub faces_changed: usize,
}

pub struct MaterialApply;
impl CommandInfo for MaterialApply {
    type Input = ApplyInput;
    type Output = ApplyOutput;
    const NAME: &'static str = "material.apply";
    const SUMMARY_KEY: &'static str = "material-apply-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "material_not_found",
        "target_not_found",
        "invalid_input",
    ];
}

/// Vérifie la cible ; rend l'identifiant visé.
fn check_target(p: &Project, t: &Target) -> Result<Option<ProjectId>, CommandError> {
    const N: &str = MaterialApply::NAME;
    if t.kind == TargetKind::Project {
        return Ok(None);
    }
    let id =
        t.id.ok_or_else(|| invalid(N, "/target/id", "identifiant attendu"))?;
    let missing = || target_not_found(id.to_string(), "/target/id");
    match t.kind {
        TargetKind::Face => {
            let h = holder(p, id).ok_or_else(missing)?;
            let face = t
                .face
                .as_deref()
                .ok_or_else(|| invalid(N, "/target/face", "face attendue"))?;
            if !h.faces().contains(&face) {
                return Err(target_not_found(format!("{id}/{face}"), "/target/face"));
            }
        }
        TargetKind::Object => {
            holder(p, id).ok_or_else(missing)?;
        }
        TargetKind::Room => {
            if !p.levels.iter().any(|l| l.rooms.iter().any(|r| r.id == id)) {
                return Err(missing());
            }
        }
        TargetKind::Level => {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(missing());
            }
        }
        TargetKind::Project => {}
    }
    if t.face.is_some() && t.kind != TargetKind::Face {
        return Err(invalid(
            N,
            "/target/face",
            "face seulement pour une cible face",
        ));
    }
    Ok(Some(id))
}

fn set<K: Ord>(map: &mut BTreeMap<K, String>, key: K, m: Option<String>) {
    match m {
        Some(m) => {
            map.insert(key, m);
        }
        None => {
            map.remove(&key);
        }
    }
}

impl Mutation<Workspace> for MaterialApply {
    fn run(
        &self,
        input: ApplyInput,
        ws: &mut Workspace,
    ) -> Result<Done<ApplyOutput>, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(m) = &input.material_id {
            if !exists(p, m) {
                return Err(material_not_found(m, "/material_id"));
            }
        }
        let id = check_target(p, &input.target)?;
        let before = snapshot(p);
        let inverse = restore(ws, &input.doc)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let f = &mut p.finishes;
        let m = input.material_id;
        match (input.target.kind, id) {
            (TargetKind::Project, _) => f.project = m,
            (TargetKind::Level, Some(id)) => set(&mut f.levels, id, m),
            (TargetKind::Room, Some(id)) => set(&mut f.rooms, id, m),
            (TargetKind::Object, Some(id)) => set(&mut f.objects, id, m),
            (TargetKind::Face, Some(id)) => {
                let face = input.target.face.unwrap_or_default();
                let fs = f.faces.entry(id).or_default();
                set(fs, face, m);
                if fs.is_empty() {
                    f.faces.remove(&id);
                }
            }
            _ => {}
        }
        let after = snapshot(p);
        let mut faces_changed = before
            .iter()
            .zip(&after)
            .filter(|(a, b)| a.2 != b.2)
            .count();
        // Objet sans face nommée (ouverture, escalier…) : il compte pour une.
        if faces_changed == 0 && input.target.kind == TargetKind::Object {
            faces_changed = usize::from(
                id.and_then(|id| holder(p, id))
                    .is_some_and(|h| h.faces().is_empty()),
            );
        }
        Ok(Done {
            output: ApplyOutput { faces_changed },
            inverse,
        })
    }
}

// --- material.pick ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PickInput {
    /// Document visé.
    pub doc: String,
    pub object_id: ProjectId,
    /// Face nommée ; absente : l'objet entier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct PickOutput {
    /// Matériau effectif ; `null` si aucun n'est connu.
    pub material_id: Option<String>,
    pub source: Source,
    /// Motifs des faces texturées de l'objet, avec leur placement (`material.texture.set`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub textures: Vec<FaceTexture>,
}

pub struct MaterialPick;
impl CommandInfo for MaterialPick {
    type Input = PickInput;
    type Output = PickOutput;
    const NAME: &'static str = "material.pick";
    const SUMMARY_KEY: &'static str = "material-pick-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "object_not_found", "invalid_input"];
}
impl Query<Workspace> for MaterialPick {
    fn run(&self, input: PickInput, ws: &Workspace) -> Result<PickOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let h = textured(p, input.object_id).ok_or_else(|| {
            CommandError::new("object_not_found")
                .param("object_id", input.object_id.to_string())
                .at("/object_id")
        })?;
        if let Some(face) = &input.face {
            if !h.faces().contains(&face.as_str()) {
                return Err(invalid(
                    MaterialPick::NAME,
                    "/face",
                    "face inconnue pour cet objet",
                ));
            }
        }
        let (material_id, source) = match zone_material(p, input.object_id) {
            Some(m) => (Some(m), Source::Object),
            None => effective(p, h, input.face.as_deref()),
        };
        Ok(PickOutput {
            material_id,
            source,
            textures: face_textures(p, h, input.face.as_deref()),
        })
    }
}

// --- material.areas --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AreasInput {
    /// Document visé.
    pub doc: String,
    /// Niveau retenu ; absent : tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct MaterialArea {
    pub material_id: String,
    /// Surface couverte, en m², arrondie au centième.
    pub area_m2: f64,
    /// Nombre de faces couvertes.
    pub faces: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AreasOutput {
    pub materials: Vec<MaterialArea>,
}

/// Surfaces couvertes par matériau de finition (REQ-09), par ordre d'identifiant.
pub fn areas(p: &Project, level: Option<ProjectId>) -> Vec<MaterialArea> {
    let mut acc: BTreeMap<String, (f64, usize)> = BTreeMap::new();
    let roofs = roofs(p);
    for f in faces(p) {
        if level.is_some_and(|l| l != f.holder.level_id()) {
            continue;
        }
        if let Some(m) = finish(p, f.holder, f.face) {
            let e = acc.entry(m).or_default();
            e.0 += face_area(p, &f, &roofs);
            e.1 += 1;
        }
    }
    acc.into_iter()
        .map(|(material_id, (a, n))| MaterialArea {
            material_id,
            area_m2: (a * 100.0).round() / 100.0,
            faces: n,
        })
        .collect()
}

pub struct MaterialAreas;
impl CommandInfo for MaterialAreas {
    type Input = AreasInput;
    type Output = AreasOutput;
    const NAME: &'static str = "material.areas";
    const SUMMARY_KEY: &'static str = "material-areas-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}
impl Query<Workspace> for MaterialAreas {
    fn run(&self, input: AreasInput, ws: &Workspace) -> Result<AreasOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(l) = input.level_id {
            if !p.levels.iter().any(|x| x.id == l) {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", l.to_string())
                    .at("/level_id"));
            }
        }
        Ok(AreasOutput {
            materials: areas(p, input.level_id),
        })
    }
}

// --- material.texture.set ------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextureSetInput {
    /// Document visé.
    pub doc: String,
    /// Objet porteur de la face : mur, pièce, plancher, toiture ou zone de revêtement.
    pub object_id: ProjectId,
    /// Face : `left`/`right` (mur), `floor`/`ceiling` (pièce), `top`/`bottom` (plancher),
    /// `covering` (toiture, zone de revêtement).
    pub face: String,
    /// Côté du motif, en mm ; `null` : celui du matériau.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>")]
    pub scale_mm: Option<Option<f64>>,
    /// Rotation du motif, en degrés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Décalage du motif `[u, v]`, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_mm: Option<[f64; 2]>,
    /// Remet le placement par défaut avant d'appliquer les autres champs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reset: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TextureSetOutput {
    pub object_id: ProjectId,
    pub face: String,
    /// Placement effectif : côté du motif (celui du matériau s'il n'est pas réglé), rotation,
    /// décalage.
    pub texture: TextureOut,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TextureOut {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale_mm: Option<f64>,
    pub rotation_deg: f64,
    pub offset_mm: [f64; 2],
}

/// `material.texture.set` : échelle, rotation et décalage du motif sur une face (REQ-04 à
/// REQ-06).
pub struct MaterialTextureSet;
impl CommandInfo for MaterialTextureSet {
    type Input = TextureSetInput;
    type Output = TextureSetOutput;
    const NAME: &'static str = "material.texture.set";
    const SUMMARY_KEY: &'static str = "material-texture-set-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "object_not_found",
        "invalid_face",
        "invalid_input",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "object_id": "01a24f84-4c00-7000-8000-000000000003", "face": "left", "scale_mm": 600, "rotation_deg": 90}"#,
        output: r#"{"object_id": "01a24f84-4c00-7000-8000-000000000003", "face": "left", "texture": {"scale_mm": 600.0, "rotation_deg": 90.0, "offset_mm": [0.0, 0.0]}}"#,
    }];
}
impl Mutation<Workspace> for MaterialTextureSet {
    fn run(
        &self,
        input: TextureSetInput,
        ws: &mut Workspace,
    ) -> Result<Done<TextureSetOutput>, CommandError> {
        const N: &str = MaterialTextureSet::NAME;
        let p = &ws.doc(&input.doc)?.project;
        let h = textured(p, input.object_id).ok_or_else(|| {
            CommandError::new("object_not_found")
                .param("object_id", input.object_id.to_string())
                .at("/object_id")
        })?;
        let Some(face) = texture_faces(p, h)
            .iter()
            .find(|f| **f == input.face)
            .copied()
        else {
            return Err(CommandError::new("invalid_face")
                .param("face", input.face.clone())
                .at("/face"));
        };
        if let Some(Some(sc)) = input.scale_mm {
            if !(sc.is_finite() && sc > 0.0) {
                return Err(invalid(N, "/scale_mm", "positif attendu"));
            }
        }
        if input.rotation_deg.is_some_and(|r| !r.is_finite()) {
            return Err(invalid(N, "/rotation_deg", "finite_number"));
        }
        if input
            .offset_mm
            .is_some_and(|o| !(o[0].is_finite() && o[1].is_finite()))
        {
            return Err(invalid(N, "/offset_mm", "finite_numbers"));
        }
        let mut t = if input.reset {
            TextureTransform::default()
        } else {
            texture_transform(p, input.object_id, face)
        };
        if let Some(sc) = input.scale_mm {
            t.scale_mm = sc;
        }
        if let Some(r) = input.rotation_deg {
            t.rotation_deg = r.rem_euclid(360.0);
        }
        if let Some(o) = input.offset_mm {
            t.offset_mm = o;
        }
        let inverse = restore(ws, &input.doc)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        put_transform(p, input.object_id, face, t.clone());
        Ok(Done {
            output: TextureSetOutput {
                object_id: input.object_id,
                face: face.to_owned(),
                texture: TextureOut {
                    scale_mm: t.scale_mm,
                    rotation_deg: t.rotation_deg,
                    offset_mm: t.offset_mm,
                },
            },
            inverse,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(MaterialTextureSet)?;
    reg.register_mutation(MaterialRestore)?;
    reg.register_query(MaterialList)?;
    reg.register_mutation(MaterialCreate)?;
    reg.register_mutation(MaterialApply)?;
    reg.register_query(MaterialPick)?;
    reg.register_query(MaterialAreas)
}
