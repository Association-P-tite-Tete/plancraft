//! Immeuble de 4 niveaux et 20 logements (S26.1/REQ-01) : projet de référence du banc d'édition
//! et de calcul. Construit par des commandes du registre (INV-1), sans hasard : deux exécutions
//! donnent le même fichier octet pour octet (REQ-02).
//!
//! Plan d'un niveau (21 × 20 m) : trois travées de 7 m au sud et au nord d'un couloir de 2 m ;
//! trois logements au sud, deux au nord, la troisième travée nord est la cage d'escalier et le
//! hall. Chaque logement a son entrée sur le couloir, une cloison jour/nuit avec une porte, deux
//! fenêtres, une cuisine (meubles bas, évier, alimentation et évacuation) et son électricité.

use serde_json::{json, Value};

use crate::{BenchEnv, Builder};

/// Niveaux de l'immeuble (rez-de-chaussée et trois étages).
pub const LEVELS: usize = 4;
/// Logements par niveau.
pub const DWELLINGS_PER_LEVEL: usize = 5;
/// Feuilles A1 exportées par le banc (REQ-08).
pub const SHEETS: usize = 8;

const BAY: i32 = 7000;
const BAYS: i32 = 3;
const DEPTH: i32 = 20000;
const CORRIDOR: (i32, i32) = (9000, 11000);

/// Logement : numéro de lot, niveau (rang), rectangle `[xmin, ymin, xmax, ymax]`.
struct Dwelling {
    number: String,
    level: usize,
    rect: [i32; 4],
}

fn dwellings() -> Vec<Dwelling> {
    let mut v = Vec::new();
    for level in 0..LEVELS {
        let mut n = 1;
        for k in 0..BAYS {
            v.push(Dwelling {
                number: format!("{}{:02}", level, n),
                level,
                rect: [k * BAY, 0, (k + 1) * BAY, CORRIDOR.0],
            });
            n += 1;
        }
        for k in 0..BAYS - 1 {
            v.push(Dwelling {
                number: format!("{}{:02}", level, n),
                level,
                rect: [k * BAY, CORRIDOR.1, (k + 1) * BAY, DEPTH],
            });
            n += 1;
        }
    }
    v
}

/// Centre de l'anneau extérieur d'un polygone de `room.list`.
fn centre(polygon: &Value) -> [f64; 2] {
    let ring = polygon[0].as_array().expect("anneau");
    let n = ring.len() as f64;
    let (sx, sy) = ring.iter().fold((0.0, 0.0), |(x, y), p| {
        (x + p[0].as_f64().unwrap(), y + p[1].as_f64().unwrap())
    });
    [sx / n, sy / n]
}

/// Immeuble de référence (REQ-01).
pub fn immeuble() -> Builder {
    let mut b = Builder::with_env("Immeuble 20 logements", BenchEnv::fixed());
    for i in 1..LEVELS {
        b.ok(
            "level.create",
            json!({"name": format!("R+{i}"), "kind": "storey", "storey_height": 2700, "floor_thickness": 220}),
        );
    }
    let outline: Vec<[i32; 2]> = (0..=BAYS)
        .map(|k| [k * BAY, 0])
        .chain((0..=BAYS).rev().map(|k| [k * BAY, DEPTH]))
        .collect();
    let corridor =
        |y: i32| -> Value { json!((0..=BAYS).map(|k| [k * BAY, y]).collect::<Vec<_>>()) };
    let levels: Vec<String> = (0..LEVELS).map(|i| b.level(i)).collect();
    for (i, level) in levels.iter().enumerate() {
        // Segments 0 à 2 : façade sud d'ouest en est ; 3 : pignon est ; 4 à 6 : façade nord
        // d'est en ouest ; 7 : pignon ouest. Intérieur à gauche du tracé.
        let ext = b.walls(level, json!(outline), true, 300);
        let cs = b.walls(level, corridor(CORRIDOR.0), false, 200);
        let cn = b.walls(level, corridor(CORRIDOR.1), false, 200);
        for k in 1..BAYS {
            b.walls(
                level,
                json!([[k * BAY, 0], [k * BAY, CORRIDOR.0]]),
                false,
                180,
            );
            b.walls(
                level,
                json!([[k * BAY, CORRIDOR.1], [k * BAY, DEPTH]]),
                false,
                180,
            );
        }
        if i == 0 {
            // Hall : porte d'entrée de l'immeuble dans la travée nord-est.
            b.door(&ext[4], 3000, 1400);
        }
        for k in 0..BAYS as usize {
            let x = k as i32 * BAY;
            // Logement sud k.
            b.door(&cs[k], 1000, 900);
            let c = b.walls(level, json!([[x, 4500], [x + BAY, 4500]]), false, 70);
            b.door(&c[0], 2500, 830);
            b.window(&ext[k], 1000, 1400, 1450, 950);
            b.window(&ext[k], 3000, 1400, 1450, 950);
            dwelling_fittings(&mut b, level, &ext[k], [x, 0], false);
            // Logement nord (la dernière travée nord est la cage d'escalier).
            if k + 1 < BAYS as usize {
                b.door(&cn[k], 1000, 900);
                let c = b.walls(level, json!([[x, 15500], [x + BAY, 15500]]), false, 70);
                b.door(&c[0], 2500, 830);
                let n = 6 - k;
                b.window(&ext[n], 1000, 1400, 1450, 950);
                b.window(&ext[n], 3000, 1400, 1450, 950);
                dwelling_fittings(&mut b, level, &ext[n], [x, DEPTH], true);
            }
        }
    }
    // Escaliers de la cage, d'un niveau au suivant.
    for w in levels.windows(2) {
        b.ok(
            "stair.create",
            json!({"from_level_id": w[0], "to_level_id": w[1], "shape": "straight", "origin": [15500, 12000], "direction_deg": 90.0, "width": 1000}),
        );
    }
    lots(&mut b);
    sheets(&mut b, &levels);
    // Division en logements locatifs : profil des contrôles de `rules.check`.
    b.ok("project.regulatory.set", json!({"profile": "rental"}));
    b
}

/// Cuisine, plomberie et électricité d'un logement le long de sa façade `facade` ; `corner` :
/// coin de la façade à l'ouest ; `north` : logement au nord (façade en y = 20 m).
fn dwelling_fittings(b: &mut Builder, level: &str, facade: &str, corner: [i32; 2], north: bool) {
    let [x, y0] = corner;
    // Coordonnée y à `d` mm de la façade, vers l'intérieur.
    let y = |d: i32| if north { y0 - d } else { y0 + d };
    // Le tracé nord va d'est en ouest : la cuisine, à l'est du logement, commence au début.
    let (from, to) = if north { (300, 2200) } else { (4800, 6700) };
    b.ok(
        "kitchen.run.create",
        json!({"wall_id": facade, "side": "left", "from": from, "to": to, "kind": "base"}),
    );
    let sink = [x + 5800, y(450)];
    b.ok(
        "plumb.fixture.place",
        json!({"level_id": level, "kind": "sink", "point": sink, "wall_id": facade}),
    );
    for (network, z) in [("cold", 500), ("hot", 500), ("waste", 400)] {
        b.ok(
            "plumb.pipe.create",
            json!({"level_id": level, "network": network, "points": [[x + 6700, y(300), z], [x + 6700, y(2000), z]]}),
        );
    }
    for (kind, p) in [
        ("socket", [x + 300, y(2500)]),
        ("socket", [x + 6700, y(2800)]),
        ("socket", [x + 300, y(6500)]),
        ("switch", [x + 1500, y(8500)]),
        ("ceiling_light", [x + 3500, y(2250)]),
        ("ceiling_light", [x + 3500, y(6750)]),
        ("smoke_detector", [x + 3500, y(5000)]),
    ] {
        b.device(level, kind, p);
    }
}

/// Lots : un logement par appartement, une partie commune (couloirs, cage d'escalier, hall).
fn lots(b: &mut Builder) {
    let rooms = b.ok("room.list", json!({}))["rooms"]
        .as_array()
        .expect("rooms")
        .clone();
    let levels: Vec<String> = (0..LEVELS).map(|i| b.level(i)).collect();
    let common = b.ok(
        "lot.create",
        json!({"number": "PC", "name": "Parties communes", "kind": "common_part"}),
    )["lot_id"]
        .clone();
    let mut common_rooms = Vec::new();
    let mut lots: Vec<(String, Vec<Value>)> = Vec::new();
    for d in dwellings() {
        let id = b.ok(
            "lot.create",
            json!({"number": d.number, "name": format!("Logement {}", d.number), "kind": "dwelling"}),
        )["lot_id"]
            .as_str()
            .expect("lot_id")
            .to_owned();
        let [x0, y0, x1, y1] = d.rect.map(f64::from);
        let inside: Vec<Value> = rooms
            .iter()
            .filter(|r| r["level_id"] == levels[d.level].as_str())
            .filter(|r| {
                let [cx, cy] = centre(&r["polygon"]);
                (x0..x1).contains(&cx) && (y0..y1).contains(&cy)
            })
            .map(|r| r["room_id"].clone())
            .collect();
        lots.push((id, inside));
    }
    let assigned: Vec<&Value> = lots.iter().flat_map(|(_, r)| r.iter()).collect();
    for r in &rooms {
        if !assigned.contains(&&r["room_id"]) {
            common_rooms.push(r["room_id"].clone());
        }
    }
    for (id, room_ids) in lots {
        b.ok(
            "lot.assign_rooms",
            json!({"lot_id": id, "room_ids": room_ids}),
        );
    }
    b.ok(
        "lot.assign_rooms",
        json!({"lot_id": common, "room_ids": common_rooms}),
    );
}

/// Huit feuilles A1 paysage : le plan de chaque niveau au 1:50 et au 1:100 (REQ-08).
fn sheets(b: &mut Builder, levels: &[String]) {
    for (i, level) in levels.iter().enumerate() {
        for scale in ["1:50", "1:100"] {
            let view = b.ok(
                "view.save",
                json!({"name": format!("Plan niveau {i} {scale}"), "level_id": level, "scale": scale}),
            )["view_id"]
                .clone();
            let sheet = b.ok(
                "sheet.create",
                json!({"name": format!("Niveau {i} {scale}"), "format": "A1", "orientation": "landscape"}),
            )["sheet_id"]
                .clone();
            b.ok(
                "viewport.add",
                json!({"sheet_id": sheet, "view_id": view, "rect_mm": [20, 20, 780, 540], "scale": scale, "center": [10500, 10000]}),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vingt_logements_numerotes() {
        let d = dwellings();
        assert_eq!(d.len(), LEVELS * DWELLINGS_PER_LEVEL);
        let mut n: Vec<_> = d.iter().map(|d| d.number.clone()).collect();
        n.dedup();
        assert_eq!(n.len(), 20);
    }
}

// --- Banc d'édition et de calcul (REQ-03 à REQ-11) --------------------------------------------

/// Opérations mesurées, dans l'ordre du rapport.
pub const OPERATIONS: [&str; 7] = [
    "wall.update",
    "history.undo",
    "surface.report",
    "takeoff.compute",
    "rules.check",
    "export.pdf",
    "project.tree",
];

/// Seuils en millisecondes, lus dans `crates/plancraft-bench/seuils.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct Seuils(pub std::collections::BTreeMap<String, f64>);

impl Seuils {
    /// Lit des lignes `"opération" = millisecondes` (commentaires `#`).
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut map = std::collections::BTreeMap::new();
        for (i, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let (k, v) = line
                .split_once('=')
                .ok_or_else(|| format!("ligne {} : « clé = valeur » attendu", i + 1))?;
            let k = k.trim().trim_matches('"').to_owned();
            let v: f64 = v
                .trim()
                .parse()
                .map_err(|_| format!("ligne {} : nombre attendu", i + 1))?;
            if !OPERATIONS.contains(&k.as_str()) {
                return Err(format!("ligne {} : opération inconnue {k}", i + 1));
            }
            map.insert(k, v);
        }
        for op in OPERATIONS {
            if !map.contains_key(op) {
                return Err(format!("seuil absent : {op}"));
            }
        }
        Ok(Self(map))
    }

    /// Seuils du dépôt.
    pub fn depot() -> Self {
        Self::parse(include_str!("../seuils.toml")).expect("seuils.toml")
    }

    pub fn get(&self, op: &str) -> f64 {
        self.0[op]
    }
}

/// Mesure d'une opération : médiane sur `runs` essais.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Mesure {
    pub operation: String,
    pub runs: usize,
    pub median_ms: f64,
    pub max_ms: f64,
}

fn mesure(op: &str, mut times: Vec<f64>) -> Mesure {
    times.sort_by(f64::total_cmp);
    Mesure {
        operation: op.to_owned(),
        runs: times.len(),
        median_ms: crate::median(&times),
        max_ms: times.last().copied().unwrap_or(0.0),
    }
}

fn chrono(f: impl FnOnce()) -> f64 {
    let t = std::time::Instant::now();
    f();
    t.elapsed().as_secs_f64() * 1000.0
}

/// Mur porteur déplacé par le banc : mur de couloir sud du premier étage, première travée.
pub fn mur_porteur(b: &Builder) -> (String, [f64; 2], [f64; 2]) {
    let level = &b.project().levels[1];
    let w = level
        .walls
        .iter()
        .find(|w| {
            let (s, e) = (w.start, w.end);
            (s[1] - f64::from(CORRIDOR.0)).abs() < 1.0 && (e[1] - f64::from(CORRIDOR.0)).abs() < 1.0
        })
        .expect("mur de couloir");
    (w.id.to_string(), w.start, w.end)
}

/// Exécute une opération du banc une fois (pour le profil, REQ-10).
pub fn une_fois(b: &mut Builder, op: &str) {
    match op {
        "wall.update" | "history.undo" => {
            let (id, s, e) = mur_porteur(b);
            b.ok(
                "wall.update",
                json!({"wall_id": id, "start": [s[0], s[1] + 100.0], "end": [e[0], e[1] + 100.0]}),
            );
            b.ok("history.undo", json!({}));
        }
        "export.pdf" => {
            let path = crate::work_dir().join("immeuble-a1.pdf");
            b.ok("export.pdf", json!({"path": path.to_str().unwrap()}));
        }
        "project.tree" => {
            b.ok(op, json!({"group_by": "room"}));
        }
        other => {
            b.ok(other, json!({}));
        }
    }
}

/// Objets du projet dont on mesure l'arbre (S24.22/REQ-11).
pub const TREE_OBJECTS: usize = 5000;

/// Mesure `project.tree` sur le niveau courant de l'immeuble répété jusqu'à [`TREE_OBJECTS`]
/// objets ; le projet est rendu tel quel.
pub fn mesurer_arbre(b: &mut Builder) -> Mesure {
    let doc = b.doc.clone();
    let before = b.project().clone();
    let count = |p: &plancraft_model::Project| -> usize {
        let per_level = |l| plancraft_commands::describe::level_objects(p, l).len();
        p.levels.iter().map(per_level).sum()
    };
    let (all, own) = (count(&before), before.levels.len());
    let p = &mut b.ws.doc_mut(&doc).expect("document").project;
    for _ in 0..TREE_OBJECTS.div_ceil(all).saturating_sub(1) {
        p.levels.extend_from_within(..own);
    }
    assert!(count(b.project()) >= TREE_OBJECTS);
    let times = (0..10)
        .map(|i| {
            let by = ["category", "room"][i % 2];
            chrono(|| drop(b.ok("project.tree", json!({"group_by": by}))))
        })
        .collect();
    b.ws.doc_mut(&doc).expect("document").project = before;
    mesure("project.tree", times)
}

/// Mesure les sept opérations (REQ-03 à REQ-08, S24.22/REQ-11).
pub fn mesurer(b: &mut Builder) -> Vec<Mesure> {
    let (id, s, e) = mur_porteur(b);
    let (mut update, mut undo) = (Vec::new(), Vec::new());
    for _ in 0..20 {
        update.push(chrono(|| {
            b.ok(
                "wall.update",
                json!({"wall_id": id, "start": [s[0], s[1] + 100.0], "end": [e[0], e[1] + 100.0]}),
            );
        }));
        undo.push(chrono(|| {
            b.ok("history.undo", json!({}));
        }));
    }
    let surface = (0..10)
        .map(|_| chrono(|| drop(b.ok("surface.report", json!({})))))
        .collect();
    // Premier calcul hors mesure : seuls les suivants, sans modification, sont mesurés.
    b.ok("takeoff.compute", json!({}));
    let takeoff = (0..5)
        .map(|_| chrono(|| drop(b.ok("takeoff.compute", json!({})))))
        .collect();
    let rules = (0..5)
        .map(|_| chrono(|| drop(b.ok("rules.check", json!({})))))
        .collect();
    let path = crate::work_dir().join("immeuble-a1.pdf");
    let export = vec![chrono(|| {
        let out = b.ok("export.pdf", json!({"path": path.to_str().unwrap()}));
        assert_eq!(out["pages"], SHEETS as u64, "{out}");
    })];
    vec![
        mesure("wall.update", update),
        mesure("history.undo", undo),
        mesure("surface.report", surface),
        mesure("takeoff.compute", takeoff),
        mesure("rules.check", rules),
        mesure("export.pdf", export),
        mesurer_arbre(b),
    ]
}

/// Opérations au-delà de leur seuil (REQ-09).
pub fn depassements<'a>(mesures: &'a [Mesure], seuils: &Seuils) -> Vec<&'a Mesure> {
    mesures
        .iter()
        .filter(|m| m.median_ms > seuils.get(&m.operation))
        .collect()
}

/// Tableau Markdown des médianes et des seuils.
pub fn rapport(mesures: &[Mesure], seuils: &Seuils) -> String {
    let mut s = String::from(
        "| Opération | Essais | Médiane (ms) | Max (ms) | Seuil (ms) | Verdict |\n| --- | --- | --- | --- | --- | --- |\n",
    );
    for m in mesures {
        let seuil = seuils.get(&m.operation);
        s.push_str(&format!(
            "| `{}` | {} | {:.1} | {:.1} | {:.0} | {} |\n",
            m.operation,
            m.runs,
            m.median_ms,
            m.max_ms,
            seuil,
            if m.median_ms > seuil {
                "dépassé"
            } else {
                "ok"
            }
        ));
    }
    s
}

/// Arrondit les nombres décimaux au millième : les fonctions trigonométriques des systèmes
/// peuvent différer au dernier bit, l'empreinte doit être la même sous Linux, Windows et macOS.
fn arrondir(v: &mut Value) {
    match v {
        Value::Number(n) if n.is_f64() => {
            let x = (n.as_f64().unwrap_or(0.0) * 1000.0).round() / 1000.0;
            *v = json!(if x == 0.0 { 0.0 } else { x });
        }
        Value::Array(a) => a.iter_mut().for_each(arrondir),
        Value::Object(o) => o.values_mut().for_each(arrondir),
        _ => {}
    }
}

/// Empreintes SHA-256 des sorties des commandes de calcul (REQ-11) : une optimisation ne doit
/// pas les changer. `recomputed` (catégories recalculées par le cache des métrés) est retiré.
pub fn empreintes(b: &mut Builder) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for op in [
        "surface.report",
        "takeoff.compute",
        "rules.check",
        "lot.report",
    ] {
        let mut v = b.ok(op, json!({}));
        if let Some(o) = v.as_object_mut() {
            o.remove("recomputed");
        }
        arrondir(&mut v);
        let bytes = serde_json::to_vec(&v).expect("JSON");
        out.insert(op.to_owned(), plancraft_model::sha256_hex(&bytes));
    }
    out
}

/// Profil de l'opération `op` (REQ-10) : échantillonnage à 999 Hz pendant au moins une seconde
/// de répétitions, écrit en piles repliées (`profil-<op>.folded`, une pile par ligne suivie de
/// son nombre d'échantillons) dans le dossier du banc. `None` hors Unix.
pub fn profil(b: &mut Builder, op: &str) -> Option<std::path::PathBuf> {
    #[cfg(unix)]
    {
        use std::fmt::Write as _;
        let guard = pprof::ProfilerGuardBuilder::default()
            .frequency(999)
            .build()
            .ok()?;
        let t = std::time::Instant::now();
        let mut n = 0;
        while n < 3 || t.elapsed() < std::time::Duration::from_secs(1) {
            une_fois(b, op);
            n += 1;
        }
        let report = guard.report().build().ok()?;
        let mut folded = String::new();
        for (frames, count) in &report.data {
            let stack: Vec<String> = frames
                .frames
                .iter()
                .rev()
                .map(|f| f.first().map_or_else(|| "?".to_owned(), |s| s.name()))
                .collect();
            let _ = writeln!(folded, "{} {count}", stack.join(";"));
        }
        let path = crate::work_dir().join(format!("profil-{op}.folded"));
        std::fs::write(&path, folded).ok()?;
        Some(path)
    }
    #[cfg(not(unix))]
    {
        let _ = (b, op);
        None
    }
}
