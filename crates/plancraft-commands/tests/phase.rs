//! S16.2 : phases des objets (`phase.set`, `phase.demolish`, `phase.restore`, `phase.list`).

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

    /// Rectangle 5 × 4 m.
    fn rect(&mut self) -> Vec<String> {
        self.walls(json!([[0, 0], [5000, 0], [5000, 4000], [0, 4000]]), true)
    }

    fn phase(&mut self, id: &str) -> Value {
        self.ok("phase.list", json!({}))["objects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["object_id"] == id)
            .cloned()
            .unwrap_or(Value::Null)
    }

    fn works(&mut self) -> Vec<Value> {
        self.ok("phase.list", json!({}))["works"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn door(&mut self, wall: &str) -> String {
        self.ok(
            "door.place",
            json!({"wall_id": wall, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

#[test]
fn req01_req09_phase_de_creation_et_annulation() {
    let mut t = T::new();
    let w = t.rect();
    assert_eq!(t.phase(&w[0])["created"], "new");
    let out = t.ok(
        "phase.set",
        json!({"object_ids": [w[0], w[1], w[2]], "created": "existing"}),
    );
    assert_eq!(out["count"], 3);
    for id in &w[..3] {
        assert_eq!(t.phase(id)["created"], "existing");
    }
    assert_eq!(t.phase(&w[3])["created"], "new");
    // REQ-09 : l'annulation remet les phases précédentes.
    t.ok("history.undo", json!({}));
    assert_eq!(t.phase(&w[0])["created"], "new");
    // La géométrie ne change pas.
    let before = serde_json::to_value(&t.ws.docs[&t.doc].project.levels).unwrap();
    t.ok(
        "phase.set",
        json!({"object_ids": [w[0]], "created": "existing"}),
    );
    assert_eq!(
        serde_json::to_value(&t.ws.docs[&t.doc].project.levels).unwrap(),
        before
    );
}

#[test]
fn req02_phase_active_donnee_aux_objets_crees() {
    let mut t = T::new();
    assert_eq!(t.ok("phase.list", json!({}))["active_phase"], "new");
    t.ok("project.set_info", json!({"active_phase": "existing"}));
    let old = t.walls(json!([[0, 0], [5000, 0]]), false);
    assert_eq!(t.phase(&old[0])["created"], "existing");
    t.ok("project.set_info", json!({"active_phase": "new"}));
    let new = t.walls(json!([[0, 3000], [5000, 3000]]), false);
    assert_eq!(t.phase(&new[0])["created"], "new");
    // Annuler la création retire aussi sa phase.
    t.ok("history.undo", json!({}));
    assert!(!t.ws.docs[&t.doc]
        .project
        .phases
        .contains_key(&new[0].parse().unwrap()));
    // Un objet supprimé puis remis garde sa phase, quelle que soit la phase active.
    t.ok("project.set_info", json!({"active_phase": "existing"}));
    let w = t.walls(json!([[0, 6000], [5000, 6000]]), false);
    t.ok("phase.set", json!({"object_ids": [w[0]], "created": "new"}));
    t.ok("wall.delete", json!({"wall_id": w[0]}));
    t.ok("history.undo", json!({}));
    assert_eq!(t.phase(&w[0])["created"], "new");
}

#[test]
fn req03_req08_demolir_puis_restaurer() {
    let mut t = T::new();
    let w = t.rect();
    t.ok("phase.set", json!({"object_ids": w, "created": "existing"}));
    let out = t.ok("phase.demolish", json!({"object_ids": [w[0]]}));
    assert_eq!(out, json!({"demolished": 1, "deleted": 0}));
    assert_eq!(t.phase(&w[0])["demolished"], true);
    let out = t.ok("phase.restore", json!({"object_ids": [w[0]]}));
    assert_eq!(out["count"], 1);
    assert!(t.phase(&w[0]).get("demolished").is_none());
    // Annuler la restauration redémolit.
    t.ok("history.undo", json!({}));
    assert_eq!(t.phase(&w[0])["demolished"], true);
}

#[test]
fn req04_objet_neuf_supprime_au_lieu_d_etre_demoli() {
    let mut t = T::new();
    let w = t.rect();
    t.ok("phase.set", json!({"object_ids": w, "created": "existing"}));
    let level = t.level.clone();
    let cloison = t.ok(
        "partition.create",
        json!({"level_id": level, "points": [[2500, 0], [2500, 4000]]}),
    )["wall_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let out = t.ok("phase.demolish", json!({"object_ids": [cloison, w[1]]}));
    assert_eq!(out, json!({"demolished": 1, "deleted": 1}));
    assert!(t.phase(&cloison).is_null());
    assert_eq!(t.ws.docs[&t.doc].project.levels[0].walls.len(), 4);
    // Annuler remet la cloison et la phase du mur.
    t.ok("history.undo", json!({}));
    assert_eq!(t.phase(&cloison)["created"], "new");
    assert!(t.phase(&w[1]).get("demolished").is_none());
    assert_eq!(t.ws.docs[&t.doc].project.levels[0].walls.len(), 5);
}

#[test]
fn req05_req06_demolition_partielle_et_rebouchage() {
    let mut t = T::new();
    let w = t.rect();
    t.ok("phase.set", json!({"object_ids": w, "created": "existing"}));
    // Porte neuve de 0,83 × 2,04 dans un mur existant de 0,20 : 0,339 m³ démolis.
    let door = t.door(&w[0]);
    let works = t.works();
    assert_eq!(works.len(), 1);
    assert_eq!(works[0]["kind"], "partial_demolition");
    assert_eq!(works[0]["opening_id"], door);
    let v = works[0]["volume_mm3"].as_f64().unwrap() / 1e9;
    assert!((v - 0.33864).abs() < 1e-9, "{v}");
    // Fenêtre existante démolie : rebouchage neuf.
    let window = t.ok(
        "window.place",
        json!({"wall_id": w[1], "offset": 1000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
    )["opening_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "phase.set",
        json!({"object_ids": [window], "created": "existing"}),
    );
    assert_eq!(t.works().len(), 1);
    t.ok("phase.demolish", json!({"object_ids": [window]}));
    let works = t.works();
    let infill = works.iter().find(|x| x["opening_id"] == window).unwrap();
    assert_eq!(infill["kind"], "infill");
    assert!((infill["volume_mm3"].as_f64().unwrap() - 1200.0 * 1250.0 * 200.0).abs() < 1e-6);
    // Mur neuf : pas de démolition partielle.
    t.ok("phase.set", json!({"object_ids": [w[0]], "created": "new"}));
    assert!(t.works().iter().all(|x| x["opening_id"] != door));
}

#[test]
fn req07_provisoire_et_erreurs() {
    let mut t = T::new();
    let w = t.rect();
    t.ok(
        "phase.set",
        json!({"object_ids": [w[0]], "created": "new", "temporary": true}),
    );
    assert_eq!(t.phase(&w[0])["temporary"], true);
    let room = t.ws.docs[&t.doc].project.levels[0].rooms[0].id.to_string();
    let e = t
        .run(
            "phase.set",
            json!({"object_ids": [room], "created": "existing"}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("phase_not_applicable", "/object_ids/0")
    );
    let unknown = "01890a5d-ac96-774b-bcce-b302099a8057";
    for (cmd, input) in [
        (
            "phase.set",
            json!({"object_ids": [unknown], "created": "new"}),
        ),
        ("phase.demolish", json!({"object_ids": [unknown]})),
        ("phase.restore", json!({"object_ids": [unknown]})),
    ] {
        let e = t.run(cmd, input).unwrap_err();
        assert_eq!(e.code, "object_not_found", "{cmd}");
    }
}
