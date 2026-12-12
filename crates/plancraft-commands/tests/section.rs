//! S06.4 : commandes de coupe (création, coupe brisée, parties coupées par couche, vu au-delà,
//! niveaux, mise à jour, ligne invalide, annulation).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
}

/// Type de mur de la bibliothèque : parpaing 20, laine minérale 100, plaque 12,5.
const PARPAING_DOUBLAGE: &str = "0193d2a0-0000-7000-8000-000000000002";
/// Type de plancher de la bibliothèque : carrelage, chape, dalle béton.
const DALLE_CHAPE: &str = "0193d2a1-0000-7000-8000-000000000002";

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    level: String,
    walls: Vec<String>,
}

impl T {
    /// Maison 8 × 6 m (murs sud, est, nord, ouest) en parpaing doublé, une fenêtre 120 × 125
    /// allège 95 à 2 m du départ du mur sud, un étage R+1.
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            level: level.clone(),
            walls: Vec::new(),
        };
        let walls: Vec<String> = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        t.ok(
            "wall.set_type",
            json!({"wall_ids": walls, "walltype_id": PARPAING_DOUBLAGE}),
        );
        t.walls = walls;
        t.ok(
            "window.place",
            json!({"wall_id": t.walls[0], "offset": 2000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
        );
        t.ok(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        );
        t
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    /// Coupe le long de `line`, regardant à gauche ; renvoie son identifiant de vue.
    fn section(&mut self, line: Value, extra: Value) -> Value {
        let mut input = json!({"level_id": self.level, "line": line, "look": "left"});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.ok("section.create", input)["view_id"].clone()
    }

    fn drawing(&mut self, view: &Value) -> Value {
        self.ok("section.drawing", json!({"view_id": view}))["drawing"].clone()
    }

    fn window(&self) -> String {
        self.ws.docs[&self.doc].project.levels[0].walls[0].openings[0]
            .id
            .to_string()
    }

    fn slab(&self) -> String {
        self.ws.docs[&self.doc].project.levels[0].slabs[0]
            .id
            .to_string()
    }
}

fn cuts_of<'a>(d: &'a Value, id: &str) -> Vec<&'a Value> {
    d["cuts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["object_id"] == id)
        .collect()
}

fn lines_of<'a>(d: &'a Value, id: &str, kind: &str) -> Vec<&'a Value> {
    d["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["object_id"] == id && l["kind"] == kind)
        .collect()
}

fn materials(cuts: &[&Value]) -> Vec<String> {
    let mut m: Vec<String> = cuts
        .iter()
        .map(|c| c["material_id"].as_str().unwrap_or("-").to_owned())
        .collect();
    m.sort();
    m.dedup();
    m
}

/// Coordonnées `u` extrêmes de traits ou de parties.
fn u_range(pts: impl Iterator<Item = [f64; 2]>) -> [f64; 2] {
    pts.fold([f64::INFINITY, f64::NEG_INFINITY], |r, q| {
        [r[0].min(q[0]), r[1].max(q[0])]
    })
}

fn pt(v: &Value) -> [f64; 2] {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()]
}

#[test]
fn req01_ligne_de_coupe() {
    let mut t = T::new();
    // Ligne nord-sud au milieu de la maison, regard vers l'ouest.
    let view = t.section(json!([[4000, -1000], [4000, 7000]]), json!({}));
    let list = t.ok("section.list", json!({}));
    let s = &list["sections"][0];
    assert_eq!(s["id"], view);
    assert_eq!(s["name"], "A");
    assert_eq!(s["look"], "left");
    assert_eq!(s["scale"], 50);
    assert_eq!(s["level_id"], t.level.as_str());
    let out = t.ok("section.drawing", json!({"view_id": view}));
    assert_eq!(out["name"], "A");
    assert_eq!(out["scale"], "1:50");
    let d = &out["drawing"];
    // Murs sud et nord coupés, plancher du rez-de-chaussée coupé.
    assert!(!cuts_of(d, &t.walls[0]).is_empty(), "{d}");
    assert!(!cuts_of(d, &t.walls[2]).is_empty());
    assert!(!cuts_of(d, &t.slab()).is_empty());
    // Murs est et ouest : parallèles au plan, pas coupés.
    assert!(cuts_of(d, &t.walls[1]).is_empty());
    assert!(cuts_of(d, &t.walls[3]).is_empty());
    // u depuis le début de la ligne (regard vers l'ouest : la droite de l'observateur est au
    // nord, le mur sud est à gauche) : mur sud vers u = 1000, mur nord vers u = 7000.
    let south = u_range(
        cuts_of(d, &t.walls[0])
            .iter()
            .flat_map(|c| c["polygon"].as_array().unwrap().iter().map(pt)),
    );
    assert!(south[0] > 500.0 && south[1] < 1500.0, "{south:?}");
    let north = u_range(
        cuts_of(d, &t.walls[2])
            .iter()
            .flat_map(|c| c["polygon"].as_array().unwrap().iter().map(pt)),
    );
    assert!(north[0] > 6500.0 && north[1] < 7500.0, "{north:?}");
    // Deuxième coupe : lettre suivante.
    t.section(json!([[0, 3000], [8000, 3000]]), json!({}));
    let names: Vec<String> = t.ok("section.list", json!({}))["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["A", "B"]);
}

#[test]
fn req02_coupe_brisee() {
    let mut t = T::new();
    // Plan sud à x = 2500 (à travers la fenêtre), décrochement, plan nord à x = 5500.
    let line = json!([[2500, -1000], [2500, 3000], [5500, 3000], [5500, 7000]]);
    let view = t.section(line, json!({}));
    let d = t.drawing(&view);
    let w = t.window();
    // Le plan sud traverse la fenêtre : vitrage coupé, mur sud percé sous l'allège et au-dessus
    // du linteau.
    assert_eq!(lines_of(&d, &w, "visible").len(), 1, "{d}");
    let south: Vec<[f64; 2]> = cuts_of(&d, &t.walls[0])
        .iter()
        .flat_map(|c| c["polygon"].as_array().unwrap().iter().map(pt))
        .collect();
    assert!(south.iter().any(|q| (q[1] - 950.0).abs() < 1e-6));
    assert!(south.iter().any(|q| (q[1] - 2200.0).abs() < 1e-6));
    assert!(south
        .iter()
        .all(|q| q[1] <= 950.0 + 1e-6 || q[1] >= 2200.0 - 1e-6));
    // Le plan nord coupe le mur nord.
    assert!(!cuts_of(&d, &t.walls[2]).is_empty());
    // Une coupe droite à x = 5500 ne traverse pas la fenêtre.
    let straight = t.section(json!([[5500, -1000], [5500, 7000]]), json!({}));
    let d2 = t.drawing(&straight);
    assert!(lines_of(&d2, &w, "visible").is_empty());
}

#[test]
fn req03_req04_coupe_par_couche() {
    let mut t = T::new();
    let view = t.section(json!([[4000, -1000], [4000, 7000]]), json!({}));
    let d = t.drawing(&view);
    let south = cuts_of(&d, &t.walls[0]);
    // Une partie par couche : parpaing, laine minérale, plaque de plâtre.
    assert_eq!(
        materials(&south),
        ["concrete_block", "mineral_wool", "plasterboard"]
    );
    let thick: Vec<f64> = south
        .iter()
        .map(|c| c["thickness"].as_f64().unwrap())
        .collect();
    assert!(thick.iter().any(|x| (x - 200.0).abs() < 1e-6), "{thick:?}");
    assert!(thick.iter().any(|x| (x - 100.0).abs() < 1e-6));
    assert!(thick.iter().any(|x| (x - 12.5).abs() < 1e-6));
    // Contour en trait fort.
    // Contour en trait fort (le pied du mur est le dessus du plancher, tracé une fois).
    assert!(lines_of(&d, &t.walls[0], "cut").len() >= 3);
    assert!(lines_of(&d, &t.slab(), "cut").len() >= 4);
}

#[test]
fn req05_vu_jusqu_a_la_profondeur() {
    let mut t = T::new();
    // Cloison à 1 m derrière le plan de coupe (regard vers l'ouest), mur ouest à 3,8 m.
    let partition = t.ok(
        "wall.create",
        json!({"level_id": t.level, "points": [[3000, 1000], [3000, 3000]], "thickness": 100}),
    )["wall_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let west = t.walls[3].clone();
    let line = json!([[4000, -1000], [4000, 7000]]);
    let all = t.section(line.clone(), json!({}));
    let d = t.drawing(&all);
    assert!(!lines_of(&d, &partition, "visible").is_empty(), "{d}");
    assert!(!lines_of(&d, &west, "visible").is_empty());
    let near = t.section(line, json!({"depth": 3000}));
    let d = t.drawing(&near);
    assert!(!lines_of(&d, &partition, "visible").is_empty());
    assert!(lines_of(&d, &west, "visible").is_empty(), "{d}");
    // Rien de ce qui est devant le plan (côté est) n'est dessiné en vu.
    let east = t.walls[1].clone();
    assert!(lines_of(&d, &east, "visible").is_empty());
}

#[test]
fn req06_traits_de_niveau() {
    let mut t = T::new();
    let view = t.section(json!([[4000, -1000], [4000, 7000]]), json!({}));
    let d = t.drawing(&view);
    let texts: Vec<&str> = d["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["±0,00", "+2,70"]);
    let levels: Vec<f64> = d["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "level")
        .map(|l| l["a"][1].as_f64().unwrap())
        .collect();
    assert_eq!(levels, [0.0, 2700.0]);
}

#[test]
fn req08_plancher_modifie_coupe_a_jour() {
    let mut t = T::new();
    let view = t.section(json!([[4000, -1000], [4000, 7000]]), json!({}));
    let slab = t.slab();
    let before = t.drawing(&view);
    assert_eq!(materials(&cuts_of(&before, &slab)), ["-"]);
    t.ok(
        "slab.update",
        json!({"slab_id": slab, "floortype_id": DALLE_CHAPE}),
    );
    let after = t.drawing(&view);
    assert_eq!(
        materials(&cuts_of(&after, &slab)),
        ["concrete", "screed", "tile"]
    );
    // Dessous du plancher : 260 mm sous le sol fini.
    let zmin = cuts_of(&after, &slab)
        .iter()
        .flat_map(|c| c["polygon"].as_array().unwrap().iter().map(pt))
        .map(|q| q[1])
        .fold(f64::INFINITY, f64::min);
    assert!((zmin + 260.0).abs() < 1e-6, "{zmin}");
    // Mur déplacé : la coupe suit.
    t.ok(
        "wall.update",
        json!({"wall_id": t.walls[2], "start": [8000, 7000], "end": [0, 7000]}),
    );
    let moved = t.drawing(&view);
    let north = u_range(
        cuts_of(&moved, &t.walls[2])
            .iter()
            .flat_map(|c| c["polygon"].as_array().unwrap().iter().map(pt)),
    );
    assert!(north[0] > 7500.0, "{north:?}");
}

#[test]
fn req09_ligne_invalide() {
    let mut t = T::new();
    let level = t.level.clone();
    for line in [json!([[0, 0]]), json!([[0, 0], [0.5, 0]]), json!([])] {
        let e = t
            .run(
                "section.create",
                json!({"level_id": level, "line": line, "look": "left"}),
            )
            .unwrap_err();
        assert_eq!(e.code, "invalid_section_line", "{line}");
        assert_eq!(e.path, "/line");
    }
    let e = t
        .run(
            "section.create",
            json!({"level_id": "01a24f84-4c00-7000-8000-0000000000ff", "line": [[0, 0], [1000, 0]], "look": "left"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let view = t.section(json!([[0, 3000], [8000, 3000]]), json!({}));
    let e = t
        .run(
            "section.update",
            json!({"view_id": view, "line": [[1, 1], [1, 1]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_section_line");
    assert!(t.ws.docs[&t.doc].project.sections.len() == 1);
}

#[test]
fn mise_a_jour_suppression_annulation_rejeu() {
    let mut t = T::new();
    let view = t.section(json!([[4000, -1000], [4000, 7000]]), json!({}));
    t.ok(
        "section.update",
        json!({"view_id": view, "look": "right", "depth": 2000, "name": "AA", "scale": 100, "line": [[2500, -1000], [2500, 7000]]}),
    );
    let s = t.ok("section.list", json!({}))["sections"][0].clone();
    assert_eq!(s["look"], "right");
    assert_eq!(s["depth"], 2000.0);
    assert_eq!(s["name"], "AA");
    assert_eq!(s["scale"], 100);
    assert_eq!(s["line"][0], json!([2500.0, -1000.0]));
    t.ok("section.update", json!({"view_id": view, "depth": null}));
    assert!(t.ok("section.list", json!({}))["sections"][0]
        .get("depth")
        .is_none());
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    let s = t.ok("section.list", json!({}))["sections"][0].clone();
    assert_eq!(s["name"], "A");
    assert_eq!(s["look"], "left");
    // Nom déjà pris.
    t.section(json!([[0, 3000], [8000, 3000]]), json!({}));
    let e = t
        .run("section.update", json!({"view_id": view, "name": "B"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    // Suppression, vue introuvable, annulation.
    t.ok("section.delete", json!({"view_id": view}));
    let e = t
        .run("section.drawing", json!({"view_id": view}))
        .unwrap_err();
    assert_eq!(e.code, "view_not_found");
    t.ok("history.undo", json!({}));
    t.ok("section.drawing", json!({"view_id": view}));
    // Annuler la création retire la coupe ; rétablir la remet avec le même identifiant.
    t.ok("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.sections.len(), 1);
    t.ok("history.redo", json!({}));
    let ids: Vec<String> = t.ws.docs[&t.doc]
        .project
        .sections
        .iter()
        .map(|s| s.id.to_string())
        .collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&view.as_str().unwrap().to_owned()));
}

/// Coupe à travers un escalier : marches coupées en profil, planchers et murs coupés.
#[test]
fn coupe_a_travers_l_escalier() {
    let mut t = T::new();
    let levels = t.ok("level.list", json!({}));
    let upper = levels["levels"][1]["level_id"].clone();
    let st = t.ok(
        "stair.create",
        json!({"from_level_id": t.level, "to_level_id": upper, "shape": "straight", "origin": [1000, 1000], "direction_deg": 0, "width": 900}),
    );
    let stair = st["stair_id"].as_str().unwrap().to_owned();
    let risers = st["risers"].as_u64().unwrap() as usize;
    // Ligne le long de la volée, regard vers le nord.
    let view = t.ok(
        "section.create",
        json!({"level_id": t.level, "line": [[8500, 600], [-500, 600]], "look": "right"}),
    )["view_id"]
        .clone();
    let d = t.drawing(&view);
    let cut = cuts_of(&d, &stair);
    assert_eq!(cut.len(), 1, "{d}");
    // Profil en marches : un dessus et une contremarche par marche coupée.
    assert!(
        lines_of(&d, &stair, "cut").len() >= 2 * (risers - 1),
        "{}",
        lines_of(&d, &stair, "cut").len()
    );
    // Point le plus haut : dernière marche, une hauteur sous l'arrivée.
    let ztop = cut[0]["polygon"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| pt(q)[1])
        .fold(f64::NEG_INFINITY, f64::max);
    let h = st["riser_height"].as_f64().unwrap();
    assert!((ztop - (2700.0 - h)).abs() < 1e-6, "{ztop}");
}
