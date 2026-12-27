//! Objets en arborescence (S24.22) : `project.tree`.
//!
//! Les objets de [`crate::describe::level_objects`], rangés par catégorie (branche, sorte,
//! objet) ou par pièce (niveau, pièce, objet), avec un nom traduit. Une lucarne ou une fenêtre
//! de toit est l'enfant de son toit. L'interface affiche l'arbre tel quel (INV-1).

use std::collections::{BTreeSet, HashMap};

use plancraft_model::{
    ElecKind, HvacKind, LengthUnit, Level, PipeNetwork, Project, ProjectId, RoofWindowOperation,
    WallSide,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::project::Workspace;
use crate::visibility::Trade;
use crate::{CommandError, CommandInfo, Example, Query, Registry};

/// Rangement de l'arbre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GroupBy {
    /// Par métier puis par sorte.
    Category,
    /// Par niveau puis par pièce, la toiture à part.
    Room,
}

/// Branche ou objet de l'arbre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Node {
    /// Identifiant de la ligne, unique dans l'arbre et stable d'une lecture à l'autre.
    pub id: String,
    /// Nom traduit, suivi de la pièce pour un objet.
    pub label: String,
    /// Métier qui montre ou masque la branche ; absent si elle en mêle plusieurs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade: Option<Trade>,
    /// Nombre d'objets sous cette ligne, elle-même non comprise.
    pub count: usize,
    /// Objet que la ligne désigne (`selection.set`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
    /// Complément court : circuit d'un appareil, taille d'une ouverture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Avec `view_id` : dessinée dans la vue ; une branche l'est si un de ses objets l'est.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

/// Branches du rangement par catégorie, dans l'ordre ; nom `tree-branch-<id>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Branch {
    Walls,
    Openings,
    Rooms,
    Electricity,
    Water,
    Hvac,
    KitchenBath,
    Furniture,
    Roof,
}

impl Branch {
    fn id(self) -> &'static str {
        match self {
            Self::Walls => "structure",
            Self::Openings => "openings",
            Self::Rooms => "rooms",
            Self::Electricity => "electricity",
            Self::Water => "water",
            Self::Hvac => "hvac",
            Self::KitchenBath => "kitchen_bath",
            Self::Furniture => "furniture",
            Self::Roof => "roof",
        }
    }

    fn trade(self) -> Trade {
        match self {
            Self::Walls | Self::Openings | Self::Roof => Trade::Structure,
            Self::Rooms => Trade::Rooms,
            Self::Electricity => Trade::Electricity,
            Self::Water | Self::Hvac => Trade::Water,
            Self::KitchenBath | Self::Furniture => Trade::KitchenBath,
        }
    }
}

/// Objet avant son rangement.
struct Entry {
    id: ProjectId,
    branch: Branch,
    /// Rang et clé de traduction de la sorte ; vide : l'objet suit directement la branche.
    kind: (u8, String),
    label: String,
    room: Option<ProjectId>,
    detail: Option<String>,
    children: Vec<Node>,
}

/// Textes d'une langue, gardés le temps d'une lecture : un grand projet répète peu de noms.
struct Texts<'a> {
    lang: &'a str,
    done: HashMap<String, String>,
}

impl Texts<'_> {
    fn diameter(&self, mm: &str) -> String {
        let args = Map::from_iter([("mm".to_owned(), mm.into())]);
        crate::i18n::translate(self.lang, "tree-pipe-diameter", &args)
    }

    fn get(&mut self, key: &str) -> String {
        if let Some(t) = self.done.get(key) {
            return t.clone();
        }
        let t = crate::i18n::translate(self.lang, key, &Map::new());
        self.done.insert(key.to_owned(), t.clone());
        t
    }

    /// Nom d'une valeur d'énumération : `<préfixe>-<valeur>`, tirets à la place des `_`.
    fn kind(&mut self, prefix: &str, value: impl Serialize) -> String {
        let v = serde_json::to_value(value).unwrap_or(Value::Null);
        let v = v.as_str().unwrap_or_default().replace('_', "-");
        self.get(&format!("{prefix}-{v}"))
    }
}

/// Sorte d'un appareil électrique.
fn elec_group(k: ElecKind) -> (u8, &'static str) {
    use ElecKind::*;
    match k {
        Socket | SwitchedSocket | Socket32a | WaterproofSocket | UsbSocket | Rj45 | TvSocket => {
            (0, "sockets")
        }
        CeilingLight | WallLight | Spotlight | BattenLight | WaterproofLight => (1, "lights"),
        Switch | TwoWaySwitch | PushButton | DoubleSwitch | IntermediateSwitch
        | PilotLightSwitch | Dimmer | ShutterControl => (2, "switches"),
        CableOutlet | HeatingOutlet | SmokeDetector | Hob | Oven | WashingMachine | Dishwasher
        | Dryer | WaterHeater | EvCharger | Ventilation => (3, "devices"),
        DistributionBoard | CommunicationBox | JunctionBox | EarthElectrode => (4, "board"),
    }
}

/// Pièce du niveau qui contient le point.
fn room_at(level: &Level, at: [f64; 2]) -> Option<ProjectId> {
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, at))
        .map(|r| r.id)
}

/// Point au milieu d'une polyligne.
fn middle(points: &[[f64; 3]]) -> Option<[f64; 2]> {
    let at = |q: &[f64; 3]| [q[0], q[1]];
    let len = |s: &[[f64; 3]]| (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
    let mut rest = points.windows(2).map(len).sum::<f64>() / 2.0;
    for s in points.windows(2) {
        let l = len(s);
        if l > 0.0 && l >= rest {
            let t = rest / l;
            let (a, b) = (at(&s[0]), at(&s[1]));
            return Some([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
        rest -= l;
    }
    points.first().map(at)
}

/// Objets d'un niveau : les mêmes que [`crate::describe::level_objects`].
fn entries(
    p: &Project,
    level: &Level,
    circuits: &HashMap<ProjectId, String>,
    t: &mut Texts<'_>,
) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let unit = p.display_units.length;
    let lang = t.lang.to_owned();
    // Longueur courte : « 93 cm » plutôt que « 93,0 cm ».
    let length = |mm: f64| {
        let l = crate::view::format_length(mm, unit, &lang);
        match unit {
            LengthUnit::Centimeter => l.replacen(",0 ", " ", 1).replacen(".0 ", " ", 1),
            _ => l,
        }
    };
    let size = |w: f64, h: f64| match unit {
        LengthUnit::FootInch => format!("{} × {}", length(w), length(h)),
        _ => format!(
            "{} × {}",
            crate::schedule::format_length(w, unit, &lang),
            length(h)
        ),
    };
    let object = |id, branch, kind: (u8, &str), label| Entry {
        id,
        branch,
        kind: (kind.0, kind.1.to_owned()),
        label,
        room: None,
        detail: None,
        children: Vec::new(),
    };
    for w in &level.walls {
        let (rank, kind, key) = match w.category {
            plancraft_model::WallCategory::Partition => (1, "partitions", "partition"),
            _ => (0, "walls", "wall"),
        };
        let mut e = object(
            w.id,
            Branch::Walls,
            (rank, kind),
            t.get(&format!("inspector-category-{key}")),
        );
        e.detail = Some(length(w.length()));
        out.push(e);
        if w.linings.is_empty() && w.openings.is_empty() && w.niches.is_empty() {
            continue;
        }
        let f = plancraft_geom::WallFrame::of(w, &p.wall_types);
        // Devant la face, au-delà du doublage (comme `material::room_facing`).
        let facing = |side: WallSide, along: f64| {
            let sgn = match side {
                WallSide::Left => 1.0,
                WallSide::Right => -1.0,
            };
            let off = f.face(side) + sgn * (crate::material::lining_depth(w, side) + 50.0);
            room_at(level, f.at(along, off))
        };
        for x in &w.linings {
            let along = (x.from.unwrap_or(0.0) + x.to.unwrap_or(w.length())) / 2.0;
            out.push(Entry {
                room: facing(x.side, along),
                ..object(
                    x.id,
                    Branch::Walls,
                    (2, "linings"),
                    t.get("inspector-category-lining"),
                )
            });
        }
        for o in &w.openings {
            let kind = if o.kind.is_window() {
                (1, "windows")
            } else if o.kind.is_free() {
                (2, "free_openings")
            } else {
                (0, "doors")
            };
            let along = o.offset + o.width / 2.0;
            let other = match o.opens_to {
                WallSide::Left => WallSide::Right,
                WallSide::Right => WallSide::Left,
            };
            out.push(Entry {
                // Entre deux pièces : celle où l'ouvrant s'ouvre.
                room: facing(o.opens_to, along).or_else(|| facing(other, along)),
                detail: Some(size(o.width, o.height)),
                ..object(o.id, Branch::Openings, kind, t.kind("opening-kind", o.kind))
            });
        }
        for n in &w.niches {
            out.push(Entry {
                room: facing(n.side, n.offset + n.width / 2.0),
                detail: Some(size(n.width, n.height)),
                ..object(
                    n.id,
                    Branch::Walls,
                    (3, "niches"),
                    t.get("inspector-category-niche"),
                )
            });
        }
    }
    for r in &level.rooms {
        out.push(object(r.id, Branch::Rooms, (0, ""), r.name.clone()));
    }
    for s in &level.slabs {
        out.push(object(
            s.id,
            Branch::Walls,
            (4, "slabs"),
            t.get("inspector-category-slab"),
        ));
    }
    for o in &level.slab_openings {
        out.push(object(
            o.id,
            Branch::Walls,
            (5, "slab_openings"),
            t.get("inspector-category-slab_opening"),
        ));
    }
    for s in &level.stairs {
        // Rangé dans la pièce où il part : au milieu de la première marche.
        let (sin, cos) = s.direction_deg.to_radians().sin_cos();
        let step = s.going.unwrap_or(250.0) / 2.0;
        let start = [s.origin[0] + cos * step, s.origin[1] + sin * step];
        out.push(Entry {
            room: room_at(level, start),
            ..object(
                s.id,
                Branch::Walls,
                (6, "stairs"),
                t.get("inspector-category-stair"),
            )
        });
    }
    for d in &level.electrical_devices {
        let (rank, kind) = elec_group(d.kind);
        let mut label = t.kind("elec-kind", d.kind);
        if d.quantity > 1 {
            label.push_str(&format!(" ×{}", d.quantity));
        }
        out.push(Entry {
            room: crate::elec::room_of(level, &p.wall_types, d),
            detail: circuits.get(&d.id).cloned(),
            ..object(d.id, Branch::Electricity, (rank, kind), label)
        });
    }
    for x in &level.pipes {
        let (rank, kind) = match x.network {
            PipeNetwork::Cold => (0, "pipes_cold"),
            PipeNetwork::Hot => (1, "pipes_hot"),
            PipeNetwork::Waste => (2, "pipes_waste"),
        };
        out.push(Entry {
            room: middle(&x.points).and_then(|q| room_at(level, q)),
            detail: x.diameter_mm.map(|d| t.diameter(&d.to_string())),
            ..object(
                x.id,
                Branch::Water,
                (rank, kind),
                t.get(&format!("tree-kind-{}", kind.replace('_', "-"))),
            )
        });
    }
    for r in &level.roofs {
        let shape = t.kind("roof-shape", r.shape);
        let label = format!("{} · {}", t.get("tree-roof"), shape);
        let mut e = object(r.id, Branch::Roof, (0, ""), label);
        let mut child = |id: ProjectId, label: String, w: f64, h: f64| {
            e.children.push(Node {
                id: id.to_string(),
                label,
                trade: Some(Trade::Structure),
                count: 0,
                object_id: Some(id),
                detail: Some(size(w, h)),
                visible: None,
                children: Vec::new(),
            });
        };
        for d in &r.dormers {
            let label = format!(
                "{} · {}",
                t.get("tree-dormer"),
                t.kind("dormer-kind", d.kind)
            );
            child(d.id, label, d.width, d.height);
        }
        for w in &r.windows {
            let mut label = t.get("tree-roof-window");
            // Les travées d'une verrière ne sont pas des fenêtres.
            let glazed = w.operation == RoofWindowOperation::GlazedRoof;
            if let Some(g) = w.grid.filter(|_| !glazed) {
                label.push_str(&format!(" ×{}", g.columns * g.rows));
            }
            child(w.id, label, w.width, w.height);
        }
        out.push(e);
    }
    for c in &level.cabinets {
        out.push(Entry {
            room: room_at(level, c.point),
            detail: Some(length(c.width)),
            ..object(
                c.id,
                Branch::KitchenBath,
                (0, "cabinets"),
                t.kind("kitchen-cabinet-kind", c.kind),
            )
        });
    }
    for w in &level.worktops {
        // Comme `project.describe` : un plan de travail sans meuble n'a pas de contour.
        let outline = crate::worktop::geometry(level, &p.wall_types, w).outline;
        if outline.iter().all(|ring| ring.is_empty()) {
            continue;
        }
        let first = level
            .cabinets
            .iter()
            .find(|c| w.cabinet_ids.contains(&c.id));
        out.push(Entry {
            room: first.and_then(|c| room_at(level, c.point)),
            ..object(
                w.id,
                Branch::KitchenBath,
                (1, "worktops"),
                t.get("inspector-category-worktop"),
            )
        });
    }
    for a in &level.appliances {
        out.push(Entry {
            room: room_at(level, a.point),
            ..object(
                a.id,
                Branch::KitchenBath,
                (2, "appliances"),
                t.kind("kitchen-appliance-kind", a.kind),
            )
        });
    }
    for e in &level.hvac {
        let kind = match e.kind {
            HvacKind::VentilationUnit | HvacKind::ExtractVent | HvacKind::AirInlet => {
                (1, "ventilation")
            }
            _ => (0, "heating"),
        };
        out.push(Entry {
            room: crate::hvac::room_of(level, &p.wall_types, e),
            ..object(e.id, Branch::Hvac, kind, t.kind("hvac-type", e.kind))
        });
    }
    for o in &level.objects {
        let item = crate::object::item_of(o);
        let (branch, kind) = match item {
            Some(i) if Trade::of_item(i) == Trade::Water => {
                (Branch::Water, (3, "water_equipment".to_owned()))
            }
            Some(i) if i.layer == crate::library::ObjectLayer::Plumbing => {
                (Branch::KitchenBath, (3, "sanitary".to_owned()))
            }
            Some(i) => (
                Branch::Furniture,
                (0, format!("library-subcategory-{}", i.subcategory)),
            ),
            None => (Branch::Furniture, (1, "other_furniture".to_owned())),
        };
        let label = match item {
            Some(i) => match t.done.get(&i.id) {
                Some(n) => n.clone(),
                None => {
                    let n = crate::library::name(&lang, &i.id);
                    t.done.insert(i.id.clone(), n.clone());
                    n
                }
            },
            // Article disparu de la bibliothèque : son nom est perdu, pas son type.
            None => t.get("inspector-category-furniture"),
        };
        out.push(Entry {
            kind,
            room: room_at(level, o.point),
            ..object(o.id, branch, (0, ""), label)
        });
    }
    out
}

/// Construit l'arbre à partir des objets : noms, recherche, masquage et comptes.
struct Builder<'a, 'b> {
    texts: Texts<'a>,
    rooms: HashMap<ProjectId, &'b str>,
    /// Mots cherchés, sans accents ni majuscules ; vide : tout.
    words: Vec<String>,
    /// Ce que masque la vue, avec `view_id`.
    masked: Option<&'a BTreeSet<ProjectId>>,
}

impl Builder<'_, '_> {
    /// Ligne d'un objet, `None` s'il ne répond pas à la recherche.
    fn leaf(&mut self, e: Entry) -> Option<Node> {
        let trade = e.branch.trade();
        let label = match e.room.and_then(|r| self.rooms.get(&r)) {
            Some(room) => format!("{} · {room}", e.label),
            None => e.label,
        };
        let visible = self.masked.map(|m| !m.contains(&e.id));
        let own = self.found(&label);
        let children: Vec<Node> = e
            .children
            .into_iter()
            .filter(|c| own || self.found(&c.label))
            .map(|c| Node { visible, ..c })
            .collect();
        if !own && children.is_empty() {
            return None;
        }
        Some(Node {
            id: e.id.to_string(),
            label,
            trade: Some(trade),
            count: children.len(),
            object_id: Some(e.id),
            detail: e.detail,
            visible,
            children,
        })
    }

    fn found(&self, label: &str) -> bool {
        if self.words.is_empty() {
            return true;
        }
        let l = crate::library::fold(label);
        self.words.iter().all(|w| l.contains(w.as_str()))
    }

    fn branch(&self, id: String, label: String, children: Vec<Node>) -> Node {
        let first = children.first().and_then(|c| c.trade);
        let trade = first.filter(|_| children.iter().all(|c| c.trade == first));
        Node {
            id,
            label,
            trade,
            count: children.iter().map(size).sum(),
            object_id: None,
            detail: None,
            visible: self
                .masked
                .map(|_| children.iter().any(|c| c.visible == Some(true))),
            children,
        }
    }

    /// Objets groupés par sorte, dans l'ordre des sortes ; sans sorte, les objets mêmes.
    /// `rank` : ordre des pièces, pour voir ensemble les objets d'une pièce.
    fn kinds(
        &mut self,
        prefix: &str,
        mut list: Vec<Entry>,
        rank: &HashMap<ProjectId, usize>,
    ) -> Vec<Node> {
        list.sort_by_key(|e| {
            e.room
                .and_then(|r| rank.get(&r).copied())
                .unwrap_or(usize::MAX)
        });
        let mut groups: Vec<((Branch, u8, String), Vec<Node>)> = Vec::new();
        for e in list {
            let key = (e.branch, e.kind.0, e.kind.1.clone());
            let Some(n) = self.leaf(e) else { continue };
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, l)) => l.push(n),
                None => groups.push((key, vec![n])),
            }
        }
        groups.sort_by(|a, b| a.0.cmp(&b.0));
        let mut out = Vec::new();
        for ((_, _, kind), nodes) in groups {
            if kind.is_empty() {
                out.extend(nodes);
                continue;
            }
            let label = match kind.starts_with("library-subcategory-") {
                true => self.texts.get(&kind),
                false => self
                    .texts
                    .get(&format!("tree-kind-{}", kind.replace('_', "-"))),
            };
            out.push(self.branch(format!("{prefix}/{kind}"), label, nodes));
        }
        out
    }

    fn by_category(&mut self, list: Vec<Entry>, rank: &HashMap<ProjectId, usize>) -> Vec<Node> {
        let mut groups: std::collections::BTreeMap<Branch, Vec<Entry>> = Default::default();
        for e in list {
            groups.entry(e.branch).or_default().push(e);
        }
        let mut out = Vec::new();
        for (b, l) in groups {
            let children = self.kinds(b.id(), l, rank);
            if children.is_empty() {
                continue;
            }
            let label = self
                .texts
                .get(&format!("tree-branch-{}", b.id().replace('_', "-")));
            out.push(self.branch(b.id().into(), label, children));
        }
        out
    }

    fn by_room(
        &mut self,
        levels: Vec<(&Level, Vec<Entry>)>,
        rank: &HashMap<ProjectId, usize>,
    ) -> Vec<Node> {
        let mut roofs = Vec::new();
        let mut out = Vec::new();
        for (level, list) in levels {
            let mut rooms: HashMap<ProjectId, Entry> = HashMap::new();
            let mut inside: HashMap<ProjectId, Vec<Entry>> = HashMap::new();
            let mut outside = Vec::new();
            for e in list {
                match (e.branch, e.room) {
                    (Branch::Roof, _) => roofs.push(e),
                    (Branch::Rooms, _) => {
                        rooms.insert(e.id, e);
                    }
                    (_, Some(r)) => inside.entry(r).or_default().push(e),
                    _ => outside.push(e),
                }
            }
            let mut children = Vec::new();
            for r in &level.rooms {
                let Some(room) = rooms.remove(&r.id) else {
                    continue;
                };
                let mut own = inside.remove(&r.id).unwrap_or_default();
                own.sort_by(|a, b| (a.branch, &a.kind).cmp(&(b.branch, &b.kind)));
                let objects: Vec<Node> = own.into_iter().filter_map(|e| self.leaf(e)).collect();
                let label = room.label.clone();
                let node = match self.leaf(room) {
                    Some(n) => Some(n),
                    // La pièce ne répond pas à la recherche, mais un de ses objets si.
                    None if !objects.is_empty() => Some(Node {
                        id: r.id.to_string(),
                        label,
                        trade: Some(Trade::Rooms),
                        count: 0,
                        object_id: Some(r.id),
                        detail: None,
                        visible: self.masked.map(|m| !m.contains(&r.id)),
                        children: Vec::new(),
                    }),
                    None => None,
                };
                children.extend(node.map(|n| Node {
                    count: objects.len(),
                    children: objects,
                    ..n
                }));
            }
            let prefix = format!("{}/outside", level.id);
            let nodes = self.kinds(&prefix, outside, rank);
            if !nodes.is_empty() {
                let label = self.texts.get("tree-outside");
                children.push(self.branch(prefix, label, nodes));
            }
            if !children.is_empty() {
                out.push(self.branch(level.id.to_string(), level.name.clone(), children));
            }
        }
        let roofs: Vec<Node> = roofs.into_iter().filter_map(|e| self.leaf(e)).collect();
        if !roofs.is_empty() {
            let label = self.texts.get("tree-branch-roof");
            out.insert(0, self.branch(Branch::Roof.id().into(), label, roofs));
        }
        out
    }
}

/// Objets d'une ligne, elle comprise si elle en désigne un.
fn size(n: &Node) -> usize {
    n.count + usize::from(n.object_id.is_some())
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TreeInput {
    /// Document visé.
    pub doc: String,
    pub group_by: GroupBy,
    /// Niveaux retenus ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_ids: Option<Vec<ProjectId>>,
    /// Texte cherché dans le nom et la pièce, sans tenir compte des accents ni des majuscules ;
    /// chaque mot doit s'y trouver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// Vue plan dont on veut savoir ce qu'elle dessine (`visible`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_id: Option<String>,
    /// Langue des noms ; par défaut celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct TreeOutput {
    pub nodes: Vec<Node>,
}

/// `project.tree` : objets du projet rangés par catégorie ou par pièce.
pub struct ProjectTree;
impl CommandInfo for ProjectTree {
    type Input = TreeInput;
    type Output = TreeOutput;
    const NAME: &'static str = "project.tree";
    const SUMMARY_KEY: &'static str = "project-tree-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "view_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "group_by": "category"}"#,
        output: r#"{"nodes": [{"id": "structure", "label": "Murs et structure", "trade": "structure", "count": 1, "children": [{"id": "structure/slabs", "label": "Planchers", "trade": "structure", "count": 1, "children": [{"id": "d4b407ee-412d-8d43-be62-822fa5c88596", "label": "Plancher", "trade": "structure", "count": 0, "object_id": "d4b407ee-412d-8d43-be62-822fa5c88596"}]}]}]}"#,
    }];
}
impl Query<Workspace> for ProjectTree {
    fn run(&self, input: TreeInput, ws: &Workspace) -> Result<TreeOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let wanted: Option<BTreeSet<ProjectId>> = match &input.level_ids {
            None => None,
            Some(ids) => {
                for (i, id) in ids.iter().enumerate() {
                    if !p.levels.iter().any(|l| l.id == *id) {
                        return Err(crate::wall::level_not_found(*id).at(format!("/level_ids/{i}")));
                    }
                }
                Some(ids.iter().copied().collect())
            }
        };
        let masked = match &input.view_id {
            None => None,
            Some(v) => {
                crate::view::view(ws, &input.doc, v)?;
                Some(crate::visibility::hidden(ws, &input.doc, v).masked(p))
            }
        };
        let own = crate::notes::language(p);
        let lang = input
            .lang
            .as_deref()
            .map_or(own, |l| plancraft_model::primary_language(l).to_owned());
        let circuits = p
            .electrical_panels
            .iter()
            .flat_map(|x| &x.circuits)
            .flat_map(|c| c.devices.iter().map(|d| (*d, format!("C{}", c.number))))
            .collect();
        let mut texts = Texts {
            lang: &lang,
            done: HashMap::new(),
        };
        // De bas en haut de la maison.
        let mut kept: Vec<&Level> = p
            .levels
            .iter()
            .filter(|l| wanted.as_ref().is_none_or(|w| w.contains(&l.id)))
            .collect();
        kept.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
        let levels: Vec<(&Level, Vec<Entry>)> = kept
            .into_iter()
            .map(|l| (l, entries(p, l, &circuits, &mut texts)))
            .collect();
        let rooms = p.levels.iter().flat_map(|l| &l.rooms);
        let rank: HashMap<ProjectId, usize> =
            rooms.clone().enumerate().map(|(i, r)| (r.id, i)).collect();
        let mut b = Builder {
            texts,
            rooms: rooms.map(|r| (r.id, r.name.as_str())).collect(),
            words: crate::library::fold(input.query.as_deref().unwrap_or_default())
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
            masked: masked.as_ref(),
        };
        let nodes = match input.group_by {
            GroupBy::Category => {
                b.by_category(levels.into_iter().flat_map(|(_, l)| l).collect(), &rank)
            }
            GroupBy::Room => b.by_room(levels, &rank),
        };
        Ok(TreeOutput { nodes })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ProjectTree)
}
