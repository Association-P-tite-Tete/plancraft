//! DXF ASCII (S12.4) : écrivain R2013 (AC1027) et lecteur, en pur Rust.
//!
//! L'écrivain produit la structure minimale d'un DXF R2000 et suivants, décrite dans la
//! référence publique du format : en-tête (`$ACADVER`, `$INSUNITS`, `$HANDSEED`), tables
//! (fenêtres, types de ligne, calques, styles de texte et de cote, applications, blocs), blocs
//! (`*Model_Space`, `*Paper_Space`, un bloc anonyme `*D` par cote), entités et objets
//! (dictionnaire racine). Entités écrites : `LINE`, `LWPOLYLINE`, `TEXT`, `HATCH` (plein ou
//! lignes parallèles) et `DIMENSION` alignée. La bibliothèque `dxf` envisagée par l'ADR 0001
//! n'écrit pas les hachures (REQ-05) : le format est donc écrit et lu ici.
//!
//! Le lecteur garde la géométrie en traits : lignes, polylignes (arcs des renflements compris),
//! cercles, arcs, ellipses, splines (par leurs points), blocs insérés et blocs des cotes, convertis
//! en millimètres selon `$INSUNITS` (REQ-07), rangés par calque (REQ-08). Textes, hachures et
//! entités 3D sont comptés comme ignorés.

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Point du plan, en mm.
pub type Point = [f64; 2];

/// Version écrite (REQ-11).
pub const VERSION: &str = "AC1027";
/// Nom de la version écrite.
pub const VERSION_NAME: &str = "R2013";

// --- Écriture -------------------------------------------------------------------------------

/// Type de ligne d'un calque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linetype {
    Continuous,
    Dashed,
}

impl Linetype {
    fn name(self) -> &'static str {
        match self {
            Self::Continuous => "Continuous",
            Self::Dashed => "DASHED",
        }
    }
}

/// Calque écrit.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,
    /// Couleur RGB.
    pub color: [u8; 3],
    pub linetype: Linetype,
}

/// Remplissage d'une hachure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fill {
    /// Plein, de la couleur donnée.
    Solid([u8; 3]),
    /// Lignes parallèles : angle en degrés, espacement en unités du dessin, seconde série à angle
    /// droit.
    Lines {
        angle_deg: f64,
        spacing: f64,
        cross: bool,
    },
}

/// Entité écrite.
#[derive(Debug, Clone, PartialEq)]
pub enum Entity {
    Line {
        layer: String,
        a: Point,
        b: Point,
    },
    Polyline {
        layer: String,
        points: Vec<Point>,
        closed: bool,
    },
    Text {
        layer: String,
        text: String,
        /// Point d'insertion : début de la ligne de base.
        at: Point,
        /// Hauteur des majuscules.
        height: f64,
        rotation_deg: f64,
    },
    Hatch {
        layer: String,
        boundary: Vec<Point>,
        fill: Fill,
    },
    /// Cote alignée : points mesurés `a` et `b`, ligne de cote `line`, texte affiché ; `block` :
    /// son dessin (bloc anonyme `*D`).
    Dimension {
        layer: String,
        a: Point,
        b: Point,
        line: [Point; 2],
        text: String,
        block: Vec<Entity>,
    },
}

impl Entity {
    /// Nom du type DXF.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Line { .. } => "LINE",
            Self::Polyline { .. } => "LWPOLYLINE",
            Self::Text { .. } => "TEXT",
            Self::Hatch { .. } => "HATCH",
            Self::Dimension { .. } => "DIMENSION",
        }
    }
}

/// Dessin à écrire, en millimètres (`$INSUNITS` 4).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing {
    pub layers: Vec<Layer>,
    pub entities: Vec<Entity>,
}

impl Drawing {
    /// Applique une similitude à tout le dessin (S12.13) : `map` transforme les points, `scale`
    /// les longueurs (hauteurs de texte, espacements de hachure) et `rotation_deg` s'ajoute aux
    /// angles. Sert à passer en coordonnées projetées.
    pub fn transform(&mut self, map: &dyn Fn(Point) -> Point, scale: f64, rotation_deg: f64) {
        fn one(e: &mut Entity, map: &dyn Fn(Point) -> Point, scale: f64, rot: f64) {
            match e {
                Entity::Line { a, b, .. } => {
                    *a = map(*a);
                    *b = map(*b);
                }
                Entity::Polyline { points, .. } => {
                    for q in points {
                        *q = map(*q);
                    }
                }
                Entity::Text {
                    at,
                    height,
                    rotation_deg,
                    ..
                } => {
                    *at = map(*at);
                    *height *= scale;
                    *rotation_deg = (*rotation_deg + rot).rem_euclid(360.0);
                }
                Entity::Hatch { boundary, fill, .. } => {
                    for q in boundary {
                        *q = map(*q);
                    }
                    if let Fill::Lines {
                        angle_deg, spacing, ..
                    } = fill
                    {
                        *angle_deg = (*angle_deg + rot).rem_euclid(360.0);
                        *spacing *= scale;
                    }
                }
                Entity::Dimension {
                    a, b, line, block, ..
                } => {
                    *a = map(*a);
                    *b = map(*b);
                    *line = [map(line[0]), map(line[1])];
                    for e in block {
                        one(e, map, scale, rot);
                    }
                }
            }
        }
        for e in &mut self.entities {
            one(e, map, scale, rotation_deg);
        }
    }
}

/// Couleur indexée la plus proche (palette de base 1 à 9) ; 7 pour le noir et le blanc.
pub fn aci(c: [u8; 3]) -> u8 {
    const BASE: [(u8, [u8; 3]); 9] = [
        (1, [255, 0, 0]),
        (2, [255, 255, 0]),
        (3, [0, 255, 0]),
        (4, [0, 255, 255]),
        (5, [0, 0, 255]),
        (6, [255, 0, 255]),
        (7, [0, 0, 0]),
        (8, [128, 128, 128]),
        (9, [192, 192, 192]),
    ];
    if c == [255, 255, 255] {
        return 7;
    }
    let d = |p: [u8; 3]| -> i32 {
        (0..3)
            .map(|i| (i32::from(p[i]) - i32::from(c[i])).pow(2))
            .sum()
    };
    BASE.iter()
        .min_by_key(|(_, p)| d(*p))
        .map_or(7, |(n, _)| *n)
}

fn true_color(c: [u8; 3]) -> u32 {
    (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2])
}

/// Nombre court : six décimales au plus.
fn num(v: f64) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0');
    let s = s
        .strip_suffix('.')
        .map_or_else(|| s.to_owned(), |t| format!("{t}.0"));
    if s == "-0.0" {
        "0.0".to_owned()
    } else {
        s
    }
}

/// Texte d'une valeur DXF : une ligne, sans caractères de contrôle.
fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

struct Writer {
    out: String,
    next: u64,
}

impl Writer {
    fn pair(&mut self, code: i32, value: impl std::fmt::Display) {
        let _ = write!(self.out, "{code:>3}\n{value}\n");
    }
    fn s(&mut self, code: i32, value: &str) {
        let v = clean(value);
        self.pair(code, v);
    }
    fn f(&mut self, code: i32, v: f64) {
        self.pair(code, num(v));
    }
    fn point(&mut self, code: i32, p: Point) {
        self.f(code, p[0]);
        self.f(code + 10, p[1]);
        self.f(code + 20, 0.0);
    }
    fn handle(&mut self) -> u64 {
        let h = self.next;
        self.next += 1;
        h
    }
    fn h(&mut self, code: i32, h: u64) {
        self.pair(code, format!("{h:X}"));
    }
}

/// Bloc écrit : nom, poignée de son enregistrement, entités.
struct Block<'a> {
    name: String,
    record: u64,
    entities: &'a [Entity],
}

fn bounds(d: &Drawing) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut add = |p: &Point| {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
    };
    for e in &d.entities {
        match e {
            Entity::Line { a, b, .. } => {
                add(a);
                add(b);
            }
            Entity::Polyline { points, .. } => points.iter().for_each(&mut add),
            Entity::Hatch { boundary, .. } => boundary.iter().for_each(&mut add),
            Entity::Text { at, .. } => add(at),
            Entity::Dimension { a, b, line, .. } => {
                add(a);
                add(b);
                line.iter().for_each(&mut add);
            }
        }
    }
    if b[0] > b[2] {
        [0.0, 0.0, 0.0, 0.0]
    } else {
        b
    }
}

fn entity(w: &mut Writer, e: &Entity, owner: u64, dim_block: &mut dyn FnMut() -> String) {
    let common = |w: &mut Writer, kind: &str, layer: &str| {
        w.s(0, kind);
        let h = w.handle();
        w.h(5, h);
        w.h(330, owner);
        w.s(100, "AcDbEntity");
        w.s(8, layer);
    };
    match e {
        Entity::Line { layer, a, b } => {
            common(w, "LINE", layer);
            w.s(100, "AcDbLine");
            w.point(10, *a);
            w.point(11, *b);
        }
        Entity::Polyline {
            layer,
            points,
            closed,
        } => {
            common(w, "LWPOLYLINE", layer);
            w.s(100, "AcDbPolyline");
            w.pair(90, points.len());
            w.pair(70, i32::from(*closed));
            w.f(43, 0.0);
            for p in points {
                w.f(10, p[0]);
                w.f(20, p[1]);
            }
        }
        Entity::Text {
            layer,
            text,
            at,
            height,
            rotation_deg,
        } => {
            common(w, "TEXT", layer);
            w.s(100, "AcDbText");
            w.point(10, *at);
            w.f(40, *height);
            w.s(1, text);
            w.f(50, *rotation_deg);
            w.s(7, "Standard");
            w.s(100, "AcDbText");
        }
        Entity::Hatch {
            layer,
            boundary,
            fill,
        } => {
            common(w, "HATCH", layer);
            if let Fill::Solid(c) = fill {
                w.pair(62, aci(*c));
                w.pair(420, true_color(*c));
            }
            w.s(100, "AcDbHatch");
            w.point(10, [0.0, 0.0]);
            w.f(210, 0.0);
            w.f(220, 0.0);
            w.f(230, 1.0);
            match fill {
                Fill::Solid(_) => {
                    w.s(2, "SOLID");
                    w.pair(70, 1);
                }
                Fill::Lines { .. } => {
                    w.s(2, "_USER");
                    w.pair(70, 0);
                }
            }
            w.pair(71, 0);
            w.pair(91, 1);
            // Contour : polyligne (2) extérieure (1), fermée.
            w.pair(92, 3);
            w.pair(72, 0);
            w.pair(73, 1);
            w.pair(93, boundary.len());
            for p in boundary {
                w.f(10, p[0]);
                w.f(20, p[1]);
            }
            w.pair(97, 0);
            w.pair(75, 1);
            match fill {
                Fill::Solid(_) => w.pair(76, 1),
                Fill::Lines {
                    angle_deg,
                    spacing,
                    cross,
                } => {
                    // Motif défini par l'utilisateur : angle, espacement, double.
                    w.pair(76, 0);
                    w.f(52, *angle_deg);
                    w.f(41, *spacing);
                    w.pair(77, i32::from(*cross));
                    let sets: &[f64] = if *cross {
                        &[*angle_deg, *angle_deg + 90.0]
                    } else {
                        &[*angle_deg]
                    };
                    w.pair(78, sets.len());
                    for a in sets {
                        let r = a.to_radians();
                        w.f(53, *a);
                        w.f(43, 0.0);
                        w.f(44, 0.0);
                        w.f(45, -r.sin() * spacing);
                        w.f(46, r.cos() * spacing);
                        w.pair(79, 0);
                    }
                }
            }
            w.pair(98, 0);
        }
        Entity::Dimension {
            layer,
            a,
            b,
            line,
            text,
            ..
        } => {
            common(w, "DIMENSION", layer);
            w.s(100, "AcDbDimension");
            w.pair(280, 0);
            let block = dim_block();
            w.s(2, &block);
            w.point(10, line[1]);
            let mid = [
                (line[0][0] + line[1][0]) / 2.0,
                (line[0][1] + line[1][1]) / 2.0,
            ];
            w.point(11, mid);
            // Alignée (1), bloc propre à cette cote (32).
            w.pair(70, 33);
            w.pair(71, 5);
            w.f(42, (b[0] - a[0]).hypot(b[1] - a[1]));
            w.s(1, text);
            w.s(3, "Standard");
            w.s(100, "AcDbAlignedDimension");
            w.point(13, *a);
            w.point(14, *b);
        }
    }
}

fn table(w: &mut Writer, name: &str, entries: usize) -> u64 {
    w.s(0, "TABLE");
    w.s(2, name);
    let h = w.handle();
    w.h(5, h);
    w.pair(330, 0);
    w.s(100, "AcDbSymbolTable");
    w.pair(70, entries);
    if name == "DIMSTYLE" {
        w.s(100, "AcDbDimStyleTable");
        w.pair(71, entries);
    }
    h
}

fn record(w: &mut Writer, kind: &str, subclass: &str, owner: u64) -> u64 {
    w.s(0, kind);
    let h = w.handle();
    w.h(if kind == "DIMSTYLE" { 105 } else { 5 }, h);
    w.h(330, owner);
    w.s(100, "AcDbSymbolTableRecord");
    w.s(100, subclass);
    h
}

/// DXF R2013 du dessin, en millimètres.
pub fn write(d: &Drawing) -> String {
    write_units(d, INSUNITS_MM)
}

/// Code `$INSUNITS` des millimètres.
pub const INSUNITS_MM: i32 = 4;
/// Code `$INSUNITS` des mètres.
pub const INSUNITS_M: i32 = 6;

/// DXF R2013 du dessin, dans l'unité de code `$INSUNITS` donnée (4 : mm, 6 : m).
pub fn write_units(d: &Drawing, insunits: i32) -> String {
    let mut w = Writer {
        out: String::new(),
        next: 1,
    };
    // Poignées fixes : tables et enregistrements de blocs d'abord connus.
    let dims: Vec<&Entity> = d
        .entities
        .iter()
        .filter(|e| matches!(e, Entity::Dimension { .. }))
        .collect();
    let mut body = Writer {
        out: String::new(),
        next: 0x100,
    };
    // Enregistrements de blocs : espace objet, espace papier, un par cote.
    let model = body.handle();
    let paper = body.handle();
    let dim_records: Vec<u64> = dims.iter().map(|_| body.handle()).collect();
    let block_names: Vec<String> = (1..=dims.len()).map(|i| format!("*D{i}")).collect();

    // --- Tables
    body.s(0, "SECTION");
    body.s(2, "TABLES");
    let t = table(&mut body, "VPORT", 1);
    let [x0, y0, x1, y1] = bounds(d);
    record(&mut body, "VPORT", "AcDbViewportTableRecord", t);
    body.s(2, "*Active");
    body.pair(70, 0);
    body.point(10, [0.0, 0.0]);
    body.f(11, 1.0);
    body.f(21, 1.0);
    body.f(12, (x0 + x1) / 2.0);
    body.f(22, (y0 + y1) / 2.0);
    body.f(40, (y1 - y0).max(x1 - x0).max(1.0) * 1.1);
    body.f(41, 1.5);
    body.pair(71, 0);
    body.s(0, "ENDTAB");

    let t = table(&mut body, "LTYPE", 4);
    for (name, dashed) in [
        ("ByBlock", false),
        ("ByLayer", false),
        ("Continuous", false),
        ("DASHED", true),
    ] {
        record(&mut body, "LTYPE", "AcDbLinetypeTableRecord", t);
        body.s(2, name);
        body.pair(70, 0);
        body.s(3, "");
        body.pair(72, 65);
        if dashed {
            body.pair(73, 2);
            body.f(40, 9.0);
            body.f(49, 6.0);
            body.pair(74, 0);
            body.f(49, -3.0);
            body.pair(74, 0);
        } else {
            body.pair(73, 0);
            body.f(40, 0.0);
        }
    }
    body.s(0, "ENDTAB");

    let t = table(&mut body, "LAYER", d.layers.len() + 1);
    let zero = Layer {
        name: "0".into(),
        color: [0, 0, 0],
        linetype: Linetype::Continuous,
    };
    for l in std::iter::once(&zero).chain(&d.layers) {
        record(&mut body, "LAYER", "AcDbLayerTableRecord", t);
        body.s(2, &l.name);
        body.pair(70, 0);
        body.pair(62, aci(l.color));
        body.pair(420, true_color(l.color));
        body.s(6, l.linetype.name());
        body.pair(370, -3);
    }
    body.s(0, "ENDTAB");

    let t = table(&mut body, "STYLE", 1);
    record(&mut body, "STYLE", "AcDbTextStyleTableRecord", t);
    body.s(2, "Standard");
    body.pair(70, 0);
    body.f(40, 0.0);
    body.f(41, 1.0);
    body.f(50, 0.0);
    body.pair(71, 0);
    body.f(42, 2.5);
    body.s(3, "txt");
    body.s(4, "");
    body.s(0, "ENDTAB");

    for name in ["VIEW", "UCS"] {
        table(&mut body, name, 0);
        body.s(0, "ENDTAB");
    }

    let t = table(&mut body, "APPID", 1);
    record(&mut body, "APPID", "AcDbRegAppTableRecord", t);
    body.s(2, "ACAD");
    body.pair(70, 0);
    body.s(0, "ENDTAB");

    let t = table(&mut body, "DIMSTYLE", 1);
    record(&mut body, "DIMSTYLE", "AcDbDimStyleTableRecord", t);
    body.s(2, "Standard");
    body.pair(70, 0);
    body.s(0, "ENDTAB");

    let t = table(&mut body, "BLOCK_RECORD", 2 + dims.len());
    let records: Vec<(u64, &str)> = [(model, "*Model_Space"), (paper, "*Paper_Space")]
        .into_iter()
        .chain(
            dim_records
                .iter()
                .copied()
                .zip(block_names.iter().map(String::as_str)),
        )
        .collect();
    for (h, name) in &records {
        body.s(0, "BLOCK_RECORD");
        body.h(5, *h);
        body.h(330, t);
        body.s(100, "AcDbSymbolTableRecord");
        body.s(100, "AcDbBlockTableRecord");
        body.s(2, name);
        body.pair(70, 0);
        body.pair(280, 1);
        body.pair(281, 0);
    }
    body.s(0, "ENDTAB");
    body.s(0, "ENDSEC");

    // --- Blocs
    let empty: &[Entity] = &[];
    let mut blocks = vec![
        Block {
            name: "*Model_Space".into(),
            record: model,
            entities: empty,
        },
        Block {
            name: "*Paper_Space".into(),
            record: paper,
            entities: empty,
        },
    ];
    for ((e, h), name) in dims.iter().zip(&dim_records).zip(&block_names) {
        if let Entity::Dimension { block, .. } = e {
            blocks.push(Block {
                name: name.clone(),
                record: *h,
                entities: block,
            });
        }
    }
    body.s(0, "SECTION");
    body.s(2, "BLOCKS");
    for b in &blocks {
        body.s(0, "BLOCK");
        let h = body.handle();
        body.h(5, h);
        body.h(330, b.record);
        body.s(100, "AcDbEntity");
        if b.name == "*Paper_Space" {
            body.pair(67, 1);
        }
        body.s(8, "0");
        body.s(100, "AcDbBlockBegin");
        body.s(2, &b.name);
        body.pair(70, i32::from(b.name.starts_with("*D")));
        body.point(10, [0.0, 0.0]);
        body.s(3, &b.name);
        body.s(1, "");
        for e in b.entities {
            entity(&mut body, e, b.record, &mut || String::new());
        }
        body.s(0, "ENDBLK");
        let h = body.handle();
        body.h(5, h);
        body.h(330, b.record);
        body.s(100, "AcDbEntity");
        if b.name == "*Paper_Space" {
            body.pair(67, 1);
        }
        body.s(8, "0");
        body.s(100, "AcDbBlockEnd");
    }
    body.s(0, "ENDSEC");

    // --- Entités
    body.s(0, "SECTION");
    body.s(2, "ENTITIES");
    let mut names = block_names.iter();
    for e in &d.entities {
        entity(&mut body, e, model, &mut || {
            names.next().cloned().unwrap_or_default()
        });
    }
    body.s(0, "ENDSEC");

    // --- Objets : dictionnaire racine et dictionnaire des groupes.
    body.s(0, "SECTION");
    body.s(2, "OBJECTS");
    let root = body.handle();
    let groups = body.handle();
    body.s(0, "DICTIONARY");
    body.h(5, root);
    body.pair(330, 0);
    body.s(100, "AcDbDictionary");
    body.pair(281, 1);
    body.s(3, "ACAD_GROUP");
    body.h(350, groups);
    body.s(0, "DICTIONARY");
    body.h(5, groups);
    body.h(330, root);
    body.s(100, "AcDbDictionary");
    body.pair(281, 1);
    body.s(0, "ENDSEC");
    body.s(0, "EOF");

    // --- En-tête, une fois toutes les poignées données.
    w.next = body.next;
    w.s(0, "SECTION");
    w.s(2, "HEADER");
    w.s(9, "$ACADVER");
    w.s(1, VERSION);
    w.s(9, "$DWGCODEPAGE");
    w.s(3, "ANSI_1252");
    w.s(9, "$INSBASE");
    w.point(10, [0.0, 0.0]);
    w.s(9, "$EXTMIN");
    w.point(10, [x0, y0]);
    w.s(9, "$EXTMAX");
    w.point(10, [x1, y1]);
    w.s(9, "$INSUNITS");
    w.pair(70, insunits);
    w.s(9, "$MEASUREMENT");
    w.pair(70, 1);
    w.s(9, "$LUNITS");
    w.pair(70, 2);
    w.s(9, "$HANDSEED");
    let seed = w.next;
    w.h(5, seed);
    w.s(0, "ENDSEC");
    w.s(0, "SECTION");
    w.s(2, "CLASSES");
    w.s(0, "ENDSEC");
    w.out.push_str(&body.out);
    w.out
}

// --- Lecture --------------------------------------------------------------------------------

/// Erreur de lecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DxfError {
    /// DXF binaire : non pris en charge.
    Binary,
    /// Fichier qui n'est pas un DXF ASCII lisible (`line` : ligne fautive, à partir de 1).
    Invalid { line: usize },
    /// Aucune section `ENTITIES`.
    NoEntities,
    /// Dessin trop gros une fois les blocs développés (plus de [`MAX_POINTS`] points ou de
    /// [`MAX_VISITS`] entités parcourues) : refusé avant d'épuiser la mémoire (S26.2/REQ-05).
    TooLarge,
}

impl DxfError {
    /// Raison, code stable.
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Binary => "binary_dxf",
            Self::Invalid { .. } => "unreadable_group_codes",
            Self::NoEntities => "no_entities_section",
            Self::TooLarge => "too_large",
        }
    }
}

/// Calque lu.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadLayer {
    pub name: String,
    /// Couleur RGB (couleur indexée de la palette de base, ou couleur vraie).
    pub color: Option<[u8; 3]>,
    /// Allumé et non gelé dans le fichier.
    pub visible: bool,
}

/// Trait lu, en mm.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// Indice dans [`Content::layers`].
    pub layer: usize,
    pub points: Vec<Point>,
    pub closed: bool,
}

/// Contenu lu d'un DXF.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    /// Version déclarée (`AC1027`…), si présente.
    pub version: Option<String>,
    /// Code `$INSUNITS` déclaré (0 : sans unité).
    pub insunits: Option<i32>,
    /// Facteur appliqué vers les mm.
    pub to_mm: f64,
    pub layers: Vec<ReadLayer>,
    pub paths: Vec<Path>,
    /// Entités converties en traits.
    pub entities: usize,
    /// Entités ignorées (textes, hachures, 3D…), par type.
    pub skipped: BTreeMap<String, usize>,
}

/// Millimètres par unité d'un code `$INSUNITS` ; `None` : sans unité ou inconnu.
pub fn insunits_to_mm(code: i32) -> Option<f64> {
    Some(match code {
        1 => 25.4,
        2 => 304.8,
        3 => 1_609_344.0,
        4 => 1.0,
        5 => 10.0,
        6 => 1000.0,
        7 => 1_000_000.0,
        8 => 0.000_025_4,
        9 => 0.025_4,
        10 => 914.4,
        14 => 100.0,
        _ => return None,
    })
}

/// Millimètres par unité nommée (`mm`, `cm`, `m`, `in`, `ft`).
pub fn unit_to_mm(name: &str) -> Option<f64> {
    Some(match name {
        "mm" => 1.0,
        "cm" => 10.0,
        "dm" => 100.0,
        "m" => 1000.0,
        "in" => 25.4,
        "ft" => 304.8,
        _ => return None,
    })
}

/// Couleur RGB d'une couleur indexée de base.
fn aci_rgb(n: i32) -> Option<[u8; 3]> {
    Some(match n.abs() {
        1 => [255, 0, 0],
        2 => [255, 255, 0],
        3 => [0, 255, 0],
        4 => [0, 255, 255],
        5 => [0, 0, 255],
        6 => [255, 0, 255],
        7 => [0, 0, 0],
        8 => [128, 128, 128],
        9 => [192, 192, 192],
        _ => return None,
    })
}

/// Paires (code, valeur) d'un DXF ASCII.
fn pairs(text: &str) -> Result<Vec<(i32, String)>, DxfError> {
    let mut lines = text.lines().enumerate();
    let mut out = Vec::new();
    while let Some((n, code)) = lines.next() {
        let code = code.trim();
        if code.is_empty() && out.is_empty() {
            continue;
        }
        let c: i32 = code
            .parse()
            .map_err(|_| DxfError::Invalid { line: n + 1 })?;
        let (_, value) = lines.next().ok_or(DxfError::Invalid { line: n + 2 })?;
        let v = value.trim_end_matches('\r');
        out.push((
            c,
            if c == 1 || c == 3 {
                v.to_owned()
            } else {
                v.trim().to_owned()
            },
        ));
        if c == 0 && v.trim() == "EOF" {
            break;
        }
    }
    Ok(out)
}

/// Entité brute : type et paires.
#[derive(Debug, Clone)]
struct Raw {
    kind: String,
    pairs: Vec<(i32, String)>,
}

impl Raw {
    fn get(&self, code: i32) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(c, _)| *c == code)
            .map(|(_, v)| v.as_str())
    }
    fn f(&self, code: i32) -> Option<f64> {
        self.get(code).and_then(|v| v.parse().ok())
    }
    fn fo(&self, code: i32, default: f64) -> f64 {
        self.f(code).unwrap_or(default)
    }
    fn i(&self, code: i32) -> Option<i32> {
        self.get(code).and_then(|v| v.parse().ok())
    }
    fn layer(&self) -> &str {
        self.get(8).unwrap_or("0")
    }
}

/// Découpe une suite de paires en entités (de `0 X` à la suivante).
fn split(pairs: &[(i32, String)]) -> Vec<Raw> {
    let mut out: Vec<Raw> = Vec::new();
    for (c, v) in pairs {
        if *c == 0 {
            out.push(Raw {
                kind: v.clone(),
                pairs: Vec::new(),
            });
        } else if let Some(last) = out.last_mut() {
            last.pairs.push((*c, v.clone()));
        }
    }
    out
}

/// Sections du fichier : nom → paires.
fn sections(pairs: &[(i32, String)]) -> BTreeMap<String, Vec<(i32, String)>> {
    let mut out = BTreeMap::new();
    let mut i = 0;
    while i < pairs.len() {
        if pairs[i] == (0, "SECTION".into()) {
            if let Some((2, name)) = pairs.get(i + 1) {
                let start = i + 2;
                let end = pairs[start..]
                    .iter()
                    .position(|p| *p == (0, "ENDSEC".into()))
                    .map_or(pairs.len(), |k| start + k);
                out.insert(name.clone(), pairs[start..end].to_vec());
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Transformation affine `[a, b, c, d, e, f]` : `x' = a·x + c·y + e`, `y' = b·x + d·y + f`.
type Affine = [f64; 6];
const IDENTITY: Affine = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn apply(t: &Affine, p: Point) -> Point {
    [
        t[0] * p[0] + t[2] * p[1] + t[4],
        t[1] * p[0] + t[3] * p[1] + t[5],
    ]
}

fn compose(outer: &Affine, inner: &Affine) -> Affine {
    [
        outer[0] * inner[0] + outer[2] * inner[1],
        outer[1] * inner[0] + outer[3] * inner[1],
        outer[0] * inner[2] + outer[2] * inner[3],
        outer[1] * inner[2] + outer[3] * inner[3],
        outer[0] * inner[4] + outer[2] * inner[5] + outer[4],
        outer[1] * inner[4] + outer[3] * inner[5] + outer[5],
    ]
}

/// Arc de centre `c`, rayon `r`, de `a0` à `a1` (radians, sens trigonométrique).
fn arc(c: Point, r: f64, a0: f64, a1: f64) -> Vec<Point> {
    let sweep = a1 - a0;
    let n = ((sweep.abs() / (std::f64::consts::PI / 24.0)).ceil() as usize).clamp(2, 96);
    (0..=n)
        .map(|i| {
            let a = a0 + sweep * i as f64 / n as f64;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// Points d'un segment de polyligne de `p` à `q` de renflement `bulge` (sans `q`).
fn bulge_points(p: Point, q: Point, bulge: f64) -> Vec<Point> {
    if bulge.abs() < 1e-9 {
        return vec![p];
    }
    let chord = (q[0] - p[0]).hypot(q[1] - p[1]);
    if chord < 1e-12 {
        return vec![p];
    }
    let theta = 4.0 * bulge.atan();
    let r = chord / (2.0 * (theta / 2.0).sin());
    let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
    let d = [(q[0] - p[0]) / chord, (q[1] - p[1]) / chord];
    let n = [-d[1], d[0]];
    let h = r * (theta / 2.0).cos();
    let c = [mid[0] + n[0] * h, mid[1] + n[1] * h];
    let a0 = (p[1] - c[1]).atan2(p[0] - c[0]);
    let mut pts = arc(c, r.abs(), a0, a0 + theta);
    pts.pop();
    pts
}

/// Points lus au plus, blocs développés (16 octets par point : 160 Mo).
pub const MAX_POINTS: usize = 10_000_000;
/// Entités parcourues au plus, blocs développés (insertions imbriquées en cascade).
pub const MAX_VISITS: usize = 5_000_000;

struct Reader<'a> {
    blocks: &'a BTreeMap<String, (Point, Vec<Raw>)>,
    layers: Vec<ReadLayer>,
    paths: Vec<Path>,
    entities: usize,
    /// Points gardés et entités parcourues, pour les limites [`MAX_POINTS`] et [`MAX_VISITS`].
    points: usize,
    visits: usize,
    too_large: bool,
    skipped: BTreeMap<String, usize>,
    to_mm: f64,
}

impl Reader<'_> {
    fn layer_index(&mut self, name: &str) -> usize {
        match self.layers.iter().position(|l| l.name == name) {
            Some(i) => i,
            None => {
                self.layers.push(ReadLayer {
                    name: name.to_owned(),
                    color: None,
                    visible: true,
                });
                self.layers.len() - 1
            }
        }
    }

    fn push(&mut self, layer: &str, t: &Affine, pts: Vec<Point>, closed: bool) {
        if pts.len() < 2 || self.too_large {
            return;
        }
        self.points += pts.len();
        if self.points > MAX_POINTS {
            self.too_large = true;
            return;
        }
        let k = self.to_mm;
        let points = pts
            .into_iter()
            .map(|p| {
                let q = apply(t, p);
                [q[0] * k, q[1] * k]
            })
            .collect();
        let layer = self.layer_index(layer);
        self.paths.push(Path {
            layer,
            points,
            closed,
        });
    }

    /// Entités `list` transformées par `t` ; `inherit` : calque des entités du calque « 0 »
    /// dans un bloc inséré.
    fn entities(&mut self, list: &[Raw], t: &Affine, inherit: Option<&str>, depth: usize) {
        let mut i = 0;
        while i < list.len() {
            self.visits += 1;
            if self.visits > MAX_VISITS {
                self.too_large = true;
            }
            if self.too_large {
                return;
            }
            let e = &list[i];
            let layer = match (e.layer(), inherit) {
                ("0", Some(parent)) => parent.to_owned(),
                (l, _) => l.to_owned(),
            };
            let xy = |cx: i32| [e.fo(cx, 0.0), e.fo(cx + 10, 0.0)];
            match e.kind.as_str() {
                "LINE" => {
                    self.push(&layer, t, vec![xy(10), xy(11)], false);
                    self.entities += 1;
                }
                "LWPOLYLINE" => {
                    let mut verts: Vec<(Point, f64)> = Vec::new();
                    let mut x = None;
                    for (c, v) in &e.pairs {
                        match c {
                            10 => x = v.parse::<f64>().ok(),
                            20 => {
                                if let (Some(px), Ok(py)) = (x.take(), v.parse::<f64>()) {
                                    verts.push(([px, py], 0.0));
                                }
                            }
                            42 => {
                                if let (Some(last), Ok(b)) = (verts.last_mut(), v.parse()) {
                                    last.1 = b;
                                }
                            }
                            _ => {}
                        }
                    }
                    let closed = e.i(70).unwrap_or(0) & 1 == 1;
                    self.push(&layer, t, bulged(&verts, closed), closed);
                    self.entities += 1;
                }
                "POLYLINE" => {
                    let flags = e.i(70).unwrap_or(0);
                    let mut verts = Vec::new();
                    let mut j = i + 1;
                    while j < list.len() && list[j].kind == "VERTEX" {
                        let v = &list[j];
                        verts.push(([v.fo(10, 0.0), v.fo(20, 0.0)], v.fo(42, 0.0)));
                        j += 1;
                    }
                    if j < list.len() && list[j].kind == "SEQEND" {
                        j += 1;
                    }
                    // Maillages et surfaces (16, 64) : ignorés.
                    if flags & (16 | 64) != 0 {
                        *self.skipped.entry("POLYLINE".into()).or_default() += 1;
                    } else {
                        let closed = flags & 1 == 1;
                        self.push(&layer, t, bulged(&verts, closed), closed);
                        self.entities += 1;
                    }
                    i = j;
                    continue;
                }
                "CIRCLE" => {
                    let mut pts = arc(xy(10), e.fo(40, 0.0), 0.0, std::f64::consts::TAU);
                    pts.pop();
                    self.push(&layer, t, pts, true);
                    self.entities += 1;
                }
                "ARC" => {
                    let a0 = e.fo(50, 0.0).to_radians();
                    let mut a1 = e.fo(51, 360.0).to_radians();
                    if a1 <= a0 {
                        a1 += std::f64::consts::TAU;
                    }
                    self.push(&layer, t, arc(xy(10), e.fo(40, 0.0), a0, a1), false);
                    self.entities += 1;
                }
                "ELLIPSE" => {
                    let c = xy(10);
                    let m = xy(11);
                    let ratio = e.fo(40, 1.0);
                    let (p0, mut p1) = (e.fo(41, 0.0), e.fo(42, std::f64::consts::TAU));
                    if p1 <= p0 {
                        p1 += std::f64::consts::TAU;
                    }
                    let minor = [-m[1] * ratio, m[0] * ratio];
                    let n = 72;
                    let pts: Vec<Point> = (0..=n)
                        .map(|k| {
                            let a = p0 + (p1 - p0) * f64::from(k) / f64::from(n);
                            [
                                c[0] + m[0] * a.cos() + minor[0] * a.sin(),
                                c[1] + m[1] * a.cos() + minor[1] * a.sin(),
                            ]
                        })
                        .collect();
                    let full = (p1 - p0 - std::f64::consts::TAU).abs() < 1e-6;
                    self.push(&layer, t, pts, full);
                    self.entities += 1;
                }
                "SPLINE" => {
                    // Points de passage s'il y en a, sinon points de contrôle.
                    let collect = |cx: i32| -> Vec<Point> {
                        let mut out = Vec::new();
                        let mut x = None;
                        for (c, v) in &e.pairs {
                            if *c == cx {
                                x = v.parse::<f64>().ok();
                            } else if *c == cx + 10 {
                                if let (Some(px), Ok(py)) = (x.take(), v.parse::<f64>()) {
                                    out.push([px, py]);
                                }
                            }
                        }
                        out
                    };
                    let fit = collect(11);
                    let pts = if fit.len() >= 2 { fit } else { collect(10) };
                    let closed = e.i(70).unwrap_or(0) & 1 == 1;
                    self.push(&layer, t, pts, closed);
                    self.entities += 1;
                }
                "INSERT" | "DIMENSION" if depth < 8 => {
                    let name = e.get(2).unwrap_or_default().to_owned();
                    if let Some((base, list)) = self.blocks.get(&name) {
                        let local = if e.kind == "INSERT" {
                            let (sx, sy) = (e.fo(41, 1.0), e.fo(42, 1.0));
                            let (s, c) = e.fo(50, 0.0).to_radians().sin_cos();
                            let ins = xy(10);
                            // ins + R·S·(p − base)
                            let rs = [c * sx, s * sx, -s * sy, c * sy];
                            [
                                rs[0],
                                rs[1],
                                rs[2],
                                rs[3],
                                ins[0] - (rs[0] * base[0] + rs[2] * base[1]),
                                ins[1] - (rs[1] * base[0] + rs[3] * base[1]),
                            ]
                        } else {
                            IDENTITY
                        };
                        let t2 = compose(t, &local);
                        let before = self.entities;
                        self.entities(list, &t2, Some(&layer), depth + 1);
                        // Une insertion compte pour une entité, quel que soit son contenu.
                        self.entities = before + 1;
                    } else {
                        *self.skipped.entry(e.kind.clone()).or_default() += 1;
                    }
                }
                "VERTEX" | "SEQEND" | "ATTRIB" => {}
                other => {
                    *self.skipped.entry(other.to_owned()).or_default() += 1;
                }
            }
            i += 1;
        }
    }
}

/// Points d'une polyligne à renflements (arcs développés).
fn bulged(verts: &[(Point, f64)], closed: bool) -> Vec<Point> {
    let mut out = Vec::new();
    for (k, (p, b)) in verts.iter().enumerate() {
        let next = if k + 1 < verts.len() {
            Some(verts[k + 1].0)
        } else if closed {
            verts.first().map(|v| v.0)
        } else {
            None
        };
        match next {
            Some(q) => out.extend(bulge_points(*p, q, *b)),
            None => out.push(*p),
        }
    }
    out
}

/// Lit un DXF ASCII ; `units` : mm par unité imposés (sinon ceux de `$INSUNITS`, sinon le mm).
pub fn read(bytes: &[u8], units: Option<f64>) -> Result<Content, DxfError> {
    // DXF binaire : sa sentinelle de 22 octets se termine par `\x1a\0` ; un DXF ASCII n'a
    // jamais d'octet nul.
    if bytes.iter().take(32).any(|&b| b == 0) {
        return Err(DxfError::Binary);
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t.to_owned(),
        // Anciennes versions : page de code (Latin-1 pour l'Europe de l'Ouest).
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let all = pairs(text)?;
    let secs = sections(&all);
    let header = secs.get("HEADER").cloned().unwrap_or_default();
    let var = |name: &str| -> Option<&str> {
        let k = header.iter().position(|(c, v)| *c == 9 && v == name)?;
        header.get(k + 1).map(|(_, v)| v.as_str())
    };
    let version = var("$ACADVER").map(str::to_owned);
    let insunits = var("$INSUNITS").and_then(|v| v.parse().ok());
    let to_mm = units
        .or_else(|| insunits.and_then(insunits_to_mm))
        .unwrap_or(1.0);
    // Calques déclarés.
    let mut layers = Vec::new();
    if let Some(tables) = secs.get("TABLES") {
        for r in split(tables).iter().filter(|r| r.kind == "LAYER") {
            let Some(name) = r.get(2) else { continue };
            let aci = r.i(62).unwrap_or(7);
            let color = r
                .i(420)
                .map(|c| [(c >> 16) as u8, (c >> 8) as u8, c as u8])
                .or_else(|| aci_rgb(aci));
            let frozen = r.i(70).unwrap_or(0) & 1 == 1;
            layers.push(ReadLayer {
                name: name.to_owned(),
                color,
                visible: aci >= 0 && !frozen,
            });
        }
    }
    // Blocs : nom → (point de base, entités).
    let mut blocks: BTreeMap<String, (Point, Vec<Raw>)> = BTreeMap::new();
    if let Some(b) = secs.get("BLOCKS") {
        let raws = split(b);
        let mut i = 0;
        while i < raws.len() {
            if raws[i].kind == "BLOCK" {
                let name = raws[i].get(2).unwrap_or_default().to_owned();
                let base = [raws[i].fo(10, 0.0), raws[i].fo(20, 0.0)];
                let end = raws[i..]
                    .iter()
                    .position(|r| r.kind == "ENDBLK")
                    .map_or(raws.len(), |k| i + k);
                blocks.insert(name, (base, raws[i + 1..end].to_vec()));
                i = end + 1;
            } else {
                i += 1;
            }
        }
    }
    let ents = secs.get("ENTITIES").ok_or(DxfError::NoEntities)?;
    let list = split(ents);
    let mut r = Reader {
        blocks: &blocks,
        layers,
        paths: Vec::new(),
        entities: 0,
        points: 0,
        visits: 0,
        too_large: false,
        skipped: BTreeMap::new(),
        to_mm,
    };
    // Entités de l'espace papier (67 = 1) laissées de côté : le fond est l'espace objet.
    let model: Vec<Raw> = list
        .into_iter()
        .filter(|e| e.i(67).unwrap_or(0) == 0)
        .collect();
    r.entities(&model, &IDENTITY, None, 0);
    if r.too_large {
        return Err(DxfError::TooLarge);
    }
    Ok(Content {
        version,
        insunits,
        to_mm,
        layers: r.layers,
        paths: r.paths,
        entities: r.entities,
        skipped: r.skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Drawing {
        Drawing {
            layers: vec![
                Layer {
                    name: "Murs".into(),
                    color: [0, 0, 0],
                    linetype: Linetype::Continuous,
                },
                Layer {
                    name: "Cotes".into(),
                    color: [0, 0, 255],
                    linetype: Linetype::Dashed,
                },
            ],
            entities: vec![
                Entity::Line {
                    layer: "Murs".into(),
                    a: [0.0, 0.0],
                    b: [5000.0, 0.0],
                },
                Entity::Polyline {
                    layer: "Murs".into(),
                    points: vec![[0.0, 0.0], [5000.0, 0.0], [5000.0, 200.0], [0.0, 200.0]],
                    closed: true,
                },
                Entity::Hatch {
                    layer: "Murs".into(),
                    boundary: vec![[0.0, 0.0], [5000.0, 0.0], [5000.0, 200.0], [0.0, 200.0]],
                    fill: Fill::Lines {
                        angle_deg: 45.0,
                        spacing: 75.0,
                        cross: true,
                    },
                },
                Entity::Text {
                    layer: "Cotes".into(),
                    text: "Séjour".into(),
                    at: [100.0, 100.0],
                    height: 125.0,
                    rotation_deg: 0.0,
                },
                Entity::Dimension {
                    layer: "Cotes".into(),
                    a: [0.0, 0.0],
                    b: [400.0, 0.0],
                    line: [[0.0, -500.0], [400.0, -500.0]],
                    text: "400".into(),
                    block: vec![Entity::Line {
                        layer: "Cotes".into(),
                        a: [0.0, -500.0],
                        b: [400.0, -500.0],
                    }],
                },
            ],
        }
    }

    #[test]
    fn ecriture_r2013_et_relecture() {
        let text = write(&sample());
        assert!(text.contains("$ACADVER\n  1\nAC1027\n"));
        assert!(text.contains("\n  0\nHATCH\n"));
        assert!(text.contains("\n  0\nDIMENSION\n"));
        assert!(text.contains("*D1"));
        let c = read(text.as_bytes(), None).unwrap();
        assert_eq!(c.version.as_deref(), Some(VERSION));
        assert_eq!(c.insunits, Some(4));
        let names: Vec<&str> = c.layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["0", "Murs", "Cotes"]);
        // Ligne, polyligne, cote (son bloc) ; texte et hachure ignorés.
        assert_eq!(c.entities, 3);
        assert_eq!(c.skipped.get("TEXT"), Some(&1));
        assert_eq!(c.skipped.get("HATCH"), Some(&1));
        assert_eq!(c.paths[0].points, vec![[0.0, 0.0], [5000.0, 0.0]]);
        // Poignées toutes différentes.
        let handles: Vec<&str> = text
            .split("\n  5\n")
            .skip(1)
            .map(|s| s.lines().next().unwrap())
            .collect();
        let set: std::collections::BTreeSet<&&str> = handles.iter().collect();
        assert_eq!(set.len(), handles.len());
    }

    #[test]
    fn unites_et_formes() {
        let dxf =
            "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n6\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
                   0\nLINE\n8\nA\n10\n0\n20\n0\n11\n5\n21\n0\n\
                   0\nCIRCLE\n8\nB\n10\n0\n20\n0\n40\n1\n\
                   0\nLWPOLYLINE\n8\nA\n90\n2\n70\n0\n10\n0\n20\n0\n42\n1\n10\n2\n20\n0\n\
                   0\nENDSEC\n0\nEOF\n";
        let c = read(dxf.as_bytes(), None).unwrap();
        assert_eq!(c.to_mm, 1000.0);
        assert_eq!(c.paths[0].points[1], [5000.0, 0.0]);
        assert!(c.paths[1].closed);
        // Demi-cercle d'un renflement de 1 : passe par (1, −1).
        let half = &c.paths[2].points;
        assert!(half
            .iter()
            .any(|p| (p[0] - 1000.0).abs() < 1.0 && (p[1] + 1000.0).abs() < 1.0));
        // Unités imposées.
        let c = read(dxf.as_bytes(), Some(10.0)).unwrap();
        assert_eq!(c.paths[0].points[1], [50.0, 0.0]);
        let mut binary = b"xxxxxxxxxxxxxxxxxx\r\n\x1a\0".to_vec();
        binary.extend_from_slice(&[0, 0]);
        assert_eq!(read(&binary, None), Err(DxfError::Binary));
        assert!(matches!(
            read(b"x\ny\n", None),
            Err(DxfError::Invalid { .. })
        ));
    }

    #[test]
    fn blocs_inseres() {
        let dxf = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nB\n10\n0\n20\n0\n\
                   0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n0\n0\nENDBLK\n0\nENDSEC\n\
                   0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\nMeubles\n2\nB\n10\n10\n20\n10\n41\n2\n42\n2\n50\n90\n\
                   0\nENDSEC\n0\nEOF\n";
        let c = read(dxf.as_bytes(), None).unwrap();
        assert_eq!(c.entities, 1);
        assert_eq!(c.layers[c.paths[0].layer].name, "Meubles");
        let p = c.paths[0].points[1];
        assert!(
            (p[0] - 10.0).abs() < 1e-9 && (p[1] - 12.0).abs() < 1e-9,
            "{p:?}"
        );
    }
}
