//! S24.10 : outils de cote et d'annotation à la souris, accroche visée sous le curseur
//! (`dimension.anchor_at`).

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
}

fn at(t: &mut T, view: &str, point: [f64; 2], tol: f64) -> Value {
    t.ok(
        "dimension.anchor_at",
        json!({"view_id": view, "point": point, "tolerance_mm": tol}),
    )
}

/// REQ-01 : le métier Cotation déclare six outils de cote et d'annotation, avec leur geste et
/// les champs qu'il remplit.
#[test]
fn req01_six_outils_du_metier_cotation() {
    let t = T::new();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let out = t
        .reg
        .execute("command.list", json!({"tools": true}), &mut ws)
        .unwrap()
        .output;
    let tools: Vec<&Value> = out["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["trade"] == "dimensions")
        .collect();
    let find = |id: &str| {
        *tools
            .iter()
            .find(|x| x["id"] == id)
            .unwrap_or_else(|| panic!("outil {id} absent"))
    };
    for (id, command, gesture, fills) in [
        (
            "dimension",
            "dimension.create",
            "anchors",
            json!(["anchors"]),
        ),
        (
            "dimension-angular",
            "dimension.create",
            "anchors",
            json!(["anchors"]),
        ),
        (
            "dimension-radius",
            "dimension.create",
            "anchors",
            json!(["anchors"]),
        ),
        (
            "annotation-text",
            "annotation.text",
            "point",
            json!(["point"]),
        ),
        (
            "annotation-leader",
            "annotation.leader",
            "anchors",
            json!(["target", "text_point"]),
        ),
        (
            "level-mark",
            "level_mark.create",
            "anchors",
            json!(["object_ref", "point"]),
        ),
    ] {
        let x = find(id);
        assert_eq!(x["command"], command, "{id}");
        assert_eq!(x["gesture"], gesture, "{id}");
        assert_eq!(x["fills"], fills, "{id}");
    }
    assert_eq!(find("dimension-angular")["defaults"]["kind"], "angular");
    assert_eq!(find("dimension-radius")["defaults"]["kind"], "radius");
}

/// REQ-03 : près d'une extrémité de mur, l'accroche est l'objet et sa `ref`, au point exact.
#[test]
fn req03_accroche_d_objet() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [4000, 0]]), false);
    let out = at(&mut t, "plan", [3990.0, 20.0], 50.0);
    assert_eq!(out["anchor"]["object_id"], w[0].as_str());
    assert_eq!(out["anchor"]["ref"], "end");
    assert_eq!(out["point"], json!([4000.0, 0.0]));
    // Milieu du mur.
    let out = at(&mut t, "plan", [2010.0, 0.0], 50.0);
    assert_eq!(out["anchor"]["ref"], "center");
    // Une accroche d'objet se passe telle quelle à `dimension.create`.
    let a = at(&mut t, "plan", [5.0, 5.0], 50.0)["anchor"].clone();
    let b = at(&mut t, "plan", [3995.0, 0.0], 50.0)["anchor"].clone();
    let out = t.ok(
        "dimension.create",
        json!({"view_id": "plan", "kind": "linear", "anchors": [a, b]}),
    );
    assert_eq!(out["value"], 4000.0);
}

/// REQ-04 : au-delà de la tolérance, pas d'accroche : le point donné revient tel quel.
#[test]
fn req04_point_libre() {
    let mut t = T::new();
    t.walls(json!([[0, 0], [4000, 0]]), false);
    let out = at(&mut t, "plan", [2000.0, 1500.0], 50.0);
    assert!(out.get("anchor").is_none(), "{out}");
    assert_eq!(out["point"], json!([2000.0, 1500.0]));
    // Élévation : points libres `[u, z]` seulement.
    let view = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    )["view_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let out = at(&mut t, &view, [10.0, 0.0], 500.0);
    assert!(out.get("anchor").is_none(), "{out}");
}

/// Erreurs : vue inconnue, tolérance négative.
#[test]
fn erreurs() {
    let mut t = T::new();
    let e = t
        .run(
            "dimension.anchor_at",
            json!({"view_id": "inconnue", "point": [0, 0], "tolerance_mm": 10}),
        )
        .unwrap_err();
    assert_eq!(e.code, "view_not_found");
    let e = t
        .run(
            "dimension.anchor_at",
            json!({"view_id": "plan", "point": [0, 0], "tolerance_mm": -1}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}
