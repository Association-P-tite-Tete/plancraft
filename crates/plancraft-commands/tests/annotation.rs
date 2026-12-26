//! S07.2 : cotes manuelles (linéaires, angulaires, rayon), repères d'altitude.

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
    level: String,
}

impl T {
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
        Self {
            reg,
            ws,
            doc,
            level,
        }
    }

    fn walls(&mut self, points: Value, closed: bool) -> Vec<String> {
        let level = self.level.clone();
        self.ok(
            "wall.create",
            json!({"level_id": level, "points": points, "closed": closed, "thickness": 200}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }

    /// Rectangle 4 × 3 m (axes).
    fn rect(&mut self) -> Vec<String> {
        self.walls(json!([[0, 0], [4000, 0], [4000, 3000], [0, 3000]]), true)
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

    fn manual(&mut self) -> Value {
        self.ok("dimension.list", json!({"view_id": "plan"}))["manual"].clone()
    }

    fn texts(&mut self) -> Vec<String> {
        self.manual()["dimensions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["label"]["text"].as_str().unwrap().to_owned())
            .collect()
    }
}

fn linear(a: Value, b: Value) -> Value {
    json!({"view_id": "plan", "kind": "linear", "anchors": [a, b]})
}

#[test]
fn req01_cote_lineaire_entre_deux_accroches() {
    let mut t = T::new();
    let w = t.rect();
    let out = t.ok(
        "dimension.create",
        linear(
            json!({"object_id": w[0], "ref": "start"}),
            json!({"object_id": w[0], "ref": "end"}),
        ),
    );
    assert_eq!(out["value"], 4000.0);
    assert_eq!(t.texts(), ["400"]);
    // Coins extérieurs raccordés du mur sud : 4,20 m.
    let out = t.ok(
        "dimension.create",
        linear(
            json!({"object_id": w[0], "ref": "start_right"}),
            json!({"object_id": w[0], "ref": "end_right"}),
        ),
    );
    assert_eq!(out["value"], 4200.0);
}

#[test]
fn req02_orientations() {
    let mut t = T::new();
    let a = json!({"point": [0, 0]});
    let b = json!({"point": [3000, 2000]});
    let mut input = linear(a.clone(), b.clone());
    input["orientation"] = "horizontal".into();
    assert_eq!(t.ok("dimension.create", input.clone())["value"], 3000.0);
    input["orientation"] = "vertical".into();
    assert_eq!(t.ok("dimension.create", input)["value"], 2000.0);
    let v = t.ok("dimension.create", linear(a, b))["value"]
        .as_f64()
        .unwrap();
    assert!((v - 3605.551).abs() < 0.01);
    // Orientation horizontale : ligne de cote horizontale.
    let m = t.manual();
    let d = &m["dimensions"][0];
    assert_eq!(d["line"][0][1], d["line"][1][1]);
}

#[test]
fn req03_angulaire_et_rayon() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [4000, 0], [6000, 3464.1016]]), false);
    let out = t.ok(
        "dimension.create",
        json!({"view_id": "plan", "kind": "angular", "anchors": [{"object_id": w[0]}, {"object_id": w[1]}]}),
    );
    assert!((out["value"].as_f64().unwrap() - 120.0).abs() < 0.01);
    assert_eq!(t.texts(), ["120°"]);
    assert!(
        t.manual()["dimensions"][0]["arc"]["radius"]
            .as_f64()
            .unwrap()
            > 0.0
    );
    // Rayon par trois points d'un arc de 2,50 m.
    let out = t.ok(
        "dimension.create",
        json!({"view_id": "plan", "kind": "radius", "anchors": [{"point": [2500, 0]}, {"point": [0, 2500]}, {"point": [-2500, 0]}]}),
    );
    assert!((out["value"].as_f64().unwrap() - 2500.0).abs() < 1e-6);
    assert!(t.texts().contains(&"R 250".to_owned()));
    // Points alignés : rien à coter.
    let e = t
        .run(
            "dimension.create",
            json!({"view_id": "plan", "kind": "radius", "anchors": [{"point": [0, 0]}, {"point": [1, 1]}, {"point": [2, 2]}]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req04_associative() {
    let mut t = T::new();
    let w = t.rect();
    t.ok(
        "dimension.create",
        linear(
            json!({"object_id": w[0], "ref": "start"}),
            json!({"object_id": w[0], "ref": "end"}),
        ),
    );
    t.ok("wall.update", json!({"wall_id": w[0], "end": [4200, 0]}));
    t.ok("wall.update", json!({"wall_id": w[1], "start": [4200, 0]}));
    assert_eq!(t.texts(), ["420"]);
}

#[test]
fn req05_objet_supprime() {
    let mut t = T::new();
    let w = t.rect();
    let id = t.ok(
        "dimension.create",
        linear(
            json!({"object_id": w[1], "ref": "start"}),
            json!({"point": [6000, 0]}),
        ),
    )["dimension_id"]
        .clone();
    t.ok("wall.delete", json!({"wall_id": w[1]}));
    assert!(t.texts().is_empty());
    // Une seule annulation remet le mur et la cote.
    t.ok("history.undo", json!({}));
    assert_eq!(t.texts(), ["200"]);
    assert_eq!(t.manual()["dimensions"][0]["id"], id);
    t.ok("history.redo", json!({}));
    assert!(t.texts().is_empty());
}

#[test]
fn req06_point_libre_immobile() {
    let mut t = T::new();
    let w = t.rect();
    t.ok(
        "dimension.create",
        linear(
            json!({"point": [0, -1000]}),
            json!({"object_id": w[0], "ref": "end"}),
        ),
    );
    let a0 = t.manual()["dimensions"][0]["a"].clone();
    t.ok("wall.update", json!({"wall_id": w[0], "start": [500, 0]}));
    t.ok("wall.update", json!({"wall_id": w[0], "end": [4500, 0]}));
    let m = t.manual();
    assert_eq!(m["dimensions"][0]["a"], a0);
    assert_eq!(m["dimensions"][0]["b"], json!([4500.0, 0.0]));
}

#[test]
fn req07_req08_reperes_d_altitude() {
    let mut t = T::new();
    t.rect();
    let r1 = t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    let cave = t.ok(
        "level.create",
        json!({"name": "Cave", "kind": "cellar", "elevation": -2400, "storey_height": 2200, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.ok("view.plan.set", json!({"view_id": "plan", "level_id": r1}));
    let out = t.ok(
        "level_mark.create",
        json!({"view_id": "plan", "point": [1000, 1000]}),
    );
    assert_eq!(out["elevation_mm"], 2700.0);
    let m = t.manual();
    assert_eq!(m["marks"][0]["label"]["text"], "+2,70");
    t.ok(
        "view.plan.set",
        json!({"view_id": "plan", "level_id": cave}),
    );
    t.ok(
        "level_mark.create",
        json!({"view_id": "plan", "point": [1000, 1000]}),
    );
    assert_eq!(t.manual()["marks"][0]["label"]["text"], "-2,40");
    // Repère sur l'allège d'une fenêtre du rez-de-chaussée.
    let rdc = t.level.clone();
    t.ok("view.plan.set", json!({"view_id": "plan", "level_id": rdc}));
    let w = t.ws.docs[&t.doc].project.levels[0].walls[0].id.to_string();
    let win = t.ok(
        "window.place",
        json!({"wall_id": w, "offset": 1000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
    )["opening_id"]
        .clone();
    let out = t.ok(
        "level_mark.create",
        json!({"view_id": "plan", "object_ref": {"object_id": win, "ref": "head"}}),
    );
    assert_eq!(out["elevation_mm"], 2200.0);
    // Élévation : altitude du point visé.
    let view = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    )["view_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let out = t.ok(
        "level_mark.create",
        json!({"view_id": view, "point": [500, 950]}),
    );
    assert_eq!(out["elevation_mm"], 950.0);
}

#[test]
fn req09_texte_force() {
    let mut t = T::new();
    let w = t.rect();
    let mut input = linear(
        json!({"object_id": w[0], "ref": "start"}),
        json!({"object_id": w[0], "ref": "end"}),
    );
    input["override_text"] = "400 env.".into();
    let id = t.ok("dimension.create", input)["dimension_id"].clone();
    let m = t.manual();
    assert_eq!(m["dimensions"][0]["label"]["text"], "400 env.");
    assert_eq!(m["dimensions"][0]["label"]["forced"], true);
    assert_eq!(m["dimensions"][0]["value"], 4000.0);
    // Retirer le texte forcé : la valeur revient.
    t.ok(
        "dimension.update",
        json!({"dimension_id": id, "override_text": null, "offset_mm": -12}),
    );
    let m = t.manual();
    assert_eq!(m["dimensions"][0]["label"]["text"], "400");
    assert!(m["dimensions"][0]["label"].get("forced").is_none());
    assert!(m["dimensions"][0]["line"][0][1].as_f64().unwrap() < 0.0);
}

#[test]
fn erreurs_suppression_et_cotation_automatique() {
    let mut t = T::new();
    let w = t.rect();
    let e = t
        .run(
            "dimension.create",
            linear(
                json!({"object_id": "019b0a1e-9f40-7000-8000-00000000ffff"}),
                json!({"point": [0, 0]}),
            ),
        )
        .unwrap_err();
    assert_eq!(e.code, "anchor_not_found");
    assert_eq!(e.path, "/anchors/0");
    let e = t
        .run(
            "dimension.create",
            linear(
                json!({"point": [0, 0], "object_id": w[0]}),
                json!({"point": [1, 0]}),
            ),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let id = t.ok(
        "dimension.create",
        linear(
            json!({"object_id": w[0], "ref": "start"}),
            json!({"object_id": w[0], "ref": "end"}),
        ),
    )["dimension_id"]
        .clone();
    // S07.1/REQ-10 : relancer la cotation automatique garde la cote manuelle.
    t.ok("dimension.auto", json!({"view_id": "plan"}));
    t.ok(
        "dimension.auto",
        json!({"view_id": "plan", "interior": false}),
    );
    assert_eq!(t.texts(), ["400"]);
    t.ok("dimension.delete", json!({"dimension_id": id}));
    assert!(t.texts().is_empty());
    let e = t
        .run("dimension.delete", json!({"dimension_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "dimension_not_found");
    t.ok("history.undo", json!({}));
    assert_eq!(t.texts(), ["400"]);
}

impl T {
    /// Identifiant du calque `name`.
    fn layer(&mut self, name: &str) -> Value {
        self.ok("layer.list", json!({}))["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == name)
            .unwrap()["layer_id"]
            .clone()
    }

    fn refused(&mut self, name: &str, input: Value) -> CommandError {
        let before = self.ws.docs[&self.doc].project.clone();
        let e = self.run(name, input).unwrap_err();
        assert_eq!(self.ws.docs[&self.doc].project, before, "{name}");
        e
    }
}

/// S01.5/REQ-06 : une cote d'un calque verrouillé se protège comme les autres objets.
#[test]
fn cotes_d_un_calque_verrouille() {
    let mut t = T::new();
    let w = t.rect();
    let wall = linear(
        json!({"object_id": w[0], "ref": "start"}),
        json!({"object_id": w[0], "ref": "end"}),
    );
    let id = t.ok("dimension.create", wall.clone())["dimension_id"].clone();
    let mark = json!({"view_id": "plan", "point": [500, 500]});
    let mark_id = t.ok("level_mark.create", mark.clone())["mark_id"].clone();
    let layer = t.layer("Cotes");
    t.ok("layer.update", json!({"layer_id": layer, "locked": true}));
    for (name, input) in [
        ("dimension.delete", json!({"dimension_id": id})),
        ("dimension.delete", json!({"dimension_id": mark_id})),
        (
            "dimension.update",
            json!({"dimension_id": id, "offset_mm": 12}),
        ),
        ("dimension.create", wall),
        ("level_mark.create", mark),
        ("dimension.auto", json!({"view_id": "plan"})),
        (
            "dimension.auto_style",
            json!({"view_id": "plan", "unit": "m"}),
        ),
        ("dimension.restore", json!({"dimensions": {}})),
    ] {
        let e = t.refused(name, input);
        assert_eq!(e.code, "layer_locked", "{name}");
        assert_eq!(e.params["layer"], "Cotes");
    }
    // Le mur mesuré se supprime toujours ; annuler remet le mur et sa cote.
    t.ok("wall.delete", json!({"wall_id": w[0]}));
    assert!(t.texts().is_empty());
    t.ok("history.undo", json!({}));
    assert_eq!(t.texts(), ["400"]);
    t.ok("layer.update", json!({"layer_id": layer, "locked": false}));
    t.ok("dimension.delete", json!({"dimension_id": id}));
    assert!(t.texts().is_empty());
}

/// Une cote qui mesurerait zéro disparaîtrait du plan : le réglage est refusé.
#[test]
fn orientation_qui_ne_mesure_rien() {
    let mut t = T::new();
    let flat = linear(json!({"point": [0, 0]}), json!({"point": [3000, 0]}));
    let id = t.ok("dimension.create", flat)["dimension_id"].clone();
    let e = t.refused(
        "dimension.update",
        json!({"dimension_id": id, "orientation": "vertical"}),
    );
    assert_eq!(e.code, "dimension_empty");
    assert_eq!(e.path, "/orientation");
    assert_eq!(t.texts(), ["300"]);
    t.ok(
        "dimension.update",
        json!({"dimension_id": id, "orientation": "horizontal"}),
    );
    // Même refus à la pose.
    let mut flat = linear(json!({"point": [0, 0]}), json!({"point": [3000, 0]}));
    flat["orientation"] = "vertical".into();
    let e = t.refused("dimension.create", flat);
    assert_eq!(e.code, "dimension_empty");
    // Deux points de biais se mesurent dans les deux sens.
    let slanted = linear(json!({"point": [0, 0]}), json!({"point": [3000, 2000]}));
    let id = t.ok("dimension.create", slanted)["dimension_id"].clone();
    t.ok(
        "dimension.update",
        json!({"dimension_id": id, "orientation": "vertical"}),
    );
    assert_eq!(t.texts()[1], "200");
}
