//! Objets de bibliothèque posés (S14.4) : `library.place`, `object.move`, `object.rotate`,
//! `object.resize`, `object.update`, `object.delete`, `object.restore`.
//!
//! Un objet posé appartient à un niveau ([`PlacedObject`]) : article du catalogue, centre de son
//! emprise, orientation, taille, hauteur au-dessus du sol. Un objet mural (applique, meuble
//! haut) s'accroche par son dos à la face de mur la plus proche, s'il en est assez près
//! (REQ-08) : il regarde vers la pièce et suit le mur quand il bouge ([`follow_walls`]). Un
//! objet suspendu prend la hauteur du plafond de sa pièce à son point. Les commandes `object.*`
//! visent les objets de bibliothèque ; les autres objets gardent leurs propres commandes.

use plancraft_geom::WallFrame;
use plancraft_model::{ElecAnchor, Level, PlacedObject, Project, ProjectId, WallType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::library::{self, item_not_found, Item, Mounting};
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry};

/// Accroche d'un objet mural (REQ-08) : son dos se colle à la face de mur la plus proche si elle
/// est à moins de cette distance, en mm (tolérance de saisie, comme les appareils électriques).
pub const SNAP_ATTACH_DISTANCE: f64 = crate::elec::SNAP_ATTACH_DISTANCE;

// --- Géométrie -------------------------------------------------------------------------------

/// Direction du devant (+y local) d'un objet tourné de `rotation_deg`.
pub fn front(rotation_deg: f64) -> [f64; 2] {
    let t = rotation_deg.to_radians();
    [-t.sin(), t.cos()]
}

/// Orientation (degrés dans `[0, 360)`) d'un objet dont le devant regarde vers `dir`.
pub fn rotation_of(dir: [f64; 2]) -> f64 {
    let a = (crate::elec::facing_deg(dir) - 90.0 + 360.0) % 360.0;
    // Au millième de degré : 90° exacts ne doivent pas devenir 89,999…
    (a * 1000.0).round() / 1000.0 % 360.0
}

/// Coin du repère local `q` (mm, +y = devant) dans le repère du niveau.
pub fn to_level(o: &PlacedObject, q: [f64; 2]) -> [f64; 2] {
    let up = front(o.rotation_deg);
    let right = [up[1], -up[0]];
    [
        o.point[0] + right[0] * q[0] + up[0] * q[1],
        o.point[1] + right[1] * q[0] + up[1] * q[1],
    ]
}

/// Emprise de l'objet en plan : ses quatre coins, dans le repère du niveau.
pub fn footprint(o: &PlacedObject) -> [[f64; 2]; 4] {
    let (w, d) = (o.size[0] / 2.0, o.size[1] / 2.0);
    [[-w, -d], [w, -d], [w, d], [-w, d]].map(|q| to_level(o, q))
}

pub(crate) fn facing(f: &WallFrame, side: plancraft_model::WallSide) -> [f64; 2] {
    match side {
        plancraft_model::WallSide::Left => f.n,
        plancraft_model::WallSide::Right => [-f.n[0], -f.n[1]],
    }
}

/// Centre et orientation d'un objet de profondeur `depth` adossé à la face `a`, d'après la
/// position actuelle du mur ; `None` si le mur a disparu.
pub(crate) fn on_face(
    level: &Level,
    types: &[WallType],
    a: &ElecAnchor,
    depth: f64,
) -> Option<([f64; 2], f64)> {
    let w = level.walls.iter().find(|w| w.id == a.wall_id)?;
    let f = WallFrame::of(w, types);
    let q = crate::elec::finished_point(w, &f, a.side, a.offset.clamp(0.0, w.length()));
    let dir = facing(&f, a.side);
    Some((
        [q[0] + dir[0] * depth / 2.0, q[1] + dir[1] * depth / 2.0],
        rotation_of(dir),
    ))
}

/// Remet sur la face finie les appareils électriques, les objets et les équipements de chauffage
/// adossés aux murs retenus par `keep`. Un élément dont le mur manque reste en place ; les meubles de cuisine aussi, car leur
/// plan de travail ne se recalcule que dans une commande.
pub(crate) fn follow_faces(
    level: &mut Level,
    types: &[WallType],
    keep: impl Fn(&plancraft_model::Wall) -> bool,
) {
    let kept: std::collections::HashSet<ProjectId> = level
        .walls
        .iter()
        .filter(|w| keep(w))
        .map(|w| w.id)
        .collect();
    let on = |a: &Option<ElecAnchor>| a.as_ref().filter(|a| kept.contains(&a.wall_id)).cloned();
    let mut devices = std::mem::take(&mut level.electrical_devices);
    for d in &mut devices {
        if let Some(q) = on(&d.wall).and_then(|a| crate::elec::anchored_point(level, types, &a)) {
            d.point = q;
        }
    }
    level.electrical_devices = devices;
    let mut objects = std::mem::take(&mut level.objects);
    for o in &mut objects {
        if let Some((c, _)) = on(&o.wall).and_then(|a| on_face(level, types, &a, o.size[1])) {
            o.point = c;
        }
    }
    level.objects = objects;
    let hvac: std::collections::BTreeSet<ProjectId> = level
        .hvac
        .iter()
        .filter(|e| on(&e.wall).is_some())
        .map(|e| e.id)
        .collect();
    crate::hvac::settle(level, types, Some(&hvac));
}

/// Projet lu d'un fichier : avant la face finie, la pose ignorait les doublages. Ce qui s'adosse à
/// un mur doublé revient devant la plaque.
pub(crate) fn pose_on_linings(p: &mut plancraft_model::Project) {
    let types = p.wall_types.clone();
    for level in &mut p.levels {
        follow_faces(level, &types, |w| !w.linings.is_empty());
    }
}

/// Accroche au mur d'un objet de centre voulu `point` (REQ-08) : au mur `wall_id` s'il est
/// donné, sinon à la face la plus proche si le dos de l'objet en est à moins de
/// [`SNAP_ATTACH_DISTANCE`]. Rend l'accroche, le centre et l'orientation.
pub fn attach(
    level: &Level,
    types: &[WallType],
    point: [f64; 2],
    depth: f64,
    wall_id: Option<ProjectId>,
) -> Option<(ElecAnchor, [f64; 2], f64)> {
    let (dist, a, _) = crate::elec::nearest_face(level, types, point, wall_id)?;
    if wall_id.is_none() && dist > depth / 2.0 + SNAP_ATTACH_DISTANCE {
        return None;
    }
    let (center, rotation) = on_face(level, types, &a, depth)?;
    Some((a, center, rotation))
}

/// Vrai pour un objet qui s'adosse au mur proche : objet mural, ou appareil sanitaire qui se
/// pose contre un mur (S09.1/REQ-04 : WC, lavabo, douche…).
pub fn backs_to_wall(item: &Item) -> bool {
    item.mounting == Mounting::Wall
        || crate::plumbing::fixture_of_item(&item.id).is_some_and(|f| f.against_wall)
}

/// Pose (ou repose) d'un objet à son centre `point` : accroche au mur d'un objet qui s'adosse
/// ([`backs_to_wall`]).
pub(crate) fn locate(
    level: &Level,
    types: &[WallType],
    item: &Item,
    o: &mut PlacedObject,
    point: [f64; 2],
    wall_id: Option<ProjectId>,
) -> Result<(), CommandError> {
    o.point = point;
    o.wall = None;
    if let Some(id) = wall_id {
        if !backs_to_wall(item) {
            return Err(invalid(LibraryPlace::NAME, "/wall_id"));
        }
        if !level.walls.iter().any(|w| w.id == id) {
            return Err(CommandError::new("wall_not_found")
                .param("wall_id", id.to_string())
                .at("/wall_id"));
        }
    }
    if backs_to_wall(item) {
        if let Some((a, c, r)) = attach(level, types, point, o.size[1], wall_id) {
            o.point = c;
            o.rotation_deg = r;
            o.wall = Some(a);
        }
    }
    Ok(())
}

/// Hauteur d'un objet suspendu : plafond de sa pièce à son point moins sa hauteur.
pub(crate) fn hanging(p: &Project, level: &Level, o: &PlacedObject) -> f64 {
    let flat = plancraft_model::clear_height(level, &p.levels);
    (crate::elec::ceiling_at(level, flat, o.point) - o.size[2]).max(0.0)
}

/// Fiche du catalogue d'un objet posé.
pub fn item_of(o: &PlacedObject) -> Option<&'static Item> {
    library::item(&o.item_id)
}

/// Suite de toute commande modifiante (REQ-08) : les objets accrochés aux murs qui ont bougé
/// suivent leur face ; ceux dont le mur a disparu restent en place, sans accroche. Rend, par
/// document, l'étape d'annulation qui remet les objets d'avant.
pub fn follow_walls(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let p = &mut doc.project;
        let old = before.docs.get(name).map(|d| &d.project);
        let types = p.wall_types.clone();
        let types_changed = old.is_none_or(|o| o.wall_types != p.wall_types);
        for level in p.levels.iter_mut() {
            if !level.objects.iter().any(|o| o.wall.is_some()) {
                continue;
            }
            let prev = old.and_then(|o| o.levels.iter().find(|l| l.id == level.id));
            if prev.is_some_and(|pl| !types_changed && pl.walls == level.walls) {
                continue;
            }
            let mut objects = level.objects.clone();
            for o in objects.iter_mut() {
                let Some(a) = &o.wall else { continue };
                match on_face(level, &types, a, o.size[1]) {
                    Some((c, r)) => {
                        o.point = c;
                        o.rotation_deg = r;
                    }
                    None => o.wall = None,
                }
            }
            if objects == level.objects {
                continue;
            }
            level.objects = objects;
            if let Some(prev) = prev {
                steps.push((
                    name.clone(),
                    Inverse::new(
                        ObjectRestore::NAME,
                        RestoreInput {
                            doc: name.clone(),
                            objects: prev
                                .objects
                                .iter()
                                .enumerate()
                                .map(|(i, o)| Located {
                                    level_id: prev.id,
                                    index: i as u64,
                                    object: o.clone(),
                                })
                                .collect(),
                            remove: Vec::new(),
                        },
                    ),
                ));
            }
        }
    }
    steps
}

// --- Recherche, annulation -------------------------------------------------------------------

pub(crate) fn object_not_found(id: ProjectId, at: String) -> CommandError {
    CommandError::new("object_not_found")
        .param("object_id", id.to_string())
        .at(at)
}

/// Niveau et rang de l'objet `id`.
pub fn find(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.objects.iter().position(|o| o.id == id).map(|oi| (li, oi)))
}

/// Objets désignés (niveau, rang), sans doublon ; `object_not_found` à `/<champ>/<i>`.
fn targets(
    p: &Project,
    ids: &[ProjectId],
    field: &str,
) -> Result<Vec<(usize, usize)>, CommandError> {
    let mut out = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        let at = find(p, *id).ok_or_else(|| object_not_found(*id, format!("/{field}/{i}")))?;
        if !out.contains(&at) {
            out.push(at);
        }
    }
    Ok(out)
}

/// Objet remis à sa place : niveau, rang, état.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Located {
    pub level_id: ProjectId,
    /// Rang dans les objets du niveau.
    pub index: u64,
    pub object: PlacedObject,
}

/// Annulation qui remet les objets `at` dans leur état actuel.
pub(crate) fn snapshot(doc: &str, p: &Project, at: &[(usize, usize)]) -> Inverse {
    Inverse::new(
        ObjectRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            objects: at
                .iter()
                .map(|&(li, oi)| Located {
                    level_id: p.levels[li].id,
                    index: oi as u64,
                    object: p.levels[li].objects[oi].clone(),
                })
                .collect(),
            remove: Vec::new(),
        },
    )
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CountOutput {
    /// Nombre d'objets changés.
    pub count: u64,
}

// --- library.place ---------------------------------------------------------------------------

/// Taille demandée : un facteur pour les trois axes, ou un facteur par axe.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Scale {
    Uniform(f64),
    Axes([f64; 3]),
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    pub doc: String,
    /// Article du catalogue (`library.list`).
    pub item_id: String,
    pub level_id: ProjectId,
    /// Centre de l'emprise en mm. Un objet mural près d'un mur s'y adosse (REQ-08).
    pub point: [f64; 2],
    /// Orientation en degrés, sens trigonométrique (0 : le devant regarde vers +y) ; ignorée
    /// pour un objet accroché, qui regarde vers la pièce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Facteur de taille par rapport au catalogue : un nombre, ou `[largeur, profondeur,
    /// hauteur]`. Refusé pour un objet de taille fixe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<Scale>,
    /// Hauteur du dessous de l'objet au-dessus du sol, en mm ; par défaut celle du catalogue
    /// (au plafond : plafond de la pièce moins la hauteur de l'objet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub elevation: Option<f64>,
    /// Mur auquel adosser un objet mural, quelle que soit la distance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Identifiant imposé (rejeu, annulation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PlaceOutput {
    pub object_id: ProjectId,
    /// Centre posé (sur le mur pour un objet accroché).
    pub point: [f64; 2],
    pub rotation_deg: f64,
    pub size: [f64; 3],
    pub elevation: f64,
    /// Mur auquel l'objet est adossé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
}

pub(crate) fn placed(o: &PlacedObject) -> PlaceOutput {
    PlaceOutput {
        object_id: o.id,
        point: o.point,
        rotation_deg: o.rotation_deg,
        size: o.size,
        elevation: o.elevation,
        wall_id: o.wall.as_ref().map(|a| a.wall_id),
    }
}

pub struct LibraryPlace;
impl CommandInfo for LibraryPlace {
    type Input = PlaceInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "library.place";
    const SUMMARY_KEY: &'static str = "library-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "item_not_found",
        "wall_not_found",
        "object_not_resizable",
        "invalid_input",
    ];
}

fn check_size(size: [f64; 3], at: &str, command: &str) -> Result<(), CommandError> {
    if size.iter().all(|s| s.is_finite() && *s > 0.0) {
        Ok(())
    } else {
        Err(invalid(command, at))
    }
}

impl Mutation<Workspace> for LibraryPlace {
    fn run(
        &self,
        input: PlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        let fresh = ws.new_id();
        let item = library::item(&input.item_id)
            .ok_or_else(|| item_not_found(&input.item_id, "/item_id"))?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        // Objet importé (S12.5) : seulement ceux de ce projet.
        if input.item_id.starts_with(crate::imported::PREFIX)
            && !p.imported_items.iter().any(|i| i.id == input.item_id)
        {
            return Err(item_not_found(&input.item_id, "/item_id"));
        }
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let id = input.object_id.unwrap_or(fresh);
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/object_id"));
        }
        let k = match input.scale {
            None => [1.0; 3],
            Some(_) if !item.resizable => {
                return Err(CommandError::new("object_not_resizable")
                    .param("item_id", item.id.clone())
                    .at("/scale"))
            }
            Some(Scale::Uniform(s)) => [s; 3],
            Some(Scale::Axes(a)) => a,
        };
        let size = [
            item.size[0] * k[0],
            item.size[1] * k[1],
            item.size[2] * k[2],
        ];
        check_size(size, "/scale", Self::NAME)?;
        let level = &p.levels[li];
        let mut o = PlacedObject {
            id,
            item_id: item.id.clone(),
            point: input.point,
            elevation: 0.0,
            rotation_deg: input.rotation_deg.unwrap_or(0.0).rem_euclid(360.0),
            size,
            wall: None,
        };
        locate(
            level,
            &p.wall_types,
            item,
            &mut o,
            input.point,
            input.wall_id,
        )?;
        o.elevation = match (input.elevation, item.mounting) {
            (Some(e), _) => e,
            (None, Mounting::Ceiling) => hanging(p, level, &o),
            (None, _) => item.elevation,
        };
        let output = placed(&o);
        p.levels[li].objects.push(o);
        Ok(Done {
            output,
            inverse: Inverse::new(
                ObjectRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    objects: Vec::new(),
                    remove: vec![id],
                },
            ),
        })
    }

    fn recorded_input(&self, input: &Value, output: &PlaceOutput) -> Value {
        let mut v = input.clone();
        v["object_id"] = Value::String(output.object_id.to_string());
        v
    }
}

// --- object.move -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveInput {
    pub doc: String,
    /// Objets de bibliothèque à déplacer (sur un ou plusieurs niveaux).
    pub object_ids: Vec<ProjectId>,
    /// Déplacement en plan, en mm.
    pub dx: f64,
    pub dy: f64,
    /// Déplacement vertical en mm (hauteur au-dessus du sol, jamais négative).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dz: Option<f64>,
}

pub struct ObjectMove;
impl CommandInfo for ObjectMove {
    type Input = MoveInput;
    type Output = CountOutput;
    const NAME: &'static str = "object.move";
    const SUMMARY_KEY: &'static str = "object-move-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "object_not_found"];
}

impl Mutation<Workspace> for ObjectMove {
    fn run(&self, input: MoveInput, ws: &mut Workspace) -> Result<Done<CountOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let at = targets(p, &input.object_ids, "object_ids")?;
        let inverse = snapshot(&input.doc, p, &at);
        let types = p.wall_types.clone();
        for &(li, oi) in &at {
            let mut o = p.levels[li].objects[oi].clone();
            let target = [o.point[0] + input.dx, o.point[1] + input.dy];
            o.elevation = (o.elevation + input.dz.unwrap_or(0.0)).max(0.0);
            match item_of(&o) {
                // Un objet mural se ré-adosse au mur le plus proche de sa nouvelle place.
                Some(item) if backs_to_wall(item) => {
                    locate(&p.levels[li], &types, item, &mut o, target, None)?;
                }
                _ => o.point = target,
            }
            p.levels[li].objects[oi] = o;
        }
        Ok(Done {
            output: CountOutput {
                count: at.len() as u64,
            },
            inverse,
        })
    }
}

// --- object.rotate ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RotateInput {
    pub doc: String,
    pub object_ids: Vec<ProjectId>,
    /// Angle en degrés, sens trigonométrique.
    pub angle_deg: f64,
    /// Centre de rotation en mm ; par défaut chaque objet tourne sur lui-même. Un objet
    /// accroché qui tourne se décroche du mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<[f64; 2]>,
}

pub struct ObjectRotate;
impl CommandInfo for ObjectRotate {
    type Input = RotateInput;
    type Output = CountOutput;
    const NAME: &'static str = "object.rotate";
    const SUMMARY_KEY: &'static str = "object-rotate-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "object_not_found"];
}

impl Mutation<Workspace> for ObjectRotate {
    fn run(
        &self,
        input: RotateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CountOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let at = targets(p, &input.object_ids, "object_ids")?;
        let inverse = snapshot(&input.doc, p, &at);
        let (s, c) = input.angle_deg.to_radians().sin_cos();
        for &(li, oi) in &at {
            let o = &mut p.levels[li].objects[oi];
            if let Some(k) = input.center {
                let (x, y) = (o.point[0] - k[0], o.point[1] - k[1]);
                o.point = [k[0] + x * c - y * s, k[1] + x * s + y * c];
            }
            o.rotation_deg =
                ((o.rotation_deg + input.angle_deg).rem_euclid(360.0) * 1e6).round() / 1e6 % 360.0;
            if input.angle_deg.rem_euclid(360.0) != 0.0 {
                o.wall = None;
            }
        }
        Ok(Done {
            output: CountOutput {
                count: at.len() as u64,
            },
            inverse,
        })
    }
}

// --- object.resize ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResizeInput {
    pub doc: String,
    pub object_id: ProjectId,
    /// Nouvelle taille en mm : largeur, profondeur, hauteur. Un objet adossé garde son dos
    /// contre le mur.
    pub size_mm: [f64; 3],
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ObjectOutput {
    pub object_id: ProjectId,
}

pub struct ObjectResize;
impl CommandInfo for ObjectResize {
    type Input = ResizeInput;
    type Output = ObjectOutput;
    const NAME: &'static str = "object.resize";
    const SUMMARY_KEY: &'static str = "object-resize-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "object_not_found", "object_not_resizable"];
}

/// Nouvelle taille d'un objet : refus pour un objet de taille fixe ; un objet adossé garde son
/// dos contre le mur.
pub(crate) fn resize(
    level: &Level,
    types: &[WallType],
    o: &mut PlacedObject,
    size: [f64; 3],
    at: &str,
    command: &str,
) -> Result<(), CommandError> {
    check_size(size, at, command)?;
    if item_of(o).is_some_and(|i| !i.resizable) && size != o.size {
        return Err(CommandError::new("object_not_resizable")
            .param("item_id", o.item_id.clone())
            .at(at));
    }
    o.size = size;
    if let Some((c, r)) = o
        .wall
        .as_ref()
        .and_then(|a| on_face(level, types, a, size[1]))
    {
        o.point = c;
        o.rotation_deg = r;
    }
    Ok(())
}

impl Mutation<Workspace> for ObjectResize {
    fn run(
        &self,
        input: ResizeInput,
        ws: &mut Workspace,
    ) -> Result<Done<ObjectOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, oi) = find(p, input.object_id)
            .ok_or_else(|| object_not_found(input.object_id, "/object_id".into()))?;
        let inverse = snapshot(&input.doc, p, &[(li, oi)]);
        let mut o = p.levels[li].objects[oi].clone();
        resize(
            &p.levels[li],
            &p.wall_types,
            &mut o,
            input.size_mm,
            "/size_mm",
            Self::NAME,
        )?;
        p.levels[li].objects[oi] = o;
        Ok(Done {
            output: ObjectOutput {
                object_id: input.object_id,
            },
            inverse,
        })
    }
}

// --- object.update ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    pub doc: String,
    pub object_id: ProjectId,
    /// Centre de l'emprise en mm (un objet mural se ré-adosse au mur le plus proche).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    /// Orientation en degrés ; un objet accroché qui tourne se décroche du mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Hauteur du dessous de l'objet au-dessus du sol, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub elevation: Option<f64>,
    /// Largeur en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: Option<f64>,
    /// Profondeur en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth: Option<f64>,
    /// Hauteur en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: Option<f64>,
}

pub struct ObjectUpdate;
impl CommandInfo for ObjectUpdate {
    type Input = UpdateInput;
    type Output = ObjectOutput;
    const NAME: &'static str = "object.update";
    const SUMMARY_KEY: &'static str = "object-update-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "object_not_found", "object_not_resizable"];
}

impl Mutation<Workspace> for ObjectUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ObjectOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, oi) = find(p, input.object_id)
            .ok_or_else(|| object_not_found(input.object_id, "/object_id".into()))?;
        let inverse = snapshot(&input.doc, p, &[(li, oi)]);
        let types = p.wall_types.clone();
        let level = &p.levels[li];
        let mut o = level.objects[oi].clone();
        if let Some(e) = input.elevation {
            o.elevation = e;
        }
        if let Some(r) = input.rotation_deg {
            if (r - o.rotation_deg).rem_euclid(360.0) != 0.0 {
                o.rotation_deg = r.rem_euclid(360.0);
                o.wall = None;
            }
        }
        let size = [
            input.width.unwrap_or(o.size[0]),
            input.depth.unwrap_or(o.size[1]),
            input.height.unwrap_or(o.size[2]),
        ];
        resize(level, &types, &mut o, size, "/width", Self::NAME)?;
        if let Some(point) = input.point {
            match item_of(&o) {
                Some(item) if backs_to_wall(item) => {
                    locate(level, &types, item, &mut o, point, None)?;
                }
                _ => o.point = point,
            }
        }
        p.levels[li].objects[oi] = o;
        Ok(Done {
            output: ObjectOutput {
                object_id: input.object_id,
            },
            inverse,
        })
    }
}

// --- object.delete ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    pub doc: String,
    pub object_ids: Vec<ProjectId>,
}

pub struct ObjectDelete;
impl CommandInfo for ObjectDelete {
    type Input = DeleteInput;
    type Output = CountOutput;
    const NAME: &'static str = "object.delete";
    const SUMMARY_KEY: &'static str = "object-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "object_not_found"];
}

impl Mutation<Workspace> for ObjectDelete {
    fn run(
        &self,
        input: DeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<CountOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut at = targets(p, &input.object_ids, "object_ids")?;
        at.sort();
        let inverse = snapshot(&input.doc, p, &at);
        for &(li, oi) in at.iter().rev() {
            p.levels[li].objects.remove(oi);
        }
        Ok(Done {
            output: CountOutput {
                count: at.len() as u64,
            },
            inverse,
        })
    }
}

// --- object.restore --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    pub doc: String,
    /// Objets remis (remplacés s'ils existent, recréés sinon) à leur rang.
    #[serde(default)]
    pub objects: Vec<Located>,
    /// Objets retirés.
    #[serde(default)]
    pub remove: Vec<ProjectId>,
}

/// Annulation des commandes `object.*` et de `library.place`.
pub struct ObjectRestore;
impl CommandInfo for ObjectRestore {
    type Input = RestoreInput;
    type Output = CountOutput;
    const NAME: &'static str = "object.restore";
    const SUMMARY_KEY: &'static str = "object-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for ObjectRestore {
    fn run(
        &self,
        input: RestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<CountOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        for (i, x) in input.objects.iter().enumerate() {
            if !p.levels.iter().any(|l| l.id == x.level_id) {
                return Err(level_not_found(x.level_id).at(format!("/objects/{i}/level_id")));
            }
        }
        // Annulation de l'annulation : l'état actuel de tout ce qui change.
        let touched: Vec<ProjectId> = input
            .remove
            .iter()
            .copied()
            .chain(input.objects.iter().map(|x| x.object.id))
            .collect();
        let mut current: Vec<(usize, usize)> =
            touched.iter().filter_map(|id| find(p, *id)).collect();
        current.sort();
        current.dedup();
        let back = Inverse::new(
            ObjectRestore::NAME,
            RestoreInput {
                doc: input.doc.clone(),
                objects: current
                    .iter()
                    .map(|&(li, oi)| Located {
                        level_id: p.levels[li].id,
                        index: oi as u64,
                        object: p.levels[li].objects[oi].clone(),
                    })
                    .collect(),
                remove: input
                    .objects
                    .iter()
                    .map(|x| x.object.id)
                    .filter(|id| find(p, *id).is_none())
                    .collect(),
            },
        );
        for level in p.levels.iter_mut() {
            level.objects.retain(|o| !touched.contains(&o.id));
        }
        let mut objects = input.objects.clone();
        objects.sort_by_key(|x| x.index);
        for x in objects {
            let level = p
                .levels
                .iter_mut()
                .find(|l| l.id == x.level_id)
                .expect("niveau contrôlé");
            let i = (x.index as usize).min(level.objects.len());
            level.objects.insert(i, x.object);
        }
        Ok(Done {
            output: CountOutput {
                count: touched.len() as u64,
            },
            inverse: back,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(LibraryPlace)?;
    reg.register_mutation(ObjectMove)?;
    reg.register_mutation(ObjectRotate)?;
    reg.register_mutation(ObjectResize)?;
    reg.register_mutation(ObjectUpdate)?;
    reg.register_mutation(ObjectDelete)?;
    reg.register_mutation(ObjectRestore)?;
    Ok(())
}
