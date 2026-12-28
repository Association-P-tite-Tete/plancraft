//! Lecture d'état pour l'IA (S02.4) : `project.describe` et `object.get`.
//!
//! La description est compacte (les agents ont une fenêtre de contexte limitée) : projet,
//! niveaux, puis un objet par ligne avec son identifiant, son identifiant court, sa catégorie, son
//! niveau, son emprise et ses propriétés principales. Les objets imbriqués (ouvertures et
//! doublages d'un mur) sont des objets à part ; les contours détaillés ne sont donnés que par
//! `object.get`. Longueurs en millimètres, surfaces en mm² (INV-8).

use std::collections::{HashMap, HashSet};

use plancraft_geom::slabs::{area, ring_region};
use plancraft_model::{
    LayerCategory, Level, Project, ProjectId, RoofEdgeKind, RoofShape, RoomState, WallCategory,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::project::Workspace;
use crate::wall::invalid;
use crate::{CommandError, CommandInfo, Query, Registry};

/// Emprise `[xmin, ymin, xmax, ymax]` en mm.
pub type BBox = [f64; 4];

/// Nombre d'objets par page par défaut.
pub const DEFAULT_LIMIT: usize = 500;

/// Catégories d'objets décrites, dans l'ordre de la description.
pub const CATEGORIES: &[&str] = &[
    "wall",
    "partition",
    "lining",
    "door",
    "window",
    "opening",
    "niche",
    "room",
    "slab",
    "slab_opening",
    "stair",
    "electrical",
    "pipe",
    "roof",
    "cabinet",
    "worktop",
    "appliance",
    "hvac",
];

/// Identifiant court : 6 derniers chiffres hexadécimaux (repères des rendus, REQ-08).
pub fn short_id(id: ProjectId) -> String {
    let s = id.simple().to_string();
    s[s.len() - 6..].to_owned()
}

/// Objet du projet, à plat.
#[derive(Debug, Clone)]
pub struct ObjectRef {
    pub id: ProjectId,
    pub category: &'static str,
    pub level_id: ProjectId,
    /// Emprise approchée en plan.
    pub bbox: BBox,
    /// Propriétés principales (description compacte).
    pub summary: Map<String, Value>,
    /// Toutes les propriétés (`object.get`).
    pub full: Value,
}

pub(crate) fn bbox_of<'a>(points: impl IntoIterator<Item = &'a [f64; 2]>, pad: f64) -> BBox {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for q in points {
        b = [
            b[0].min(q[0]),
            b[1].min(q[1]),
            b[2].max(q[0]),
            b[3].max(q[1]),
        ];
    }
    if b[0].is_finite() {
        [b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad]
    } else {
        [0.0; 4]
    }
}

/// Propriétés sérialisées sans les clés données (objets imbriqués, contours).
fn without(v: Value, keys: &[&str]) -> Value {
    match v {
        Value::Object(mut m) => {
            for k in keys {
                m.remove(*k);
            }
            Value::Object(m)
        }
        v => v,
    }
}

pub(crate) fn props(v: &Value, keys: &[&str]) -> Map<String, Value> {
    keys.iter()
        .filter_map(|k| v.get(*k).map(|x| ((*k).to_owned(), x.clone())))
        .collect()
}

/// Tous les objets d'un niveau, dans l'ordre : murs (et leurs doublages et baies), pièces,
/// planchers, trémies, escaliers, appareils électriques.
pub fn level_objects(p: &Project, level: &Level) -> Vec<ObjectRef> {
    let mut out = Vec::new();
    let mut nested = Vec::new();
    for w in &level.walls {
        let full = serde_json::to_value(w).unwrap_or_default();
        let category = match w.category {
            WallCategory::Partition => "partition",
            _ => "wall",
        };
        let mut summary = props(
            &full,
            &["start", "end", "thickness", "height", "walltype_id"],
        );
        summary.insert(
            "length".into(),
            json!((w.end[0] - w.start[0]).hypot(w.end[1] - w.start[1])),
        );
        if !w.openings.is_empty() {
            summary.insert(
                "opening_ids".into(),
                json!(w.openings.iter().map(|o| o.id).collect::<Vec<_>>()),
            );
        }
        let wb = bbox_of([&w.start, &w.end], w.thickness / 2.0);
        out.push(ObjectRef {
            id: w.id,
            category,
            level_id: level.id,
            bbox: wb,
            summary,
            full: without(full, &["openings", "linings"]),
        });
        let len = (w.end[0] - w.start[0])
            .hypot(w.end[1] - w.start[1])
            .max(1e-9);
        let dir = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
        let at = |d: f64| [w.start[0] + dir[0] * d, w.start[1] + dir[1] * d];
        for l in &w.linings {
            let full = serde_json::to_value(l).unwrap_or_default();
            let mut summary = props(
                &full,
                &["side", "from", "to", "mode", "insulation", "board"],
            );
            summary.insert("wall_id".into(), json!(w.id));
            let mut full = full;
            full["wall_id"] = json!(w.id);
            nested.push(ObjectRef {
                id: l.id,
                category: "lining",
                level_id: level.id,
                bbox: wb,
                summary,
                full,
            });
        }
        for o in &w.openings {
            let full = serde_json::to_value(o).unwrap_or_default();
            let mut summary = props(&full, &["kind", "offset", "width", "height", "sill"]);
            summary.insert("wall_id".into(), json!(w.id));
            let mut full = full;
            full["wall_id"] = json!(w.id);
            nested.push(ObjectRef {
                id: o.id,
                category: if o.kind.is_window() {
                    "window"
                } else if o.kind.is_free() {
                    "opening"
                } else {
                    "door"
                },
                level_id: level.id,
                bbox: bbox_of([&at(o.offset), &at(o.offset + o.width)], w.thickness / 2.0),
                summary,
                full,
            });
        }
        // Niches (S03.6).
        for n in &w.niches {
            let full = serde_json::to_value(n).unwrap_or_default();
            let mut summary = props(
                &full,
                &["side", "offset", "width", "height", "sill", "depth"],
            );
            summary.insert("wall_id".into(), json!(w.id));
            let mut full = full;
            full["wall_id"] = json!(w.id);
            nested.push(ObjectRef {
                id: n.id,
                category: "niche",
                level_id: level.id,
                bbox: bbox_of([&at(n.offset), &at(n.offset + n.width)], w.thickness / 2.0),
                summary,
                full,
            });
        }
    }
    out.extend(nested);
    for r in &level.rooms {
        let full = serde_json::to_value(r).unwrap_or_default();
        let mut summary = props(&full, &["name", "usage", "state"]);
        summary.insert("area_mm2".into(), json!(room_area(r)));
        out.push(ObjectRef {
            id: r.id,
            category: "room",
            level_id: level.id,
            bbox: bbox_of(r.polygon.iter().flatten(), 0.0),
            summary,
            full,
        });
    }
    for s in &level.slabs {
        let full = serde_json::to_value(s).unwrap_or_default();
        let mut summary = props(&full, &["basis", "floortype_id", "offset"]);
        summary.insert(
            "thickness".into(),
            json!(s.thickness(level, &p.floor_types)),
        );
        summary.insert("area_mm2".into(), json!(area(&s.polygon)));
        out.push(ObjectRef {
            id: s.id,
            category: "slab",
            level_id: level.id,
            bbox: bbox_of(s.polygon.iter().flatten(), 0.0),
            summary,
            full,
        });
    }
    for o in &level.slab_openings {
        let full = serde_json::to_value(o).unwrap_or_default();
        let mut summary = props(&full, &["usage", "guard"]);
        summary.insert("area_mm2".into(), json!(area(&ring_region(&o.polygon))));
        out.push(ObjectRef {
            id: o.id,
            category: "slab_opening",
            level_id: level.id,
            bbox: bbox_of(&o.polygon, 0.0),
            summary,
            full,
        });
    }
    for s in &level.stairs {
        let full = serde_json::to_value(s).unwrap_or_default();
        let mut summary = props(&full, &["to_level_id", "shape", "width"]);
        let c = crate::stair::compute(p, level, s).ok();
        if let Some(c) = &c {
            summary.insert("risers".into(), json!(c.risers));
            summary.insert("riser_height".into(), json!(c.riser_height));
            summary.insert("going".into(), json!(c.going));
        }
        out.push(ObjectRef {
            id: s.id,
            category: "stair",
            level_id: level.id,
            bbox: c.as_ref().map_or_else(
                || bbox_of([&s.origin], 0.0),
                |c| bbox_of(&c.layout.footprint, 0.0),
            ),
            summary,
            full,
        });
    }
    // Appareils électriques (S08.1).
    for d in &level.electrical_devices {
        let full = serde_json::to_value(d).unwrap_or_default();
        let mut summary = props(&full, &["kind", "height", "quantity"]);
        if let Some(r) = crate::elec::room_of(level, &p.wall_types, d) {
            summary.insert("room_id".into(), json!(r));
        }
        out.push(ObjectRef {
            id: d.id,
            category: "electrical",
            level_id: level.id,
            bbox: bbox_of([&d.point], 150.0),
            summary,
            full,
        });
    }
    // Tronçons de plomberie (S09.2) : réseau, diamètre, longueur (raccordements, pentes et
    // traversées : `plumb.pipe.list`).
    for x in &level.pipes {
        let full = serde_json::to_value(x).unwrap_or_default();
        let summary = props(&full, &["network", "diameter_mm"]);
        let plan: Vec<[f64; 2]> = x.points.iter().map(|q| [q[0], q[1]]).collect();
        out.push(ObjectRef {
            id: x.id,
            category: "pipe",
            level_id: level.id,
            bbox: bbox_of(&plan, 20.0),
            summary,
            full,
        });
    }
    // Toitures (S15.4, S15.1) : forme, pente, débords ; emprise des pans (pans, faîtage et pignons :
    // `roof.list`).
    for r in &level.roofs {
        let mut full = serde_json::to_value(r).unwrap_or_default();
        // Sens de la pente d'un toit d'annexe ; aucun si son côté haut est choisi à la main.
        let by_hand = r.edges.iter().any(|e| e.kind == RoofEdgeKind::Eave);
        if r.shape == RoofShape::Shed && !r.rooms.is_empty() && !by_hand {
            full["fall"] = json!(r.fall);
        }
        let summary = props(
            &full,
            &["shape", "pitch_deg", "eave_overhang", "verge_overhang"],
        );
        let outline: Vec<[f64; 2]> = plancraft_geom::roof::compute(p, level, r)
            .map(|g| g.surface.iter().flat_map(|f| f.plan()).collect())
            .unwrap_or_default();
        out.push(ObjectRef {
            id: r.id,
            category: "roof",
            level_id: level.id,
            bbox: bbox_of(&outline, 0.0),
            summary,
            full,
        });
    }
    // Meubles de cuisine (S10.1) : type, largeur, hauteur, profondeur.
    for c in &level.cabinets {
        let mut full = serde_json::to_value(c).unwrap_or_default();
        // Nom du champ de `kitchen.cabinet.update`.
        full["width_mm"] = json!(c.width);
        let summary = props(&full, &["kind", "width", "height", "depth", "elevation"]);
        out.push(ObjectRef {
            id: c.id,
            category: "cabinet",
            level_id: level.id,
            bbox: bbox_of(&crate::kitchen::footprint(c), 0.0),
            summary,
            full,
        });
    }
    // Plans de travail (S10.2) : épaisseur, matériau, nombre de meubles couverts.
    for w in &level.worktops {
        let mut full = serde_json::to_value(w).unwrap_or_default();
        // Noms des champs de `kitchen.worktop.update`.
        full["thickness_mm"] = json!(w.thickness);
        full["max_length_mm"] = json!(crate::worktop::max_length(w));
        full["min_cutout_edge_mm"] = json!(crate::worktop::min_cutout_edge(w));
        let summary = props(&full, &["thickness", "material_id", "front_overhang"]);
        let outline = crate::worktop::geometry(level, &p.wall_types, w).outline;
        let pts: Vec<[f64; 2]> = outline.into_iter().flatten().collect();
        if pts.is_empty() {
            continue;
        }
        out.push(ObjectRef {
            id: w.id,
            category: "worktop",
            level_id: level.id,
            bbox: bbox_of(&pts, 0.0),
            summary,
            full,
        });
    }
    // Électroménager (S10.3) : type et dimensions.
    for a in &level.appliances {
        let full = serde_json::to_value(a).unwrap_or_default();
        let summary = props(&full, &["kind", "width", "height", "depth", "elevation"]);
        out.push(ObjectRef {
            id: a.id,
            category: "appliance",
            level_id: level.id,
            bbox: bbox_of(&crate::appliance::footprint(a), 0.0),
            summary,
            full,
        });
    }
    // Équipements de chauffage et de ventilation (S19.1).
    for e in &level.hvac {
        let full = serde_json::to_value(e).unwrap_or_default();
        let mut summary = props(
            &full,
            &["kind", "mount", "power_w", "airflow_m3h", "volume_l"],
        );
        if let Some(r) = crate::hvac::room_of(level, &p.wall_types, e) {
            summary.insert("room_id".into(), json!(r));
        }
        out.push(ObjectRef {
            id: e.id,
            category: "hvac",
            level_id: level.id,
            bbox: bbox_of(&crate::hvac::footprint(level, &p.wall_types, e), 0.0),
            summary,
            full,
        });
    }
    // Objets de bibliothèque (S14.4) : la taille aussi en largeur, profondeur, hauteur (champs
    // de `object.update`).
    for o in &level.objects {
        let mut full = serde_json::to_value(o).unwrap_or_default();
        for (k, v) in ["width", "depth", "height"].iter().zip(o.size) {
            full[*k] = json!(v);
        }
        full["elevation"] = json!(o.elevation);
        full["rotation_deg"] = json!(o.rotation_deg);
        let item = crate::object::item_of(o);
        let category = item.map_or("furniture", |i| i.layer.kind());
        let mut summary = props(&full, &["item_id", "size", "rotation_deg", "elevation"]);
        if let Some(f) = crate::plumbing::fixture_of(o) {
            // Appareil sanitaire (S09.1) : son type (raccordements : `plumb.fixture.list`).
            summary.insert("fixture_kind".into(), json!(f.kind));
        }
        if let Some(i) = item {
            summary.insert(
                "name".into(),
                json!(crate::library::name(&crate::notes::language(p), &i.id)),
            );
        }
        out.push(ObjectRef {
            id: o.id,
            category,
            level_id: level.id,
            bbox: bbox_of(&crate::object::footprint(o), 0.0),
            summary,
            full,
        });
    }
    out
}

fn room_area(r: &plancraft_model::Room) -> f64 {
    if r.state == RoomState::Closed {
        area(&r.polygon)
    } else {
        0.0
    }
}

/// Objet d'identifiant `id`, où qu'il soit : élément d'un niveau, lucarne ou fenêtre de toit
/// (S15.10/REQ-08), que [`level_objects`] décrit avec leur toiture, repère de désordre
/// (S24.19/REQ-10), cote ou repère d'altitude posés en plan, qui ne sont pas des éléments du
/// bâtiment et ne figurent pas dans [`level_objects`].
pub fn find_object(p: &Project, id: ProjectId) -> Option<ObjectRef> {
    p.levels
        .iter()
        .flat_map(|l| level_objects(p, l))
        .find(|o| o.id == id)
        .or_else(|| crate::roof_opening::object(p, id))
        .or_else(|| p.defects.iter().find(|d| d.id == id).map(defect_object))
        .or_else(|| dimension_object(p, id))
}

/// Catégorie et niveau de chacun des objets `ids` présents dans le projet : comme [`find_object`],
/// mais le projet n'est parcouru qu'une fois.
pub fn locate(p: &Project, ids: &[ProjectId]) -> HashMap<ProjectId, (&'static str, ProjectId)> {
    // Quelques objets : la recherche directe s'arrête au premier niveau qui les porte.
    if ids.len() <= 3 {
        return ids
            .iter()
            .filter_map(|id| find_object(p, *id))
            .map(|o| (o.id, (o.category, o.level_id)))
            .collect();
    }
    let mut all = HashMap::new();
    for l in &p.levels {
        for o in level_objects(p, l) {
            all.entry(o.id).or_insert((o.category, o.level_id));
        }
    }
    for l in &p.levels {
        for r in &l.roofs {
            for d in &r.dormers {
                all.entry(d.id).or_insert(("dormer", l.id));
            }
            for w in &r.windows {
                all.entry(w.id).or_insert(("roof_window", l.id));
            }
        }
    }
    for d in &p.defects {
        all.entry(d.id).or_insert(("defect", d.level_id));
    }
    for (view, vd) in &p.dimensions {
        if p.levels.iter().any(|l| l.id == *view) {
            for d in &vd.manual {
                all.entry(d.id).or_insert(("dimension", *view));
            }
            for m in &vd.level_marks {
                all.entry(m.id).or_insert(("level_mark", *view));
            }
        }
    }
    let wanted: HashSet<ProjectId> = ids.iter().copied().collect();
    all.retain(|id, _| wanted.contains(id));
    all
}

/// Cote ou repère d'altitude posé dans le plan d'un niveau. Son emprise est celle des points
/// mesurés et de la ligne de cote au 1/50.
fn dimension_object(p: &Project, id: ProjectId) -> Option<ObjectRef> {
    let (level_id, vd) = p.dimensions.iter().find(|(view, vd)| {
        let mut ids = vd.manual.iter().map(|d| d.id);
        p.levels.iter().any(|l| l.id == **view)
            && (ids.any(|x| x == id) || vd.level_marks.iter().any(|m| m.id == id))
    })?;
    let target = crate::dimension::Target::Plan {
        level: *level_id,
        scale: 50,
    };
    let drawn = crate::annotation::compute(p, target, &Default::default());
    let (category, full, points, value) = match vd.manual.iter().find(|d| d.id == id) {
        Some(m) => {
            let mut full = serde_json::to_value(m).unwrap_or_default();
            if m.kind == plancraft_model::ManualDimensionKind::Linear {
                full["orientation"] = json!(m.orientation);
            }
            let d = drawn.dimensions.iter().find(|d| d.id == Some(id));
            let points = d.map(|d| vec![d.a, d.b, d.line[0], d.line[1]]);
            ("dimension", full, points, d.map(|d| d.value))
        }
        None => {
            let m = vd.level_marks.iter().find(|m| m.id == id)?;
            let points = drawn.marks.iter().find(|m| m.id == id).map(|m| vec![m.at]);
            let full = serde_json::to_value(m).unwrap_or_default();
            ("level_mark", full, points, None)
        }
    };
    let mut summary = props(&full, &["kind", "override_text"]);
    if let Some(v) = value {
        summary.insert("value".to_owned(), json!(v));
    }
    Some(ObjectRef {
        id,
        category,
        level_id: *level_id,
        bbox: bbox_of(points.unwrap_or_default().iter(), 0.0),
        summary,
        full,
    })
}

fn defect_object(d: &plancraft_model::Defect) -> ObjectRef {
    let mut full = serde_json::to_value(d).unwrap_or_default();
    if let Some(a) = &d.wall {
        full["wall_id"] = json!(a.wall_id);
    }
    ObjectRef {
        id: d.id,
        category: "defect",
        level_id: d.level_id,
        bbox: bbox_of([&d.position], 0.0),
        summary: props(&full, &["number", "kind", "severity", "comment", "wall_id"]),
        full,
    }
}

fn intersects(a: &BBox, b: &BBox) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}

// --- project.describe ------------------------------------------------------------------------

/// Niveau de détail.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Detail {
    /// Comptes par niveau et par catégorie, surfaces totales ; aucun objet.
    Summary,
    /// Objets avec leurs propriétés principales.
    #[default]
    Full,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DescribeInput {
    /// Document visé.
    pub doc: String,
    #[serde(default)]
    pub detail: Detail,
    /// Niveaux retenus (identifiants) ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_ids: Option<Vec<ProjectId>>,
    /// Catégories retenues : types (`wall`, `partition`, `lining`, `door`, `window`, `room`,
    /// `slab`, `slab_opening`, `stair`) ou catégories de calque (`wall`, `opening`, `room`,
    /// `slab`, `stair`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categories: Option<Vec<String>>,
    /// Zone `[xmin, ymin, xmax, ymax]` en mm : objets dont l'emprise la touche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bbox: Option<BBox>,
    /// Objets par page (500 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub limit: Option<usize>,
    /// Curseur rendu par la page précédente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DescribedProject {
    pub id: ProjectId,
    pub name: String,
    pub country: String,
    pub language: String,
    pub schema_version: u32,
    pub modified_at: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DescribedLevel {
    pub id: ProjectId,
    pub name: String,
    pub kind: Value,
    pub elevation: f64,
    pub storey_height: f64,
    pub floor_thickness: f64,
    /// Nombre d'objets par catégorie (filtres de catégorie et de zone appliqués).
    pub counts: std::collections::BTreeMap<&'static str, usize>,
    /// Surface totale des pièces fermées, en mm².
    pub room_area_mm2: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DescribedObject {
    pub id: ProjectId,
    /// Identifiant court (repères de `view.render`).
    pub short_id: String,
    pub category: &'static str,
    /// Catégorie fixe du calque (`wall`, `opening`, `room`, `slab`, `stair`…), S01.5.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer_category: Option<LayerCategory>,
    /// Calque de l'objet (S01.5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer_id: Option<ProjectId>,
    pub level_id: ProjectId,
    /// Emprise `[xmin, ymin, xmax, ymax]` en mm.
    pub bbox: BBox,
    /// Propriétés principales ; tout le détail avec `object.get`.
    pub props: Map<String, Value>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Totals {
    pub objects: usize,
    pub room_area_mm2: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DescribeOutput {
    /// Unité des longueurs : toujours `mm` (surfaces en mm²).
    pub units: &'static str,
    pub project: DescribedProject,
    pub levels: Vec<DescribedLevel>,
    pub totals: Totals,
    /// Objets (absent en `detail: "summary"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub objects: Option<Vec<DescribedObject>>,
    /// Curseur de la page suivante.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

pub struct ProjectDescribe;
impl CommandInfo for ProjectDescribe {
    type Input = DescribeInput;
    type Output = DescribeOutput;
    const NAME: &'static str = "project.describe";
    const SUMMARY_KEY: &'static str = "project-describe-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}

impl Query<Workspace> for ProjectDescribe {
    fn run(&self, input: DescribeInput, ws: &Workspace) -> Result<DescribeOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(ids) = &input.level_ids {
            for (i, id) in ids.iter().enumerate() {
                if !p.levels.iter().any(|l| l.id == *id) {
                    return Err(crate::wall::level_not_found(*id).at(format!("/level_ids/{i}")));
                }
            }
        }
        if let Some(cats) = &input.categories {
            for (i, c) in cats.iter().enumerate() {
                let layer_category = LayerCategory::ALL
                    .iter()
                    .any(|l| serde_json::to_value(l).is_ok_and(|v| v == c.as_str()));
                if !CATEGORIES.contains(&c.as_str()) && !layer_category {
                    return Err(invalid(Self::NAME, &format!("/categories/{i}")));
                }
            }
        }
        let start = match &input.cursor {
            None => 0,
            Some(c) => c
                .parse::<usize>()
                .map_err(|_| invalid(Self::NAME, "/cursor"))?,
        };
        let limit = input.limit.unwrap_or(DEFAULT_LIMIT).max(1);
        let mut levels = Vec::new();
        let mut objects = Vec::new();
        let mut total_area = 0.0;
        for l in p.levels.iter().filter(|l| {
            input
                .level_ids
                .as_ref()
                .is_none_or(|ids| ids.contains(&l.id))
        }) {
            let mut counts = std::collections::BTreeMap::new();
            let mut room_area_mm2 = 0.0;
            for o in level_objects(p, l).into_iter().filter(|o| {
                input.categories.as_ref().is_none_or(|c| {
                    c.iter()
                        .any(|c| c == o.category || matches_layer_category(c, o.category))
                }) && input.bbox.as_ref().is_none_or(|b| intersects(b, &o.bbox))
            }) {
                *counts.entry(o.category).or_insert(0) += 1;
                if o.category == "room" {
                    room_area_mm2 += o.summary["area_mm2"].as_f64().unwrap_or(0.0);
                }
                objects.push(o);
            }
            total_area += room_area_mm2;
            levels.push(DescribedLevel {
                id: l.id,
                name: l.name.clone(),
                kind: serde_json::to_value(l.kind).unwrap_or_default(),
                elevation: l.elevation,
                storey_height: l.storey_height,
                floor_thickness: l.floor_thickness,
                counts,
                room_area_mm2,
            });
        }
        let total = objects.len();
        let (page, next_cursor) = match input.detail {
            Detail::Summary => (None, None),
            Detail::Full => {
                let end = (start + limit).min(total);
                let page = objects
                    .into_iter()
                    .skip(start)
                    .take(limit)
                    .map(|o| DescribedObject {
                        short_id: short_id(o.id),
                        id: o.id,
                        category: o.category,
                        layer_category: crate::layer::category_of(o.category),
                        layer_id: crate::layer::layer_of(p, o.id, o.category).map(|l| l.id),
                        level_id: o.level_id,
                        bbox: o.bbox,
                        props: o.summary,
                    })
                    .collect();
                (Some(page), (end < total).then(|| end.to_string()))
            }
        };
        Ok(DescribeOutput {
            units: "mm",
            project: DescribedProject {
                id: p.id,
                name: p.name.clone(),
                country: p.country.clone(),
                language: p.language.clone(),
                schema_version: p.schema_version,
                modified_at: p.modified_at.0.clone(),
            },
            levels,
            totals: Totals {
                objects: total,
                room_area_mm2: total_area,
            },
            objects: page,
            next_cursor,
        })
    }
}

// --- object.get ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Document visé.
    pub doc: String,
    /// Élément du bâtiment, repère de désordre, cote ou repère d'altitude posés en plan.
    pub object_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FullObject {
    pub id: ProjectId,
    pub short_id: String,
    pub category: &'static str,
    /// Catégorie fixe du calque (`wall`, `opening`, `room`, `slab`, `stair`…), S01.5.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer_category: Option<LayerCategory>,
    /// Calque de l'objet (S01.5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer_id: Option<ProjectId>,
    pub level_id: ProjectId,
    pub bbox: BBox,
    /// Toutes les propriétés enregistrées, en mm.
    pub properties: Value,
    /// Valeurs calculées (surface, longueur, marches…).
    pub computed: Map<String, Value>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct GetOutput {
    /// Unité des longueurs : `mm`.
    pub units: &'static str,
    pub object: FullObject,
}

pub struct ObjectGet;
impl CommandInfo for ObjectGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "object.get";
    const SUMMARY_KEY: &'static str = "object-get-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "object_not_found"];
}

impl Query<Workspace> for ObjectGet {
    fn run(&self, input: GetInput, ws: &Workspace) -> Result<GetOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let o = find_object(p, input.object_id).ok_or_else(|| {
            CommandError::new("object_not_found")
                .param("object_id", input.object_id.to_string())
                .at("/object_id")
        })?;
        let computed = o
            .summary
            .iter()
            .filter(|(k, _)| o.full.get(k.as_str()).is_none())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        Ok(GetOutput {
            units: "mm",
            object: FullObject {
                short_id: short_id(o.id),
                id: o.id,
                category: o.category,
                layer_category: crate::layer::category_of(o.category),
                layer_id: crate::layer::layer_of(p, o.id, o.category).map(|l| l.id),
                level_id: o.level_id,
                bbox: o.bbox,
                properties: o.full,
                computed,
            },
        })
    }
}

/// Filtre `categories` par catégorie de calque (S01.5/REQ-10) : `opening` retient portes et
/// fenêtres.
fn matches_layer_category(filter: &str, kind: &str) -> bool {
    crate::layer::category_of(kind)
        .and_then(|c| serde_json::to_value(c).ok())
        .is_some_and(|v| v == filter)
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ProjectDescribe)?;
    reg.register_query(ObjectGet)
}
