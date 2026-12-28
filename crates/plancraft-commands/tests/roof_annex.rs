//! S15.15 : toit à une pente et toit d'annexe (garage accolé, véranda, appentis), par les commandes.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, takeoff, CommandError, Env, Registry, Workspace};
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
    /// Murs de la maison (sud, est, nord, ouest), puis de l'annexe (sud, est, nord).
    walls: Vec<String>,
}

impl T {
    /// Maison `[0, 10 000] × [0, 8 000]` et annexe de 4 m à l'est, de `y0` à `y1` (faces
    /// extérieures), murs de 200 hauts de 2,50 m.
    fn new(y0: f64, y1: f64) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let new = json!({"name": "Maison", "country": "FR"});
        let doc = reg.execute("project.new", new, &mut ws).unwrap().output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let walls = Vec::new();
        let mut t = Self {
            reg,
            ws,
            doc,
            l0,
            walls,
        };
        t.draw(
            json!([[100, 100], [9900, 100], [9900, 7900], [100, 7900]]),
            true,
        );
        t.draw(
            json!([
                [9900, y0 + 100.0],
                [13900, y0 + 100.0],
                [13900, y1 - 100.0],
                [9900, y1 - 100.0]
            ]),
            false,
        );
        t
    }
    fn draw(&mut self, points: Value, closed: bool) {
        let l0 = self.l0.clone();
        let ids = self.run("wall.create", json!({"level_id": l0, "points": points, "closed": closed, "thickness": 200, "height": 2500}))["wall_ids"].clone();
        let ids = ids.as_array().unwrap().iter();
        self.walls
            .extend(ids.map(|v| v.as_str().unwrap().to_owned()));
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        let done = self.reg.execute(name, input, &mut self.ws);
        done.map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    /// Étage sur la maison, sous un toit à deux pentes ; mur est de l'étage et toiture.
    fn storey(&mut self) -> (Value, Value) {
        let up = self.run(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]
            .clone();
        let points = json!([[100, 100], [9900, 100], [9900, 7900], [100, 7900]]);
        let walls = self.run("wall.create", json!({"level_id": up, "points": points, "closed": true, "thickness": 200, "height": 2500}))["wall_ids"].clone();
        let roof = self.run("roof.generate", json!({"level_id": up, "shape": "gable"}));
        assert_eq!(roof["warnings"], json!([]));
        (walls[1].clone(), roof["roof_id"].clone())
    }
    /// Pièce qui contient le point `q`.
    fn room(&self, q: [f64; 2]) -> String {
        let level = &self.ws.docs[&self.doc].project.levels[0];
        let mut rooms = level.rooms.iter();
        let r = rooms.find(|r| plancraft_geom::ceiling::contains(&r.polygon, q));
        r.expect("pièce").id.to_string()
    }
    fn annex(&self) -> String {
        self.room([12_000.0, 4000.0])
    }
    /// Toit à une pente posé sur la pièce de l'annexe, sans débord.
    fn cover(&mut self, extra: Value) -> Value {
        let mut input = json!({"level_id": self.l0, "shape": "shed", "pitch_deg": 10,
            "eave_overhang": 0, "verge_overhang": 0, "room_ids": [self.annex()]});
        merge(&mut input, extra);
        self.run("roof.generate", input)
    }
    fn update(&mut self, roof: &Value, extra: Value) -> Value {
        let mut input = json!({ "roof_id": roof });
        merge(&mut input, extra);
        self.run("roof.update", input)
    }
    /// Toiture `id` de `roof.list`.
    fn listed(&mut self, id: &Value) -> Value {
        let roofs = self.run("roof.list", json!({}))["roofs"].clone();
        let mut roofs = roofs.as_array().unwrap().iter();
        roofs
            .find(|r| r["roof"]["id"] == *id)
            .expect("toiture")
            .clone()
    }
    /// Quantité d'une ligne de métré de zinguerie ou de couverture.
    fn quantity(&mut self, kind: &str) -> f64 {
        let out = self.run("takeoff.compute", json!({}));
        let lines = out["lines"].as_array().unwrap().iter();
        lines
            .filter(|l| l["kind"] == kind)
            .map(|l| l["quantity"].as_f64().unwrap())
            .sum()
    }
}

fn merge(input: &mut Value, extra: Value) {
    for (k, v) in extra.as_object().unwrap() {
        input[k] = v.clone();
    }
}

fn has(out: &Value, code: &str) -> bool {
    out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w == code)
}

/// Sommet et bas du dessus du toit : (hauteur, x) du point le plus haut et du plus bas.
fn ends(roof: &Value) -> ([f64; 2], [f64; 2]) {
    let lines = roof["computed"]["lines"].as_array().unwrap();
    let pts = lines.iter().flat_map(|l| [&l["a"], &l["b"]]);
    let mut pts: Vec<[f64; 2]> = pts
        .map(|q| [q[2].as_f64().unwrap(), q[0].as_f64().unwrap()])
        .collect();
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
    (*pts.last().unwrap(), pts[0])
}

#[test]
fn sens_de_pente_et_cheneau() {
    let mut t = T::new(1000.0, 6000.0);
    let (_, house) = t.storey();
    let done = t.cover(json!({}));
    let roof = done["roof_id"].clone();
    // La maison porte un étage : ni doublon, ni bâtiment oublié, ni conseil.
    for w in [
        "roof_overlap",
        "roof_walls_uncovered",
        "roof_drains_to_house",
    ] {
        assert!(!has(&done, w), "{done}");
    }
    let (high, low) = ends(&t.listed(&roof));
    assert!((high[1] - 10_000.0).abs() < 1.0 && (low[1] - 14_000.0).abs() < 1.0);
    assert!((high[0] - low[0] - 4000.0 * 10f64.to_radians().tan()).abs() < 1.0);
    // Solin contre la maison : 5 m ; pas de chéneau.
    assert!((t.quantity("wall_flashing") - 5.0).abs() < 0.01);
    assert_eq!(t.quantity("box_gutter"), 0.0);
    let gutter = t.quantity("gutter");

    // Pente inversée : l'eau arrive contre la maison.
    let done = t.update(&roof, json!({"fall": "inward"}));
    assert!(has(&done, "roof_drains_to_house"), "{done}");
    let (high, low) = ends(&t.listed(&roof));
    assert!((high[1] - 14_000.0).abs() < 1.0 && (low[1] - 10_000.0).abs() < 1.0);
    assert!((t.quantity("wall_flashing") - 5.0).abs() < 0.01);
    assert!((t.quantity("box_gutter") - 5.0).abs() < 0.01);
    assert!((t.quantity("gutter") - (gutter - 5.0)).abs() < 0.01);

    // Annulé, l'ancien sens revient ; rétabli, le nouveau.
    t.run("history.undo", json!({}));
    assert!((ends(&t.listed(&roof)).0[1] - 10_000.0).abs() < 1.0);
    t.run("history.redo", json!({}));
    assert!((ends(&t.listed(&roof)).0[1] - 14_000.0).abs() < 1.0);

    // Un autre côté haut : la pente court le long de la maison.
    let edges = t.listed(&roof)["computed"]["edges"].clone();
    let edges = edges.as_array().unwrap();
    let against = edges.iter().position(|e| e["against_house"] == true);
    let next = (against.unwrap() + 1) % edges.len();
    let done = t.update(&roof, json!({ "high_side": next }));
    assert!(!has(&done, "roof_drains_to_house"), "{done}");
    let r = t.listed(&roof);
    assert_eq!(r["roof"].get("fall"), None);
    let slope = |v: &Value| v["computed"]["pans"].as_array().unwrap().len();
    assert_eq!(slope(&r), 1);

    // Le côté haut choisi à la main vient aussi de roof.edge.set, et la croupe est refusée.
    let e = t.exec(
        "roof.edge.set",
        json!({"roof_id": roof, "edge_index": 0, "kind": "hip"}),
    );
    assert_eq!(e.unwrap_err().code, "invalid_input");
    let i = against.unwrap();
    let done = t.run(
        "roof.edge.set",
        json!({"roof_id": roof, "edge_index": i, "kind": "eave"}),
    );
    assert!(has(&done, "roof_drains_to_house"), "{done}");
    // La maison n'a pas bougé.
    assert_eq!(
        t.listed(&house)["computed"]["pans"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn fenetre_cachee_signalee() {
    let mut t = T::new(1000.0, 6000.0);
    // Fenêtre de l'étage, à 30 cm d'allège, au-dessus de l'annexe.
    let (wall, _) = t.storey();
    let window = t.run("window.place", json!({"wall_id": wall, "kind": "single", "offset": 3000, "width": 1000, "height": 900, "sill": 300}))["opening_id"].clone();
    let done = t.cover(json!({}));
    assert!(has(&done, "roof_hides_opening"), "{done}");
    assert_eq!(done["hidden_openings"][0]["opening_id"], window);
    let roof = done["roof_id"].clone();
    let listed = t.listed(&roof);
    assert_eq!(
        listed["computed"]["hidden_openings"][0]["opening_id"],
        window
    );
    // Pente vers la maison : le toit y est plus bas, la fenêtre se dégage.
    let done = t.update(&roof, json!({"fall": "inward", "pitch_deg": 5}));
    assert!(!has(&done, "roof_hides_opening"), "{done}");
}

#[test]
fn le_toit_suit_l_annexe() {
    let mut t = T::new(1000.0, 6000.0);
    let roof = t.cover(json!({}))["roof_id"].clone();
    // L'annexe s'allonge de 1 m, mur après mur : le bas du toit aussi. Puis elle revient.
    for x in [14_900.0, 13_900.0] {
        let (s, e, n) = (t.walls[4].clone(), t.walls[5].clone(), t.walls[6].clone());
        t.run("wall.update", json!({"wall_id": s, "end": [x, 1100]}));
        t.run(
            "wall.update",
            json!({"wall_id": e, "start": [x, 1100], "end": [x, 5900]}),
        );
        t.run("wall.update", json!({"wall_id": n, "start": [x, 5900]}));
        let (high, low) = ends(&t.listed(&roof));
        assert!((high[1] - 10_000.0).abs() < 1.0, "{high:?}");
        assert!((low[1] - x - 100.0).abs() < 1.0, "{low:?}");
        assert_eq!(
            t.listed(&roof)["computed"]["warnings"],
            json!(["roof_walls_uncovered"])
        );
    }
    // Toute la maison tourne : le toit aussi, contre le même mur.
    let all = t.walls.clone();
    t.run(
        "edit.rotate",
        json!({"ids": all, "center": [0, 0], "angle_deg": 30}),
    );
    let r = t.listed(&roof);
    assert!(
        r["computed"].is_object(),
        "{r} {:?}",
        t.ws.docs[&t.doc].project.levels[0].rooms
    );
    let sides = r["computed"]["edges"].as_array().unwrap();
    assert_eq!(
        sides.iter().filter(|e| e["against_house"] == true).count(),
        1
    );
    assert!((t.quantity("wall_flashing") - 5.0).abs() < 0.01);
    // Une cloison coupe l'annexe en deux : les deux pièces restent couvertes.
    let ground = t.quantity("pan");
    let q = |x: f64, y: f64| {
        let (s, c) = 30f64.to_radians().sin_cos();
        json!([x * c - y * s, x * s + y * c])
    };
    t.run(
        "partition.create",
        json!({"level_id": t.l0, "points": [q(12_000.0, 1100.0), q(12_000.0, 5900.0)]}),
    );
    assert!(
        (t.quantity("pan") - ground).abs() < 0.01,
        "{} {}",
        t.quantity("pan"),
        ground
    );
}

#[test]
fn refus_et_autres_formes() {
    let mut t = T::new(0.0, 8000.0);
    let (l0, annex) = (t.l0.clone(), t.annex());
    let refused = |t: &mut T, extra: Value, path: &str| {
        let mut input = json!({"level_id": l0, "shape": "shed", "room_ids": [annex]});
        merge(&mut input, extra);
        let e = t.exec("roof.generate", input).unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("invalid_input", path),
            "{e:?}"
        );
    };
    let unknown = "01a24f84-4c00-7000-8000-00000000ffff";
    refused(&mut t, json!({ "room_ids": [unknown] }), "/room_ids");
    refused(&mut t, json!({"shape": "gable", "fall": "inward"}), "/fall");
    refused(&mut t, json!({"fall": "inward", "high_side": 0}), "/fall");
    refused(&mut t, json!({ "high_side": 40 }), "/high_side");
    let house = json!({ "wall_ids": [t.walls[0]] });
    refused(&mut t, house, "/wall_ids");

    // Deux pentes sur l'annexe : faîtage perpendiculaire à la maison, rien d'écrit du sens.
    let roof = t.cover(json!({"shape": "gable", "pitch_deg": 30}))["roof_id"].clone();
    let r = t.listed(&roof);
    assert_eq!(r["computed"]["pans"].as_array().unwrap().len(), 2);
    let done = t.update(&roof, json!({"shape": "shed", "fall": "inward"}));
    assert!(has(&done, "roof_drains_to_house"));
    // La maison entière : plus d'annexe, un toit à une pente sur tout le bâtiment.
    let done = t.update(&roof, json!({"room_ids": []}));
    assert!(!has(&done, "roof_drains_to_house"), "{done}");
    let r = t.listed(&roof);
    let sides = r["computed"]["edges"].as_array().unwrap();
    assert!(sides.iter().all(|e| e.get("against_house").is_none()));
}

/// Au même niveau, le toit posé sur toute la maison couvre déjà l'annexe : le doublon est dit.
#[test]
fn maison_de_plain_pied() {
    let mut t = T::new(1000.0, 6000.0);
    t.run("roof.generate", json!({"level_id": t.l0, "shape": "gable"}));
    let done = t.cover(json!({}));
    assert!(has(&done, "roof_overlap"), "{done}");
}

/// Le projet enregistré garde ses pièces et son sens ; l'historique se rejoue.
#[test]
fn rejeu() {
    let mut t = T::new(1000.0, 6000.0);
    let roof = t.cover(json!({"fall": "inward"}))["roof_id"].clone();
    t.update(&roof, json!({"pitch_deg": 12}));
    let r = t.listed(&roof)["roof"].clone();
    assert_eq!(
        (r["fall"].as_str(), r["rooms"].as_array().unwrap().len()),
        (Some("inward"), 1)
    );
    let before = t.ws.docs[&t.doc].project.clone();
    for _ in 0..4 {
        t.run("history.undo", json!({}));
    }
    assert!(t.ws.docs[&t.doc].project.levels[0].walls.is_empty());
    for _ in 0..4 {
        t.run("history.redo", json!({}));
    }
    assert_eq!(t.ws.docs[&t.doc].project.levels, before.levels);
}

/// Le toit d'une annexe dépend de celui de sa voisine : les métrés affichés sont ceux d'un calcul
/// neuf, après chaque commande.
#[test]
fn metres_a_jour_avec_la_voisine() {
    let mut t = T::new(1000.0, 7000.0);
    t.draw(json!([[9900, 4000], [13900, 4000]]), false);
    let rooms = [[12_000.0, 2000.0], [12_000.0, 6000.0]].map(|q| t.room(q));
    let check = |t: &mut T, what: &str| {
        let shown = t.run("takeoff.compute", json!({}))["lines"].clone();
        let p = &t.ws.docs[&t.doc].project;
        let rules = takeoff::rules(&t.ws, &[]);
        let fresh = takeoff::compute(p, &rules, &mut Default::default());
        let of = |kind: &str| -> [f64; 2] {
            let a = shown.as_array().unwrap().iter();
            let a = a.filter(|l| l["kind"] == kind);
            let b = fresh.iter().filter(|l| l.kind.as_deref() == Some(kind));
            [
                a.map(|l| l["quantity"].as_f64().unwrap()).sum(),
                b.map(|l| l.quantity).sum(),
            ]
        };
        for kind in ["gutter", "box_gutter", "wall_flashing", "downpipe", "verge"] {
            let [a, b] = of(kind);
            assert!((a - b).abs() < 1e-6, "{what}, {kind} : {a} pour {b}");
        }
        of("wall_flashing")[0]
    };
    let cover = |t: &mut T, k: usize| {
        let input =
            json!({"level_id": t.l0, "shape": "shed", "pitch_deg": 10, "room_ids": [rooms[k]]});
        t.run("roof.generate", input)["roof_id"].clone()
    };
    let a = cover(&mut t, 0);
    let alone = check(&mut t, "une annexe");
    let b = cover(&mut t, 1);
    let level = check(&mut t, "deux annexes");
    t.update(&b, json!({"pitch_deg": 20}));
    let higher = check(&mut t, "voisine plus pentue");
    assert!(higher > level + 3.0, "{alone} {level} {higher}");
    t.run("roof.delete", json!({"roof_id": b}));
    assert_eq!(check(&mut t, "voisine supprimée"), alone);
    t.run("history.undo", json!({}));
    assert_eq!(check(&mut t, "annulation"), higher);
    t.update(&a, json!({"fall": "inward"}));
    check(&mut t, "pente vers la maison");
}
