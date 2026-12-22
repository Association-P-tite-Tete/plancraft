//! Tests de la story S03.11 : scinder, joindre, prolonger, décaler les murs (tableau
//! « Vérification »).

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
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Murs", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        Self { reg, ws, doc, l0 }
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if input.get("doc").is_none() {
            input["doc"] = self.doc.clone().into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    fn err(&mut self, name: &str, input: Value) -> String {
        let before = self.project();
        let e = self.exec(name, input).expect_err(name);
        assert_eq!(self.project(), before, "{name} a modifié le projet");
        e.code.to_string()
    }
    fn walls(&mut self, points: Value, closed: bool, thickness: f64) -> Vec<String> {
        let l0 = self.l0.clone();
        let out = self.run(
            "wall.create",
            json!({"level_id": l0, "points": points, "closed": closed,
                   "thickness": thickness, "height": 2500}),
        );
        out["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }
    fn wall1(&mut self, a: [f64; 2], b: [f64; 2]) -> String {
        self.walls(json!([a, b]), false, 200.0).remove(0)
    }
    fn door(&mut self, wall: &str, offset: f64) -> String {
        self.run(
            "door.place",
            json!({"wall_id": wall, "kind": "swing", "offset": offset, "width": 900,
                   "height": 2100, "frame": 0}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn window(&mut self, wall: &str, offset: f64) -> String {
        self.run(
            "window.place",
            json!({"wall_id": wall, "offset": offset, "width": 1200, "height": 1250,
                   "sill": 950, "kind": "double", "frame": 0}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn project(&self) -> Value {
        serde_json::to_value(&self.ws.docs[&self.doc].project).unwrap()
    }
    fn wall(&self, id: &str) -> Value {
        self.project()["levels"][0]["walls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("mur {id}"))
    }
    fn has_wall(&self, id: &str) -> bool {
        self.project()["levels"][0]["walls"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["id"] == id)
    }
    fn rooms(&mut self) -> Vec<Value> {
        let l0 = self.l0.clone();
        self.run("room.list", json!({"level_id": l0}))["rooms"]
            .as_array()
            .unwrap()
            .clone()
    }
}

fn length(w: &Value) -> f64 {
    let (s, e) = (&w["start"], &w["end"]);
    (e[0].as_f64().unwrap() - s[0].as_f64().unwrap())
        .hypot(e[1].as_f64().unwrap() - s[1].as_f64().unwrap())
}

fn close(v: &Value, x: f64) -> bool {
    (v.as_f64().unwrap() - x).abs() < 0.01
}

fn pt(v: &Value) -> [f64; 2] {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()]
}

fn area(poly: &Value) -> f64 {
    let ring = poly[0].as_array().unwrap();
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (pt(&ring[i]), pt(&ring[(i + 1) % n]));
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

#[test]
fn req01_req02_scinder_et_repartir_les_baies() {
    let mut t = T::new();
    let w = t.wall1([0.0, 0.0], [6000.0, 0.0]);
    let d1 = t.door(&w, 500.0);
    let d2 = t.door(&w, 4000.0);
    let out = t.run("wall.split", json!({"wall_id": w, "at": 2500}));
    let ids: Vec<String> = out["wall_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids[0], w, "le premier morceau garde l'identifiant");
    let (a, b) = (t.wall(&ids[0]), t.wall(&ids[1]));
    assert!((length(&a) - 2500.0).abs() < 0.01);
    assert!((length(&b) - 3500.0).abs() < 0.01);
    for k in ["thickness", "height", "alignment", "category"] {
        assert_eq!(a[k], b[k], "{k}");
    }
    assert_eq!(a["openings"][0]["id"], d1);
    assert_eq!(b["openings"][0]["id"], d2);
    assert!(close(&b["openings"][0]["offset"], 1500.0));
}

#[test]
fn req03_coupe_dans_une_baie() {
    let mut t = T::new();
    let w = t.wall1([0.0, 0.0], [6000.0, 0.0]);
    t.window(&w, 2000.0);
    assert_eq!(
        t.err("wall.split", json!({"wall_id": w, "at": 2500})),
        "split_through_opening"
    );
    assert_eq!(
        t.err("wall.split", json!({"wall_id": w, "at": 6000})),
        "split_out_of_range"
    );
}

#[test]
fn req04_joindre_deux_murs() {
    let mut t = T::new();
    let a = t.wall1([0.0, 0.0], [3000.0, 0.0]);
    // Second mur tracé à l'envers : la jonction compare des droites, pas des sens.
    let b = t.wall1([6000.0, 0.0], [3000.0, 0.0]);
    let da = t.door(&a, 1000.0);
    let db = t.door(&b, 500.0);
    let out = t.run("wall.join", json!({"wall_ids": [a, b]}));
    assert_eq!(out["wall_id"], a);
    assert!(!t.has_wall(&b));
    let w = t.wall(&a);
    assert!((length(&w) - 6000.0).abs() < 0.01);
    let doors = w["openings"].as_array().unwrap();
    assert_eq!(doors.len(), 2);
    assert_eq!(doors[0]["id"], da);
    assert!(close(&doors[0]["offset"], 1000.0));
    // Porte de B à 500 mm de son départ (x = 6000) : bord de 5500 à 4600, donc offset 4600.
    assert_eq!(doors[1]["id"], db);
    assert!(close(&doors[1]["offset"], 4600.0));
    assert_eq!(doors[1]["hinge_side"], "end");
}

#[test]
fn req05_req06_jonction_refusee() {
    let mut t = T::new();
    let a = t.wall1([0.0, 0.0], [3000.0, 0.0]);
    let r = 2f64.to_radians();
    let b = t.wall1([3000.0, 0.0], [3000.0 + 3000.0 * r.cos(), 3000.0 * r.sin()]);
    assert_eq!(
        t.err("wall.join", json!({"wall_ids": [a, b]})),
        "walls_not_aligned"
    );
    let c = t
        .walls(json!([[0, 1000], [3000, 1000]]), false, 200.0)
        .remove(0);
    let d = t
        .walls(json!([[3000, 1000], [6000, 1000]]), false, 150.0)
        .remove(0);
    assert_eq!(
        t.err("wall.join", json!({"wall_ids": [c, d]})),
        "walls_differ"
    );
    let e = t.wall1([0.0, 2000.0], [3000.0, 2000.0]);
    let f = t.wall1([4000.0, 2000.0], [6000.0, 2000.0]);
    assert_eq!(
        t.err("wall.join", json!({"wall_ids": [e, f]})),
        "walls_not_touching"
    );
}

#[test]
fn req07_req08_req09_prolonger() {
    let mut t = T::new();
    let target = t.wall1([5000.0, -2000.0], [5000.0, 2000.0]);
    let w = t.wall1([0.0, 0.0], [4200.0, 0.0]);
    let out = t.run("wall.extend", json!({"wall_id": w, "to_wall_id": target}));
    assert_eq!(pt(&out["end"]), [5000.0, 0.0]);
    assert_eq!(pt(&out["start"]), [0.0, 0.0]);
    // Parallèle : pas d'intersection.
    let p = t.wall1([0.0, 1000.0], [3000.0, 1000.0]);
    let q = t.wall1([0.0, 1500.0], [3000.0, 1500.0]);
    assert_eq!(
        t.err("wall.extend", json!({"wall_id": p, "to_wall_id": q})),
        "no_intersection"
    );
    // Dépasse la cible de 300 mm : raccourci.
    let over = t.wall1([0.0, -1000.0], [5300.0, -1000.0]);
    t.run(
        "wall.extend",
        json!({"wall_id": over, "to_wall_id": target}),
    );
    assert!((length(&t.wall(&over)) - 5000.0).abs() < 0.01);
}

#[test]
fn req07_prolonger_par_le_depart_garde_les_baies_en_place() {
    let mut t = T::new();
    let target = t.wall1([0.0, -2000.0], [0.0, 2000.0]);
    let w = t.wall1([800.0, 0.0], [5000.0, 0.0]);
    t.door(&w, 1000.0);
    t.run("wall.extend", json!({"wall_id": w, "to_wall_id": target}));
    let wall = t.wall(&w);
    assert_eq!(pt(&wall["start"]), [0.0, 0.0]);
    assert!(close(&wall["openings"][0]["offset"], 1800.0));
}

#[test]
fn req10_req11_decaler_une_facade() {
    let mut t = T::new();
    // Façade en U tracée dans le sens trigonométrique (extérieur à droite).
    let ids = t.walls(
        json!([[4000, 0], [4000, 3000], [0, 3000], [0, 0]]),
        false,
        200.0,
    );
    // Refends raccordés : un en T sur le mur nord, un au sommet nord-est.
    let refend = t.wall1([2000.0, 0.0], [2000.0, 3000.0]);
    let corner = t.wall1([4000.0, 3000.0], [6000.0, 3000.0]);
    let out = t.run(
        "wall.offset",
        json!({"wall_ids": ids.clone(), "distance": 200}),
    );
    let changed = out["changed"].as_array().unwrap();
    assert_eq!(changed.len(), 5);
    let (e, n, w) = (t.wall(&ids[0]), t.wall(&ids[1]), t.wall(&ids[2]));
    assert_eq!(pt(&e["start"]), [4200.0, 0.0]);
    assert_eq!(pt(&e["end"]), [4200.0, 3200.0]);
    assert_eq!(pt(&n["end"]), [-200.0, 3200.0]);
    assert_eq!(pt(&w["end"]), [-200.0, 0.0]);
    // Refend en T prolongé jusqu'à la façade décalée ; mur d'angle raccourci jusqu'à elle.
    assert_eq!(pt(&t.wall(&refend)["end"]), [2000.0, 3200.0]);
    assert_eq!(pt(&t.wall(&corner)["start"]), [4200.0, 3200.0]);
    assert_eq!(pt(&t.wall(&corner)["end"]), [6000.0, 3000.0]);
}

#[test]
fn req10_chaine_non_raccordee() {
    let mut t = T::new();
    let a = t.wall1([0.0, 0.0], [3000.0, 0.0]);
    let b = t.wall1([0.0, 2000.0], [3000.0, 2000.0]);
    assert_eq!(
        t.err("wall.offset", json!({"wall_ids": [a, b], "distance": 100})),
        "walls_not_chained"
    );
}

#[test]
fn req12_accroches_et_doublage_sur_le_bon_morceau() {
    let mut t = T::new();
    let w = t.wall1([0.0, 0.0], [6000.0, 0.0]);
    let l0 = t.l0.clone();
    let socket = t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "point": [4500, 150], "wall_id": w}),
    )["device_id"]
        .clone();
    t.run(
        "lining.create",
        json!({"wall_id": w, "side": "left", "mode": "glued", "insulation": 100, "board": 12.5}),
    );
    let out = t.run("wall.split", json!({"wall_id": w, "at": 2500}));
    let b = out["wall_ids"][1].as_str().unwrap().to_owned();
    let p = t.project();
    let dev = p["levels"][0]["electrical_devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == socket)
        .unwrap()
        .clone();
    assert_eq!(dev["wall"]["wall_id"], b);
    assert!(close(&dev["wall"]["offset"], 2000.0));
    let (wa, wb) = (t.wall(&w), t.wall(&b));
    assert_eq!(wa["linings"].as_array().unwrap().len(), 1);
    assert_eq!(wb["linings"].as_array().unwrap().len(), 1);
    assert_ne!(wa["linings"][0]["id"], wb["linings"][0]["id"]);
    assert!(wb["linings"][0].get("from").is_none() && wb["linings"][0].get("to").is_none());
    // Rejointe : un seul doublage, de nouveau sur toute la longueur.
    t.run("wall.join", json!({"wall_ids": [w, b]}));
    let wj = t.wall(&w);
    assert_eq!(wj["linings"].as_array().unwrap().len(), 1);
    assert!(wj["linings"][0].get("from").is_none() && wj["linings"][0].get("to").is_none());
    let p = t.project();
    assert_eq!(
        p["levels"][0]["electrical_devices"][0]["wall"]["wall_id"],
        w
    );
    assert!(close(
        &p["levels"][0]["electrical_devices"][0]["wall"]["offset"],
        4500.0
    ));
}

#[test]
fn req13_pieces_apres_scission_et_jonction() {
    let mut t = T::new();
    let ids = t.walls(
        json!([[0, 0], [4000, 0], [4000, 3000], [0, 3000]]),
        true,
        200.0,
    );
    let before = t.rooms();
    assert_eq!(before.len(), 1);
    let a0 = area(&before[0]["polygon"]);
    let out = t.run("wall.split", json!({"wall_id": ids[0], "at": 1500}));
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    assert!((area(&rooms[0]["polygon"]) - a0).abs() < 1.0);
    t.run(
        "wall.join",
        json!({"wall_ids": [out["wall_ids"][0], out["wall_ids"][1]]}),
    );
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    assert!((area(&rooms[0]["polygon"]) - a0).abs() < 1.0);
    assert_eq!(rooms[0]["room_id"], before[0]["room_id"]);
}

#[test]
fn req14_annulation_et_rejeu() {
    let mut t = T::new();
    let ids = t.walls(
        json!([[4000, 0], [4000, 3000], [0, 3000], [0, 0]]),
        false,
        200.0,
    );
    let target = t.wall1([6000.0, -1000.0], [6000.0, 4000.0]);
    let free = t.wall1([4400.0, 1500.0], [5000.0, 1500.0]);
    t.door(&ids[1], 1000.0);
    t.run(
        "lining.create",
        json!({"wall_id": ids[1], "side": "left", "from": 500, "to": 3500, "mode": "glued",
               "insulation": 100, "board": 12.5}),
    );
    let snapshot = |t: &T| {
        let p = t.project();
        json!([
            p["levels"],
            p["elevations"],
            p["object_layers"],
            p["phases"],
            p["finishes"]
        ])
    };
    let cases = [
        (
            "wall.offset",
            json!({"wall_ids": ids.clone(), "distance": 150}),
        ),
        (
            "wall.extend",
            json!({"wall_id": free, "to_wall_id": target}),
        ),
        ("wall.split", json!({"wall_id": ids[1], "at": 2500})),
    ];
    for (name, input) in cases.iter() {
        let before = snapshot(&t);
        t.run(name, input.clone());
        let after = snapshot(&t);
        assert_ne!(before, after, "{name}");
        t.run("history.undo", json!({}));
        assert_eq!(snapshot(&t), before, "annulation de {name}");
        t.run("history.redo", json!({}));
        assert_eq!(snapshot(&t), after, "rétablissement de {name}");
    }
    // Jonction des deux morceaux scindés.
    let p = t.project();
    let pieces: Vec<String> = p["levels"][0]["walls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["id"].as_str().unwrap().to_owned())
        .collect();
    let k = pieces.iter().position(|x| *x == ids[1]).unwrap();
    let before = snapshot(&t);
    t.run("wall.join", json!({"wall_ids": [pieces[k], pieces[k + 1]]}));
    let after = snapshot(&t);
    t.run("history.undo", json!({}));
    assert_eq!(snapshot(&t), before, "annulation de wall.join");
    t.run("history.redo", json!({}));
    assert_eq!(snapshot(&t), after);
    // Rejeu de tout l'historique : même résultat.
    let out = t.run("history.replay", json!({}));
    let copy = out["doc"].as_str().unwrap().to_owned();
    let replayed = serde_json::to_value(&t.ws.docs[&copy].project).unwrap();
    assert_eq!(replayed["levels"], t.project()["levels"]);
}

#[test]
fn req15_raccourcir_couperait_une_porte() {
    let mut t = T::new();
    let target = t.wall1([3000.0, -2000.0], [3000.0, 2000.0]);
    let w = t.wall1([0.0, 0.0], [5000.0, 0.0]);
    t.door(&w, 2500.0);
    assert_eq!(
        t.err(
            "wall.extend",
            json!({"wall_id": w, "to_wall_id": target, "end": "end"})
        ),
        "opening_out_of_wall"
    );
}

/// Morceaux de la première zone de revêtement : (mur, début, fin).
fn segments(t: &T) -> Vec<(String, f64, f64)> {
    t.project()["levels"][0]["wall_finish_zones"][0]["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["wall_id"].as_str().unwrap().to_owned(),
                s["start"].as_f64().unwrap(),
                s["end"].as_f64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn req12_zone_de_revetement_scindee_jointe_et_prolongee() {
    let mut t = T::new();
    let ids = t.walls(json!([[0, 0], [6000, 0], [6000, 3000]]), false, 200.0);
    let (w, side) = (ids[0].clone(), ids[1].clone());
    // Zone parcourue depuis le mur voisin vers le départ du mur scindé.
    t.run(
        "wall.finish_zone.create",
        json!({"segments": [
                   {"wall_id": side, "side": "left", "start": 0, "end": 1000},
                   {"wall_id": w, "side": "left", "start": 1000, "end": 6000}],
               "bottom": 0, "top": 2000, "material_id": "wall_tile_white"}),
    );
    let before = t.project();
    let out = t.run("wall.split", json!({"wall_id": w, "at": 2500}));
    let b = out["wall_ids"][1].as_str().unwrap().to_owned();
    assert_eq!(
        segments(&t),
        vec![
            (side.clone(), 0.0, 1000.0),
            (b.clone(), 0.0, 3500.0),
            (w.clone(), 1000.0, 2500.0)
        ]
    );
    // La zone reste modifiable : ses murs sont encore contigus.
    let zone = t.project()["levels"][0]["wall_finish_zones"][0]["id"].clone();
    t.run(
        "wall.finish_zone.update",
        json!({"zone_id": zone, "top": 2000}),
    );
    t.run("wall.join", json!({"wall_ids": [w, b]}));
    assert_eq!(
        segments(&t),
        vec![(side.clone(), 0.0, 1000.0), (w.clone(), 1000.0, 6000.0)]
    );
    for _ in 0..3 {
        t.run("history.undo", json!({}));
    }
    assert_eq!(
        t.project()["levels"][0]["wall_finish_zones"],
        before["levels"][0]["wall_finish_zones"]
    );
    // Décalage : le bord posé sur l'extrémité du mur la suit.
    t.run("wall.offset", json!({"wall_ids": [side], "distance": -500}));
    assert_eq!(segments(&t)[1], (w, 1000.0, 5500.0));
}

#[test]
fn req01_req04_mur_d_epaisseur_variable() {
    let mut t = T::new();
    let w = t.wall1([0.0, 0.0], [6000.0, 0.0]);
    t.run(
        "wall.update",
        json!({"wall_id": w, "thickness": 400, "thickness_end": 520, "batter": {"left": 30}}),
    );
    let before = t.wall(&w);
    let out = t.run("wall.split", json!({"wall_id": w, "at": 2500}));
    let b = out["wall_ids"][1].as_str().unwrap().to_owned();
    let (wa, wb) = (t.wall(&w), t.wall(&b));
    assert!(close(&wa["thickness"], 400.0) && close(&wa["shape"]["thickness_end"], 450.0));
    assert!(close(&wb["thickness"], 450.0) && close(&wb["shape"]["thickness_end"], 520.0));
    assert!(close(&wb["shape"]["batter_left"], 30.0));
    t.run("wall.join", json!({"wall_ids": [w, b]}));
    assert_eq!(t.wall(&w), before);
    // Raccourci, il garde sa pente.
    let stop = t.wall1([3000.0, -1000.0], [3000.0, 1000.0]);
    t.run("wall.extend", json!({"wall_id": w, "to_wall_id": stop}));
    let short = t.wall(&w);
    assert!((length(&short) - 3000.0).abs() < 0.01);
    let ends = [
        short["thickness"].as_f64().unwrap(),
        short["shape"]["thickness_end"].as_f64().unwrap(),
    ];
    assert!((ends[1] - ends[0] - 60.0).abs() < 0.01, "{ends:?}");
    // Un mur droit ne prolonge pas un mur dont l'épaisseur varie.
    let c = t.wall1([10000.0, 0.0], [12000.0, 0.0]);
    let d = t.wall1([12000.0, 0.0], [14000.0, 0.0]);
    t.run("wall.update", json!({"wall_id": d, "thickness_end": 300}));
    assert_eq!(
        t.err("wall.join", json!({"wall_ids": [c, d]})),
        "walls_differ"
    );
}

#[test]
fn req06_trace_inverse_faces_echangees() {
    let mut t = T::new();
    let a = t.wall1([0.0, 0.0], [3000.0, 0.0]);
    let b = t.wall1([6000.0, 0.0], [3000.0, 0.0]);
    t.run("wall.update", json!({"wall_id": a, "alignment": "left"}));
    t.run("wall.update", json!({"wall_id": b, "alignment": "left"}));
    // Même alignement, tracés opposés : les corps sont de part et d'autre de la ligne.
    assert_eq!(
        t.err("wall.join", json!({"wall_ids": [a, b]})),
        "walls_differ"
    );
    t.run("wall.update", json!({"wall_id": b, "alignment": "right"}));
    t.run("wall.join", json!({"wall_ids": [a, b]}));
    assert!((length(&t.wall(&a)) - 6000.0).abs() < 0.01);
}
