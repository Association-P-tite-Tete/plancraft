//! Tests de la story S03.6 : ouvertures libres, niches, linteaux (tableau « Vérification »).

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

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    l0: String,
    /// Mur sud de la boîte : (0, 0) → (4000, 0), 200 mm, 2500 mm de haut, intérieur à gauche.
    wall: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            l0,
            wall: String::new(),
        };
        let l0 = t.l0.clone();
        let out = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]],
                   "closed": true, "thickness": 200, "height": 2500}),
        );
        t.wall = out["wall_ids"][0].as_str().unwrap().to_owned();
        t
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    /// Ouverture libre 1200 × 2100 à 1000 mm du départ du mur sud, plus `extra`.
    fn free(&mut self, extra: Value) -> Result<Value, CommandError> {
        let mut input =
            json!({"wall_id": self.wall, "offset": 1000, "width": 1200, "height": 2100});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.exec("opening.free.place", input)
    }
    fn niche(&mut self, extra: Value) -> Result<Value, CommandError> {
        let mut input = json!({"wall_id": self.wall, "side": "left", "offset": 2600,
                               "width": 600, "height": 400, "sill": 1200, "depth": 100});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.exec("niche.place", input)
    }
    fn wall_outline(&mut self) -> Value {
        let wall = self.wall.clone();
        self.run("wall.list", json!({}))["walls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["wall_id"] == json!(wall))
            .unwrap()["outline"]
            .clone()
    }
}

fn area(poly: &Value) -> f64 {
    let p: Vec<[f64; 2]> = serde_json::from_value(poly.clone()).unwrap();
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

fn total_area(outline: &Value) -> f64 {
    outline.as_array().unwrap().iter().map(area).sum()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn lines_of<'a>(d: &'a Value, id: &str, kind: &str) -> Vec<&'a Value> {
    d["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["object_id"] == id && l["kind"] == kind)
        .collect()
}

fn u_extent(lines: &[&Value]) -> f64 {
    let us: Vec<f64> = lines
        .iter()
        .flat_map(|l| [l["a"][0].as_f64().unwrap(), l["b"][0].as_f64().unwrap()])
        .collect();
    us.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
        - us.iter().cloned().fold(f64::INFINITY, f64::min)
}

#[test]
fn req01_ouverture_libre_perce_le_mur() {
    let mut t = T::new();
    let before = total_area(&t.wall_outline());
    let out = t.free(json!({})).unwrap();
    assert!(close(out["area_m2"].as_f64().unwrap(), 2.52));
    let after = total_area(&t.wall_outline());
    // Percé sur toute l'épaisseur, sans menuiserie.
    assert!(close(before - after, 1200.0 * 200.0), "{before} {after}");
    let o = &t.run("opening.list", json!({}))["openings"][0];
    assert_eq!(o["kind"], "free");
    assert!(o["window_outline"].is_null());
    assert_eq!(o["sill"], 0.0);
}

#[test]
fn req02_forme_en_arc() {
    let mut t = T::new();
    let id = t.free(json!({"shape": "arch", "arch_rise": 300})).unwrap()["opening_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let o = &t.run("opening.list", json!({}))["openings"][0];
    assert_eq!(o["arch"]["rise"], 300.0);
    // Surface : 1200 × 1800 plus le segment (corde 1200, flèche 300 : rayon 750).
    let r: f64 = 750.0;
    let seg = r * r * ((r - 300.0) / r).acos() - (r - 300.0) * 600.0;
    assert!(close(
        o["area_m2"].as_f64().unwrap(),
        (1200.0 * 1800.0 + seg) / 1e6
    ));
    // Élévation : le contour de la baie suit l'arc (plus de 4 traits), sommet à 2100.
    let v = t.run(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    );
    let d = t.run("elevation.drawing", json!({"view_id": v["view_ids"][0]}))["drawing"].clone();
    let lines = lines_of(&d, &id, "visible");
    assert!(lines.len() > 20, "{}", lines.len());
    let zmax = lines
        .iter()
        .flat_map(|l| [l["a"][1].as_f64().unwrap(), l["b"][1].as_f64().unwrap()])
        .fold(f64::NEG_INFINITY, f64::max);
    assert!((zmax - 2100.0).abs() < 1.0, "{zmax}");
    // Plein cintre par défaut : flèche = demi-largeur ; flèche trop grande refusée.
    let w = t.wall.clone();
    let id2 = t
        .exec(
            "opening.free.place",
            json!({"wall_id": w, "offset": 2600, "width": 800, "height": 2000, "shape": "arch"}),
        )
        .unwrap()["opening_id"]
        .clone();
    let list = t.run("opening.list", json!({}));
    let o2 = list["openings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["opening_id"] == id2)
        .unwrap();
    assert_eq!(o2["arch"]["rise"], 400.0);
    let e = t.run_err(
        "opening.update",
        json!({"opening_id": id2, "arch_rise": 500}),
    );
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/arch/rise")
    );
}

impl T {
    fn run_err(&mut self, name: &str, input: Value) -> CommandError {
        self.exec(name, input).unwrap_err()
    }
}

#[test]
fn req03_niche_creuse_le_mur() {
    let mut t = T::new();
    let before = total_area(&t.wall_outline());
    let out = t.niche(json!({})).unwrap();
    let n = &t.run("niche.list", json!({}))["niches"][0];
    assert_eq!(n["niche_id"], out["niche_id"]);
    assert_eq!(n["depth"], 100.0);
    assert_eq!(n["remaining"], 100.0);
    // Creux de 100 mm sur 600 mm de large, côté intérieur.
    assert!(close(area(&n["outline"]), 600.0 * 100.0));
    let after = total_area(&t.wall_outline());
    assert!(close(before - after, 600.0 * 100.0), "{before} {after}");
    // Façade sud (extérieur) : la niche, creusée à l'intérieur, ne se voit pas.
    let id = out["niche_id"].as_str().unwrap().to_owned();
    let v = t.run(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    );
    let d = t.run("elevation.drawing", json!({"view_id": v["view_ids"][0]}))["drawing"].clone();
    assert!(lines_of(&d, &id, "visible").is_empty());
    // Coupe en travers : le mur coupé garde 100 mm au droit de la niche.
    let l0 = t.l0.clone();
    let s = t.run(
        "section.create",
        json!({"level_id": l0, "line": [[2900, -1000], [2900, 1000]], "look": "left"}),
    );
    let d = t.run("section.drawing", json!({"view_id": s["view_id"]}))["drawing"].clone();
    let w = t.wall.clone();
    let cut = lines_of(&d, &w, "cut");
    // Contour en L : plus de 4 traits.
    assert!(cut.len() > 4, "{}", cut.len());
    // Modification, suppression, annulation.
    t.run("niche.update", json!({"niche_id": id, "depth": 150}));
    assert_eq!(
        t.run("niche.list", json!({}))["niches"][0]["remaining"],
        50.0
    );
    t.run("history.undo", json!({}));
    assert_eq!(t.run("niche.list", json!({}))["niches"][0]["depth"], 100.0);
    t.run("niche.delete", json!({"niche_id": id}));
    assert!(t.run("niche.list", json!({}))["niches"]
        .as_array()
        .unwrap()
        .is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(
        t.run("niche.list", json!({}))["niches"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn req04_linteau_en_coupe_et_en_elevation() {
    let mut t = T::new();
    let id = t
        .free(json!({"lintel": {"height": 200, "bearing": 200}}))
        .unwrap()["opening_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let o = &t.run("opening.list", json!({}))["openings"][0];
    assert_eq!(o["lintel_length"], 1600.0);
    // Coupe le long du mur : linteau de 1600 mm en béton, de 2100 à 2300.
    let l0 = t.l0.clone();
    let s = t.run(
        "section.create",
        json!({"level_id": l0, "line": [[-500, 0], [4500, 0]], "look": "left"}),
    );
    let d = t.run("section.drawing", json!({"view_id": s["view_id"]}))["drawing"].clone();
    let cuts: Vec<&Value> = d["cuts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["object_id"] == id)
        .collect();
    assert!(!cuts.is_empty());
    assert!(cuts.iter().all(|c| c["material_id"] == "concrete"));
    let lintel = lines_of(&d, &id, "cut");
    assert!(close(u_extent(&lintel), 1600.0), "{}", u_extent(&lintel));
    // Le mur coupé est percé sous le linteau, sur la largeur de la baie.
    let w = t.wall.clone();
    let wall_lines = lines_of(&d, &w, "cut");
    assert!(wall_lines.iter().any(|l| {
        let (a, b) = (&l["a"], &l["b"]);
        close(a[1].as_f64().unwrap(), 0.0)
            && close(b[1].as_f64().unwrap(), 2100.0)
            && close(a[0].as_f64().unwrap(), b[0].as_f64().unwrap())
    }));
    // Élévation : linteau en traits cachés, 1600 mm.
    let v = t.run(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    );
    let d = t.run("elevation.drawing", json!({"view_id": v["view_ids"][0]}))["drawing"].clone();
    let hidden = lines_of(&d, &id, "hidden");
    assert_eq!(hidden.len(), 4);
    assert!(close(u_extent(&hidden), 1600.0));
    // Retrait du linteau.
    t.run(
        "opening.update",
        json!({"opening_id": id, "remove_lintel": true}),
    );
    assert!(t.run("opening.list", json!({}))["openings"][0]["lintel"].is_null());
}

#[test]
fn req05_metres_deduction_et_comptes() {
    let mut t = T::new();
    let w = t.wall.clone();
    let wall_area = |t: &mut T| -> f64 {
        let w = t.wall.clone();
        t.run("takeoff.compute", json!({"categories": ["wall_layer"]}))["lines"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["object_ids"].as_array().unwrap().contains(&json!(w)))
            .map(|l| l["quantity"].as_f64().unwrap())
            .sum()
    };
    let before = wall_area(&mut t);
    t.free(json!({"lintel": {"height": 200, "bearing": 200}}))
        .unwrap();
    t.niche(json!({"wall_id": w})).unwrap();
    let after = wall_area(&mut t);
    assert!(close(before - after, 2.52), "{before} {after}");
    let lines = t.run(
        "takeoff.compute",
        json!({"categories": ["free_opening", "lintel", "niche"]}),
    )["lines"]
        .clone();
    let sum = |c: &str| -> f64 {
        lines
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["category"] == c)
            .map(|l| l["quantity"].as_f64().unwrap())
            .sum()
    };
    assert_eq!(sum("free_opening"), 1.0);
    assert_eq!(sum("lintel"), 1.0);
    assert_eq!(sum("niche"), 1.0);
}

#[test]
fn req06_hors_mur() {
    let mut t = T::new();
    let e = t.free(json!({"offset": 3000})).unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    let e = t
        .free(json!({"height": 2400, "lintel": {"height": 200, "bearing": 200}}))
        .unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    let e = t.free(json!({"sill": 1000, "height": 1600})).unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    let e = t.niche(json!({"offset": 3600})).unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    let e = t.niche(json!({"sill": 2200})).unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    // Le mur raccourci ne peut plus porter l'ouverture.
    t.free(json!({})).unwrap();
    let w = t.wall.clone();
    let e = t
        .exec("wall.update", json!({"wall_id": w, "height": 2000}))
        .unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
}

#[test]
fn req07_niche_trop_profonde() {
    let mut t = T::new();
    let e = t.niche(json!({"depth": 200})).unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("niche_too_deep", "/depth")
    );
    t.niche(json!({"depth": 150})).unwrap();
    // Un mur aminci qui rendrait la niche traversante est refusé.
    let w = t.wall.clone();
    let e = t
        .exec("wall.update", json!({"wall_id": w, "thickness": 150}))
        .unwrap_err();
    assert_eq!(e.code, "niche_too_deep");
}

#[test]
fn chevauchement_annulation_rejeu() {
    let mut t = T::new();
    let id = t.free(json!({})).unwrap()["opening_id"].clone();
    // Niche dans la baie : refusée ; à côté : acceptée.
    let e = t.niche(json!({"offset": 1500})).unwrap_err();
    assert_eq!(e.code, "opening_overlap");
    // Une porte posée sur une niche est refusée.
    t.niche(json!({})).unwrap();
    let w = t.wall.clone();
    let e = t
        .exec(
            "door.place",
            json!({"wall_id": w, "offset": 2700, "width": 800, "height": 2000, "kind": "swing"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_overlap");
    // Ouverture libre : famille à part (pas de changement en porte).
    let e = t
        .exec("opening.update", json!({"opening_id": id, "kind": "swing"}))
        .unwrap_err();
    assert_eq!(e.path, "/kind");
    // Annulation et rétablissement de la pose.
    t.run("history.undo", json!({}));
    t.run("history.undo", json!({}));
    assert!(t.run("opening.list", json!({}))["openings"]
        .as_array()
        .unwrap()
        .is_empty());
    t.run("history.redo", json!({}));
    assert_eq!(
        t.run("opening.list", json!({}))["openings"][0]["opening_id"],
        id
    );
}
