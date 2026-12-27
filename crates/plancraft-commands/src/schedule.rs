//! Nomenclatures paramétrables (S17.3) : `schedule.categories`, `schedule.create`,
//! `schedule.update`, `schedule.delete`, `schedule.compute`, `schedule.place`,
//! `schedule.unplace`, `schedule.renumber` et `schedule.restore`.
//!
//! Chaque catégorie (pièces, portes, fenêtres, appareils électriques, sanitaires, meubles) a ses
//! propriétés ([`properties`]) ; une nomenclature en choisit, ordonne et renomme les colonnes
//! (REQ-03), trie et filtre par niveau (REQ-04), fusionne les objets identiques (REQ-05). Les
//! lignes sont lues dans le modèle à chaque calcul (REQ-07) ; les longueurs s'affichent dans
//! l'unité du projet, les valeurs stockées restent en mm (REQ-10).
//!
//! Numérotation (REQ-06) : un modèle comme `P{level}{n:02}` donne `P001`, `P002`… Les repères
//! sont posés sur les objets (`Project::marks`) à la création de la nomenclature ; un objet
//! ajouté ensuite reçoit le numéro suivant au calcul, et le garde dès qu'une commande de
//! nomenclature passe (création, modification, renumérotation). Une suppression laisse un trou :
//! seule `schedule.renumber` renumérote (décision du 2026-12-05).
//!
//! Sanitaires et meubles : catégories proposées, vides tant que le modèle n'a pas ces objets
//! (E09, S14.4).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use plancraft_model::{
    LengthUnit, Level, LevelKind, Project, ProjectId, Schedule, ScheduleCategory, ScheduleColumn,
    ScheduleNumbering, ScheduleSort, Sheet, SheetTable, Wall, WallSide,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Sorte de valeur d'une propriété.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PropKind {
    /// Texte (nom, type, repère…).
    Text,
    /// Longueur en mm, affichée dans l'unité du projet.
    Length,
    /// Surface en m².
    Area,
    /// Nombre entier.
    Count,
}

/// Propriété d'une catégorie.
#[derive(Debug, Clone, Copy)]
pub struct Prop {
    pub key: &'static str,
    pub kind: PropKind,
}

const fn t(key: &'static str) -> Prop {
    Prop {
        key,
        kind: PropKind::Text,
    }
}
const fn l(key: &'static str) -> Prop {
    Prop {
        key,
        kind: PropKind::Length,
    }
}

const ROOMS: &[Prop] = &[
    t("mark"),
    t("level"),
    t("name"),
    t("usage"),
    Prop {
        key: "area",
        kind: PropKind::Area,
    },
    l("perimeter"),
    t("lot"),
];
const DOORS: &[Prop] = &[
    t("mark"),
    t("level"),
    t("kind"),
    l("width"),
    l("height"),
    l("clear_width"),
    l("frame"),
    t("hinge_side"),
    t("room"),
];
const WINDOWS: &[Prop] = &[
    t("mark"),
    t("level"),
    t("kind"),
    l("width"),
    l("height"),
    l("sill"),
    l("head_height"),
    t("shutter"),
    t("room"),
];
const ELECTRICAL: &[Prop] = &[
    t("mark"),
    t("level"),
    t("kind"),
    l("height"),
    Prop {
        key: "quantity",
        kind: PropKind::Count,
    },
    t("room"),
    t("circuit"),
];
const OTHER: &[Prop] = &[t("mark"), t("level"), t("name"), t("kind"), t("room")];

/// Propriétés d'une catégorie (REQ-03), dans l'ordre proposé.
pub fn properties(c: ScheduleCategory) -> &'static [Prop] {
    match c {
        ScheduleCategory::Rooms => ROOMS,
        ScheduleCategory::Doors => DOORS,
        ScheduleCategory::Windows => WINDOWS,
        ScheduleCategory::Electrical => ELECTRICAL,
        ScheduleCategory::Plumbing | ScheduleCategory::Furniture => OTHER,
    }
}

/// Colonnes par défaut d'une catégorie.
pub fn default_columns(c: ScheduleCategory) -> &'static [&'static str] {
    match c {
        ScheduleCategory::Rooms => &["name", "level", "area"],
        ScheduleCategory::Doors => &["mark", "level", "kind", "width", "height", "hinge_side"],
        ScheduleCategory::Windows => &["mark", "level", "kind", "width", "height", "sill"],
        ScheduleCategory::Electrical => &["mark", "level", "kind", "room", "quantity"],
        ScheduleCategory::Plumbing | ScheduleCategory::Furniture => {
            &["mark", "level", "name", "kind"]
        }
    }
}

fn prop(c: ScheduleCategory, key: &str) -> Option<Prop> {
    properties(c).iter().copied().find(|p| p.key == key)
}

// --- Langue et unités ------------------------------------------------------------------------

fn tr(lang: &str, key: &str) -> String {
    crate::i18n::translate(lang, key, &Map::new())
}

fn dashed(s: &str) -> String {
    s.replace('_', "-")
}

/// Valeur énumérée traduite par `<prefix>-<valeur>` (tirets) ; la valeur brute sans traduction.
fn enum_label<T: Serialize>(lang: &str, prefix: &str, v: &T) -> String {
    let raw = serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    let key = format!("{prefix}-{}", dashed(&raw));
    if crate::i18n::has_key(lang, &key) || crate::i18n::has_key(crate::i18n::DEFAULT_LANG, &key) {
        tr(lang, &key)
    } else {
        raw
    }
}

/// Unité courte des longueurs du projet (`mm`, `cm`, `m`, `ft`).
fn unit_suffix(u: LengthUnit) -> &'static str {
    match u {
        LengthUnit::Millimeter => "mm",
        LengthUnit::Centimeter => "cm",
        LengthUnit::Meter => "m",
        LengthUnit::FootInch => "ft",
    }
}

fn decimal(v: f64, digits: usize, lang: &str) -> String {
    let mut s = format!("{v:.digits$}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        s = "0".into();
    }
    if lang.starts_with("en") {
        s
    } else {
        s.replace('.', ",")
    }
}

/// Longueur en mm dans l'unité du projet, sans l'unité (REQ-10) : `830`, `83`, `0,83`.
pub fn format_length(mm: f64, u: LengthUnit, lang: &str) -> String {
    match u {
        LengthUnit::Millimeter => decimal(mm, 0, lang),
        LengthUnit::Centimeter => decimal(mm / 10.0, 1, lang),
        LengthUnit::Meter => decimal(mm / 1000.0, 3, lang),
        LengthUnit::FootInch => crate::view::format_length(mm, u, lang),
    }
}

// --- Objets et valeurs -----------------------------------------------------------------------

/// Valeur d'une cellule : texte affiché et clé de tri.
#[derive(Debug, Clone, PartialEq)]
enum Cell {
    Text(String),
    Num(f64, String),
}

impl Cell {
    fn shown(&self) -> &str {
        match self {
            Cell::Text(s) | Cell::Num(_, s) => s,
        }
    }

    fn cmp(&self, o: &Cell) -> Ordering {
        match (self, o) {
            (Cell::Num(a, _), Cell::Num(b, _)) => a.total_cmp(b),
            _ => self.shown().cmp(o.shown()),
        }
    }
}

/// Objet d'une catégorie, sur un niveau.
struct Obj<'a> {
    id: ProjectId,
    level: &'a Level,
    /// Rang du niveau par altitude.
    level_rank: usize,
    /// Point du repère en plan.
    at: [f64; 2],
    cells: BTreeMap<&'static str, Cell>,
}

/// Niveaux par altitude croissante.
fn levels_by_elevation(p: &Project) -> Vec<&Level> {
    let mut v: Vec<&Level> = p.levels.iter().collect();
    v.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
    v
}

/// Numéro d'un niveau dans les repères : 0 pour le premier niveau hors sol, négatif en dessous.
pub fn level_number(p: &Project, level: ProjectId) -> i64 {
    let v = levels_by_elevation(p);
    let ground = v
        .iter()
        .position(|l| !matches!(l.kind, LevelKind::Cellar | LevelKind::Basement))
        .unwrap_or(0);
    let rank = v.iter().position(|l| l.id == level).unwrap_or(0);
    rank as i64 - ground as i64
}

fn room_name(level: &Level, id: Option<ProjectId>) -> String {
    id.and_then(|id| level.rooms.iter().find(|r| r.id == id))
        .map(|r| r.name.clone())
        .unwrap_or_default()
}

/// Milieu d'une ouverture sur l'axe du mur, et point de son repère, du côté où elle s'ouvre.
fn opening_points(w: &Wall, o: &plancraft_model::Opening) -> [f64; 2] {
    let len = w.length().max(1e-9);
    let d = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
    let t = o.offset + o.width / 2.0;
    let c = [w.start[0] + d[0] * t, w.start[1] + d[1] * t];
    // Normale à gauche du tracé.
    let n = [-d[1], d[0]];
    let k = match o.opens_to {
        WallSide::Left => 1.0,
        WallSide::Right => -1.0,
    } * (w.thickness / 2.0 + MARK_OFFSET);
    [c[0] + n[0] * k, c[1] + n[1] * k]
}

/// Écart entre l'objet et son repère en plan, en mm.
const MARK_OFFSET: f64 = 300.0;

fn objects<'a>(p: &'a Project, c: ScheduleCategory, lang: &str) -> Vec<Obj<'a>> {
    let u = p.display_units.length;
    let len = |v: f64| Cell::Num(v, format_length(v, u, lang));
    let text = |s: String| Cell::Text(s);
    let mut out = Vec::new();
    for (rank, level) in levels_by_elevation(p).into_iter().enumerate() {
        let base = |id: ProjectId, at: [f64; 2]| {
            let mut cells = BTreeMap::new();
            cells.insert("level", text(level.name.clone()));
            cells.insert("mark", text(p.marks.get(&id).cloned().unwrap_or_default()));
            Obj {
                id,
                level,
                level_rank: rank,
                at,
                cells,
            }
        };
        match c {
            ScheduleCategory::Rooms => {
                for r in &level.rooms {
                    let at = r
                        .label_point
                        .or_else(|| r.polygon.first().and_then(|ring| ring.first().copied()))
                        .unwrap_or([0.0, 0.0]);
                    let mut o = base(r.id, at);
                    let area = plancraft_geom::slabs::area(&r.polygon) / 1e6;
                    let perimeter: f64 = r
                        .polygon
                        .iter()
                        .map(|ring| {
                            (0..ring.len())
                                .map(|i| {
                                    let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                                    (b[0] - a[0]).hypot(b[1] - a[1])
                                })
                                .sum::<f64>()
                        })
                        .sum();
                    o.cells.insert("name", text(r.name.clone()));
                    o.cells.insert(
                        "usage",
                        text(
                            r.usage
                                .map(|x| enum_label(lang, "room-usage", &x))
                                .unwrap_or_default(),
                        ),
                    );
                    o.cells
                        .insert("area", Cell::Num(area, decimal_fixed(area, lang)));
                    o.cells.insert("perimeter", len(perimeter));
                    let lot = r
                        .lot_id
                        .and_then(|id| p.lots.iter().find(|x| x.id == id))
                        .map(|x| x.number.clone())
                        .unwrap_or_default();
                    o.cells.insert("lot", text(lot));
                    out.push(o);
                }
            }
            ScheduleCategory::Doors | ScheduleCategory::Windows => {
                let windows = c == ScheduleCategory::Windows;
                for w in &level.walls {
                    for op in w.openings.iter().filter(|o| o.kind.is_window() == windows) {
                        let mut o = base(op.id, opening_points(w, op));
                        o.cells
                            .insert("kind", text(enum_label(lang, "opening-kind", &op.kind)));
                        o.cells.insert("width", len(op.width));
                        o.cells.insert("height", len(op.height));
                        let room =
                            crate::material::room_facing(p, level, w, op.opens_to).or_else(|| {
                                let other = match op.opens_to {
                                    WallSide::Left => WallSide::Right,
                                    WallSide::Right => WallSide::Left,
                                };
                                crate::material::room_facing(p, level, w, other)
                            });
                        o.cells.insert("room", text(room_name(level, room)));
                        if windows {
                            o.cells.insert("sill", len(op.sill));
                            o.cells.insert("head_height", len(op.head_height()));
                            let shutter = op
                                .shutter
                                .as_ref()
                                .map(|s| enum_label(lang, "shutter-kind", &s.kind))
                                .unwrap_or_default();
                            o.cells.insert("shutter", text(shutter));
                        } else {
                            o.cells.insert("clear_width", len(op.clear_width()));
                            o.cells.insert("frame", len(op.frame));
                            o.cells.insert(
                                "hinge_side",
                                text(enum_label(lang, "hinge-side", &op.hinge_side)),
                            );
                        }
                        out.push(o);
                    }
                }
            }
            ScheduleCategory::Electrical => {
                for d in &level.electrical_devices {
                    let mut o = base(d.id, [d.point[0], d.point[1] + MARK_OFFSET]);
                    o.cells
                        .insert("kind", text(enum_label(lang, "elec-kind", &d.kind)));
                    o.cells.insert("height", len(d.height));
                    o.cells.insert(
                        "quantity",
                        Cell::Num(f64::from(d.quantity), d.quantity.to_string()),
                    );
                    let room = crate::elec::room_of(level, &p.wall_types, d);
                    o.cells.insert("room", text(room_name(level, room)));
                    // Circuit (S08.5/REQ-06) : numéro, précédé du tableau s'il y en a plusieurs.
                    let circuit = crate::elec_circuit::circuit_of(p, d.id)
                        .map(|(panel, c)| {
                            if p.electrical_panels.len() > 1 {
                                format!("{} {}", panel.name, c.number)
                            } else {
                                c.number.to_string()
                            }
                        })
                        .unwrap_or_default();
                    o.cells.insert("circuit", text(circuit));
                    out.push(o);
                }
            }
            // Pas encore d'objets de ces catégories dans le modèle (E09, S14.4).
            ScheduleCategory::Plumbing | ScheduleCategory::Furniture => {}
        }
    }
    out
}

/// Surface à deux décimales fixes.
fn decimal_fixed(v: f64, lang: &str) -> String {
    let s = format!("{v:.2}");
    if lang.starts_with("en") {
        s
    } else {
        s.replace('.', ",")
    }
}

// --- Numérotation ----------------------------------------------------------------------------

/// Modèle de numérotation lu : morceaux de texte, niveau, compteur sur `width` chiffres.
#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Text(String),
    Level,
    Counter(usize),
}

fn parse_pattern(s: &str) -> Option<Vec<Piece>> {
    let mut out = Vec::new();
    let mut rest = s;
    let mut counter = false;
    while let Some(i) = rest.find('{') {
        if i > 0 {
            out.push(Piece::Text(rest[..i].to_owned()));
        }
        let end = rest[i..].find('}')? + i;
        let inner = &rest[i + 1..end];
        match inner {
            "level" => out.push(Piece::Level),
            "n" => {
                out.push(Piece::Counter(1));
                counter = true;
            }
            _ => {
                let w = inner.strip_prefix("n:")?;
                if w.is_empty() || !w.chars().all(|c| c.is_ascii_digit()) || w.len() > 2 {
                    return None;
                }
                out.push(Piece::Counter(w.parse().ok()?));
                counter = true;
            }
        }
        rest = &rest[end + 1..];
    }
    if rest.contains('}') {
        return None;
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest.to_owned()));
    }
    counter.then_some(out)
}

fn render_mark(pieces: &[Piece], level: i64, n: u32) -> String {
    pieces
        .iter()
        .map(|p| match p {
            Piece::Text(s) => s.clone(),
            Piece::Level => level.to_string(),
            Piece::Counter(w) => format!("{n:0w$}"),
        })
        .collect()
}

/// Repères des objets d'une catégorie : ceux posés, puis (avec `pattern`) les suivants pour les
/// objets qui n'en ont pas encore, par niveau si le modèle compte par niveau. `renumber` repart
/// de 1 pour tous.
fn assign_marks(
    p: &Project,
    objs: &[Obj<'_>],
    pattern: &[Piece],
    renumber: bool,
) -> BTreeMap<ProjectId, String> {
    let per_level = pattern.contains(&Piece::Level);
    let mut out = BTreeMap::new();
    // Portée du compteur : le niveau, ou tout le projet.
    let mut scopes: BTreeMap<Option<ProjectId>, Vec<&Obj<'_>>> = BTreeMap::new();
    for o in objs {
        scopes
            .entry(per_level.then_some(o.level.id))
            .or_default()
            .push(o);
    }
    for (scope, list) in &scopes {
        // Le niveau ne compte dans le repère que si le compteur est par niveau.
        let lvl = scope.map_or(0, |id| level_number(p, id));
        let taken: Vec<&String> = if renumber {
            Vec::new()
        } else {
            list.iter().filter_map(|o| p.marks.get(&o.id)).collect()
        };
        // Suite du plus grand numéro déjà posé selon ce modèle : les trous restent.
        let mut next = 1u32;
        let mut found = 0;
        let mut n = 1u32;
        while found < taken.len() && n < 10_000 {
            let m = render_mark(pattern, lvl, n);
            let hits = taken.iter().filter(|t| ***t == m).count();
            if hits > 0 {
                found += hits;
                next = n + 1;
            }
            n += 1;
        }
        for o in list {
            match p.marks.get(&o.id) {
                Some(m) if !renumber => {
                    out.insert(o.id, m.clone());
                }
                _ => {
                    out.insert(o.id, render_mark(pattern, lvl, next));
                    next += 1;
                }
            }
        }
    }
    out
}

/// Repères en vigueur d'une nomenclature (posés et provisoires).
fn marks_of(p: &Project, s: &Schedule, objs: &[Obj<'_>]) -> BTreeMap<ProjectId, String> {
    match s.numbering.as_ref().and_then(|n| parse_pattern(&n.pattern)) {
        Some(pattern) => assign_marks(p, objs, &pattern, false),
        None => objs
            .iter()
            .filter_map(|o| Some((o.id, p.marks.get(&o.id)?.clone())))
            .collect(),
    }
}

/// Pose les repères d'une nomenclature numérotée sur les objets (tous avec `renumber`).
fn stamp(p: &mut Project, s: &Schedule, renumber: bool) {
    let Some(pattern) = s.numbering.as_ref().and_then(|n| parse_pattern(&n.pattern)) else {
        return;
    };
    let lang = crate::notes::language(p);
    let marks = {
        let objs = objects(p, s.category, &lang);
        assign_marks(p, &objs, &pattern, renumber)
    };
    p.marks.extend(marks);
}

/// Repère en plan : niveau, objet, point et texte (REQ-06), pour les objets des nomenclatures
/// numérotées (hors pièces, dont l'étiquette porte déjà le nom).
pub fn plan_marks(p: &Project) -> Vec<(ProjectId, ProjectId, [f64; 2], String)> {
    let lang = crate::notes::language(p);
    let mut seen: Vec<ProjectId> = Vec::new();
    let mut out = Vec::new();
    for s in p
        .schedules
        .iter()
        .filter(|s| s.numbering.is_some() && s.category != ScheduleCategory::Rooms)
    {
        let objs = objects(p, s.category, &lang);
        let marks = marks_of(p, s, &objs);
        for o in &objs {
            if seen.contains(&o.id) {
                continue;
            }
            if let Some(m) = marks.get(&o.id).filter(|m| !m.is_empty()) {
                seen.push(o.id);
                out.push((o.level.id, o.id, o.at, m.clone()));
            }
        }
    }
    out
}

// --- Calcul ----------------------------------------------------------------------------------

/// Colonne calculée.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TableColumn {
    pub prop: String,
    /// Libellé affiché (saisi, sinon celui de la propriété avec son unité).
    pub label: String,
}

/// Ligne calculée.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TableRow {
    /// Repère (ligne d'un seul objet) ; les repères d'une ligne regroupée sont dans `values`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    /// Valeurs affichées, une par colonne.
    pub values: Vec<String>,
    /// Nombre d'objets de la ligne.
    pub quantity: u32,
    /// Objets de la ligne, à sélectionner dans le plan (REQ-09).
    pub object_ids: Vec<ProjectId>,
}

/// Tableau d'une nomenclature.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Table {
    pub title: String,
    pub columns: Vec<TableColumn>,
    pub rows: Vec<TableRow>,
}

fn column_label(p: &Project, c: ScheduleCategory, col: &ScheduleColumn, lang: &str) -> String {
    if let Some(l) = &col.label {
        return l.clone();
    }
    let base = tr(lang, &format!("schedule-column-{}", dashed(&col.prop)));
    match prop(c, &col.prop).map(|p| p.kind) {
        Some(PropKind::Length) => format!("{base} ({})", unit_suffix(p.display_units.length)),
        Some(PropKind::Area) => format!("{base} (m²)"),
        _ => base,
    }
}

/// Colonnes en vigueur : celles de la nomenclature, sinon celles par défaut.
fn columns(s: &Schedule) -> Vec<ScheduleColumn> {
    if s.columns.is_empty() {
        default_columns(s.category)
            .iter()
            .map(|k| ScheduleColumn {
                prop: (*k).to_owned(),
                label: None,
            })
            .collect()
    } else {
        s.columns.clone()
    }
}

/// Tableau d'une nomenclature, lu dans le modèle (REQ-01, REQ-03 à REQ-05, REQ-07, REQ-10).
pub fn compute(p: &Project, s: &Schedule) -> Table {
    let lang = crate::notes::language(p);
    let mut objs = objects(p, s.category, &lang);
    if let Some(ls) = &s.level_ids {
        objs.retain(|o| ls.contains(&o.level.id));
    }
    let marks = marks_of(p, s, &objs);
    for o in &mut objs {
        if let Some(m) = marks.get(&o.id) {
            o.cells.insert("mark", Cell::Text(m.clone()));
        }
    }
    // Tri : clés données, puis repère, niveau et ordre du modèle.
    let keys: Vec<ScheduleSort> = s.sort.clone();
    let empty = Cell::Text(String::new());
    objs.sort_by(|a, b| {
        for k in &keys {
            let (x, y) = (
                a.cells.get(k.prop.as_str()).unwrap_or(&empty),
                b.cells.get(k.prop.as_str()).unwrap_or(&empty),
            );
            let o = x.cmp(y);
            let o = if k.descending { o.reverse() } else { o };
            if o != Ordering::Equal {
                return o;
            }
        }
        if keys.is_empty() {
            let o = a.cells["mark"].cmp(&b.cells["mark"]);
            if o != Ordering::Equal {
                return o;
            }
        }
        a.level_rank.cmp(&b.level_rank)
    });
    let cols = columns(s);
    let mut rows: Vec<TableRow> = Vec::new();
    for o in &objs {
        let values: Vec<String> = cols
            .iter()
            .map(|c| {
                o.cells
                    .get(c.prop.as_str())
                    .map(|v| v.shown().to_owned())
                    .unwrap_or_default()
            })
            .collect();
        let mark = marks.get(&o.id).cloned().filter(|m| !m.is_empty());
        if s.group {
            // REQ-05 : mêmes valeurs affichées, hors repère.
            let same = |r: &TableRow| {
                cols.iter()
                    .zip(r.values.iter().zip(&values))
                    .all(|(c, (a, b))| c.prop == "mark" || a == b)
            };
            if let Some(r) = rows.iter_mut().find(|r| same(r)) {
                r.quantity += 1;
                r.object_ids.push(o.id);
                r.mark = None;
                for (c, v) in cols.iter().zip(r.values.iter_mut()) {
                    if c.prop == "mark" {
                        if let Some(m) = &mark {
                            if v.is_empty() {
                                v.push_str(m);
                            } else {
                                v.push_str(", ");
                                v.push_str(m);
                            }
                        }
                    }
                }
                continue;
            }
        }
        rows.push(TableRow {
            mark,
            values,
            quantity: 1,
            object_ids: vec![o.id],
        });
    }
    Table {
        title: s.name.clone(),
        columns: cols
            .iter()
            .map(|c| TableColumn {
                prop: c.prop.clone(),
                label: column_label(p, s.category, c, &lang),
            })
            .collect(),
        rows,
    }
}

// --- Erreurs et contrôles --------------------------------------------------------------------

fn schedule_not_found(id: ProjectId) -> CommandError {
    CommandError::new("schedule_not_found")
        .param("schedule_id", id.to_string())
        .at("/schedule_id")
}

fn invalid(command: &str, path: &str) -> CommandError {
    crate::wall::invalid(command, path)
}

fn category(s: &str) -> Result<ScheduleCategory, CommandError> {
    ScheduleCategory::parse(s).ok_or_else(|| {
        CommandError::new("unknown_category")
            .param("category", s.to_owned())
            .at("/category")
    })
}

fn unknown_column(c: ScheduleCategory, key: &str, path: String) -> CommandError {
    CommandError::new("unknown_column")
        .param("column", key.to_owned())
        .param("category", c.as_str().to_owned())
        .at(path)
}

fn check(command: &str, p: &Project, s: &Schedule) -> Result<(), CommandError> {
    if s.name.trim().is_empty() {
        return Err(invalid(command, "/name"));
    }
    for (i, c) in s.columns.iter().enumerate() {
        if prop(s.category, &c.prop).is_none() {
            return Err(unknown_column(
                s.category,
                &c.prop,
                format!("/columns/{i}/prop"),
            ));
        }
    }
    for (i, k) in s.sort.iter().enumerate() {
        if prop(s.category, &k.prop).is_none() {
            return Err(unknown_column(
                s.category,
                &k.prop,
                format!("/sort/{i}/prop"),
            ));
        }
    }
    for (i, l) in s.level_ids.iter().flatten().enumerate() {
        if !p.levels.iter().any(|x| x.id == *l) {
            return Err(CommandError::new("level_not_found")
                .param("level_id", l.to_string())
                .at(format!("/level_ids/{i}")));
        }
    }
    if let Some(n) = &s.numbering {
        if parse_pattern(&n.pattern).is_none() {
            return Err(invalid(command, "/numbering/pattern"));
        }
    }
    Ok(())
}

fn find(p: &Project, id: ProjectId) -> Result<usize, CommandError> {
    p.schedules
        .iter()
        .position(|s| s.id == id)
        .ok_or_else(|| schedule_not_found(id))
}

// --- schedule.restore (inverse commun) -------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Nomenclatures du projet, telles quelles.
    pub schedules: Vec<Schedule>,
    /// Repères des objets, tels quels.
    #[serde(default)]
    pub marks: BTreeMap<ProjectId, String>,
    /// Feuilles du projet (tableaux posés) ; absentes : inchangées.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheets: Option<Vec<Sheet>>,
}

pub struct ScheduleRestore;
impl CommandInfo for ScheduleRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "schedule.restore";
    const SUMMARY_KEY: &'static str = "schedule-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for ScheduleRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let schedules = std::mem::replace(&mut p.schedules, input.schedules);
        let marks = std::mem::replace(&mut p.marks, input.marks);
        let sheets = input.sheets.map(|s| std::mem::replace(&mut p.sheets, s));
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                RestoreInput {
                    doc: input.doc,
                    schedules,
                    marks,
                    sheets,
                },
            ),
        })
    }
}

fn restore(doc: &str, p: &Project, sheets: bool) -> Inverse {
    Inverse::new(
        ScheduleRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            schedules: p.schedules.clone(),
            marks: p.marks.clone(),
            sheets: sheets.then(|| p.sheets.clone()),
        },
    )
}

// --- schedule.categories ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CategoriesInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedProp {
    pub prop: &'static str,
    pub label: String,
    pub kind: PropKind,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedCategory {
    pub category: ScheduleCategory,
    pub label: String,
    pub properties: Vec<ListedProp>,
    /// Colonnes par défaut.
    pub default_columns: Vec<&'static str>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CategoriesOutput {
    pub categories: Vec<ListedCategory>,
}

pub struct ScheduleCategories;
impl CommandInfo for ScheduleCategories {
    type Input = CategoriesInput;
    type Output = CategoriesOutput;
    const NAME: &'static str = "schedule.categories";
    const SUMMARY_KEY: &'static str = "schedule-categories-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for ScheduleCategories {
    fn run(
        &self,
        input: CategoriesInput,
        ws: &Workspace,
    ) -> Result<CategoriesOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let lang = crate::notes::language(p);
        Ok(CategoriesOutput {
            categories: ScheduleCategory::ALL
                .into_iter()
                .map(|c| ListedCategory {
                    category: c,
                    label: tr(&lang, &format!("schedule-category-{}", c.as_str())),
                    properties: properties(c)
                        .iter()
                        .map(|x| ListedProp {
                            prop: x.key,
                            label: column_label(
                                p,
                                c,
                                &ScheduleColumn {
                                    prop: x.key.into(),
                                    label: None,
                                },
                                &lang,
                            ),
                            kind: x.kind,
                        })
                        .collect(),
                    default_columns: default_columns(c).to_vec(),
                })
                .collect(),
        })
    }
}

// --- schedule.create -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// `rooms`, `doors`, `windows`, `electrical`, `plumbing` ou `furniture`.
    #[schemars(extend("x-plancraft-choices" = ["rooms", "doors", "windows", "electrical", "plumbing", "furniture"]))]
    pub category: String,
    /// Titre ; par défaut le nom de la catégorie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Colonnes, dans l'ordre ; par défaut celles de la catégorie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<ScheduleColumn>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<Vec<ScheduleSort>>,
    /// Fusionner les objets identiques.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<bool>,
    /// Niveaux retenus ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_ids: Option<Vec<ProjectId>>,
    /// Numérotation des objets (`{level}`, `{n}`, `{n:02}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numbering: Option<ScheduleNumbering>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ScheduleOutput {
    pub schedule_id: ProjectId,
}

pub struct ScheduleCreate;
impl CommandInfo for ScheduleCreate {
    type Input = CreateInput;
    type Output = ScheduleOutput;
    const NAME: &'static str = "schedule.create";
    const SUMMARY_KEY: &'static str = "schedule-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "unknown_category",
        "unknown_column",
        "level_not_found",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for ScheduleCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ScheduleOutput>, CommandError> {
        let fresh = ws.new_id();
        let c = category(&input.category)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let id = input.schedule_id.unwrap_or(fresh);
        if p.schedules.iter().any(|s| s.id == id) {
            return Err(invalid(Self::NAME, "/schedule_id"));
        }
        let lang = crate::notes::language(p);
        let s = Schedule {
            id,
            name: input
                .name
                .map(|n| n.trim().to_owned())
                .unwrap_or_else(|| tr(&lang, &format!("schedule-category-{}", c.as_str()))),
            category: c,
            columns: input.columns.unwrap_or_default(),
            sort: input.sort.unwrap_or_default(),
            group: input.group.unwrap_or(false),
            level_ids: input.level_ids,
            numbering: input.numbering,
        };
        check(Self::NAME, p, &s)?;
        let inverse = restore(&input.doc, p, false);
        stamp(p, &s, false);
        p.schedules.push(s);
        Ok(Done {
            output: ScheduleOutput { schedule_id: id },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &ScheduleOutput) -> Value {
        let mut v = input.clone();
        v["schedule_id"] = Value::String(output.schedule_id.to_string());
        v
    }
}

// --- schedule.update -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub schedule_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Colonnes ; `[]` : celles par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<ScheduleColumn>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<Vec<ScheduleSort>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<bool>,
    /// Niveaux retenus ; `null` : tous.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<Vec<ProjectId>>")]
    pub level_ids: Option<Option<Vec<ProjectId>>>,
    /// Numérotation ; `null` : sans numérotation (les repères posés restent).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<ScheduleNumbering>")]
    pub numbering: Option<Option<ScheduleNumbering>>,
}

pub struct ScheduleUpdate;
impl CommandInfo for ScheduleUpdate {
    type Input = UpdateInput;
    type Output = ScheduleOutput;
    const NAME: &'static str = "schedule.update";
    const SUMMARY_KEY: &'static str = "schedule-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "schedule_not_found",
        "unknown_column",
        "level_not_found",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for ScheduleUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ScheduleOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = find(p, input.schedule_id)?;
        let mut s = p.schedules[i].clone();
        if let Some(v) = input.name {
            s.name = v.trim().to_owned();
        }
        if let Some(v) = input.columns {
            s.columns = v;
        }
        if let Some(v) = input.sort {
            s.sort = v;
        }
        if let Some(v) = input.group {
            s.group = v;
        }
        if let Some(v) = input.level_ids {
            s.level_ids = v;
        }
        if let Some(v) = input.numbering {
            s.numbering = v;
        }
        check(Self::NAME, p, &s)?;
        let inverse = restore(&input.doc, p, false);
        stamp(p, &s, false);
        p.schedules[i] = s;
        Ok(Done {
            output: ScheduleOutput {
                schedule_id: input.schedule_id,
            },
            inverse,
        })
    }
}

// --- schedule.delete -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdInput {
    /// Document visé.
    pub doc: String,
    pub schedule_id: ProjectId,
}

pub struct ScheduleDelete;
impl CommandInfo for ScheduleDelete {
    type Input = IdInput;
    type Output = Nothing;
    const NAME: &'static str = "schedule.delete";
    const SUMMARY_KEY: &'static str = "schedule-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "schedule_not_found"];
}
impl Mutation<Workspace> for ScheduleDelete {
    fn run(&self, input: IdInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = find(p, input.schedule_id)?;
        let inverse = restore(&input.doc, p, true);
        p.schedules.remove(i);
        // Ses tableaux posés partent avec elle ; les repères des objets restent.
        for sh in &mut p.sheets {
            sh.tables.retain(|t| t.schedule_id != input.schedule_id);
        }
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- schedule.compute ------------------------------------------------------------------------

pub struct ScheduleCompute;
impl CommandInfo for ScheduleCompute {
    type Input = IdInput;
    type Output = Table;
    const NAME: &'static str = "schedule.compute";
    const SUMMARY_KEY: &'static str = "schedule-compute-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "schedule_not_found"];
}
impl Query<Workspace> for ScheduleCompute {
    fn run(&self, input: IdInput, ws: &Workspace) -> Result<Table, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let i = find(p, input.schedule_id)?;
        Ok(compute(p, &p.schedules[i]))
    }
}

// --- schedule.renumber -----------------------------------------------------------------------

#[derive(Debug, Serialize, JsonSchema)]
pub struct RenumberOutput {
    /// Objets numérotés.
    pub count: usize,
}

pub struct ScheduleRenumber;
impl CommandInfo for ScheduleRenumber {
    type Input = IdInput;
    type Output = RenumberOutput;
    const NAME: &'static str = "schedule.renumber";
    const SUMMARY_KEY: &'static str = "schedule-renumber-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "schedule_not_found",
        "schedule_not_numbered",
    ];
}
impl Mutation<Workspace> for ScheduleRenumber {
    fn run(
        &self,
        input: IdInput,
        ws: &mut Workspace,
    ) -> Result<Done<RenumberOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = find(p, input.schedule_id)?;
        let s = p.schedules[i].clone();
        if s.numbering.is_none() {
            return Err(CommandError::new("schedule_not_numbered")
                .param("schedule_id", s.id.to_string())
                .at("/schedule_id"));
        }
        let inverse = restore(&input.doc, p, false);
        let lang = crate::notes::language(p);
        let count = objects(p, s.category, &lang).len();
        stamp(p, &s, true);
        Ok(Done {
            output: RenumberOutput { count },
            inverse,
        })
    }
}

// --- schedule.place / schedule.unplace -------------------------------------------------------

/// Hauteur des textes d'un tableau posé, par défaut, en mm papier.
pub const DEFAULT_TABLE_TEXT_MM: f64 = 2.5;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    /// Document visé.
    pub doc: String,
    pub schedule_id: ProjectId,
    pub sheet_id: ProjectId,
    /// Coin haut gauche du tableau sur la feuille, en mm.
    pub position: [f64; 2],
    /// Hauteur des textes en mm papier ; 2,5 par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.5, max = 20.0))]
    pub text_mm: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PlaceOutput {
    pub table_id: ProjectId,
}

pub struct SchedulePlace;
impl CommandInfo for SchedulePlace {
    type Input = PlaceInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "schedule.place";
    const SUMMARY_KEY: &'static str = "schedule-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "schedule_not_found",
        "sheet_not_found",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for SchedulePlace {
    fn run(
        &self,
        input: PlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        find(p, input.schedule_id)?;
        crate::sheet::find(p, input.sheet_id)?;
        let id = input.table_id.unwrap_or(fresh);
        if p.sheets.iter().any(|s| s.tables.iter().any(|t| t.id == id)) {
            return Err(invalid(Self::NAME, "/table_id"));
        }
        if !input.position.iter().all(|v| v.is_finite()) {
            return Err(invalid(Self::NAME, "/position"));
        }
        let text_mm = input.text_mm.unwrap_or(DEFAULT_TABLE_TEXT_MM);
        if !(0.5..=20.0).contains(&text_mm) {
            return Err(invalid(Self::NAME, "/text_mm"));
        }
        let inverse = crate::sheet::restore(&input.doc, p.sheets.clone());
        p.sheets
            .iter_mut()
            .find(|s| s.id == input.sheet_id)
            .expect("feuille trouvée")
            .tables
            .push(SheetTable {
                id,
                schedule_id: input.schedule_id,
                position_mm: input.position,
                text_mm,
            });
        Ok(Done {
            output: PlaceOutput { table_id: id },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &PlaceOutput) -> Value {
        let mut v = input.clone();
        v["table_id"] = Value::String(output.table_id.to_string());
        v
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnplaceInput {
    /// Document visé.
    pub doc: String,
    pub table_id: ProjectId,
}

pub struct ScheduleUnplace;
impl CommandInfo for ScheduleUnplace {
    type Input = UnplaceInput;
    type Output = Nothing;
    const NAME: &'static str = "schedule.unplace";
    const SUMMARY_KEY: &'static str = "schedule-unplace-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "table_not_found"];
}
impl Mutation<Workspace> for ScheduleUnplace {
    fn run(&self, input: UnplaceInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.sheets.clone();
        let mut found = false;
        for s in &mut p.sheets {
            let n = s.tables.len();
            s.tables.retain(|t| t.id != input.table_id);
            found |= s.tables.len() != n;
        }
        if !found {
            return Err(CommandError::new("table_not_found")
                .param("table_id", input.table_id.to_string())
                .at("/table_id"));
        }
        Ok(Done {
            output: Nothing {},
            inverse: crate::sheet::restore(&input.doc, before),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ScheduleCategories)?;
    reg.register_mutation(ScheduleCreate)?;
    reg.register_mutation(ScheduleUpdate)?;
    reg.register_mutation(ScheduleDelete)?;
    reg.register_query(ScheduleCompute)?;
    reg.register_mutation(ScheduleRenumber)?;
    reg.register_mutation(SchedulePlace)?;
    reg.register_mutation(ScheduleUnplace)?;
    reg.register_mutation(ScheduleRestore)
}
