//! Tests de la story S01.5 : calques et catégories d'objets (tableau « Vérification »).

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
    walls: Vec<Value>,
}

impl T {
    /// Un rectangle de 4 murs au RDC, une porte dans le premier.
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
            walls: Vec::new(),
        };
        t.walls = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [5000, 0], [5000, 4000], [0, 4000]], "closed": true, "thickness": 200}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .clone();
        let w = t.walls[0].clone();
        t.run(
            "door.place",
            json!({"wall_id": w, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
        );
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
    fn layers(&mut self) -> Vec<Value> {
        self.run("layer.list", json!({}))["layers"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn layer(&mut self, name: &str) -> Value {
        self.layers()
            .into_iter()
            .find(|l| l["name"] == name)
            .unwrap_or_else(|| panic!("calque {name}"))
    }
    fn object(&mut self, id: &Value) -> Value {
        self.run("object.get", json!({"object_id": id}))["object"].clone()
    }
}

#[test]
fn req01_req02_req03_categorie_et_calque_par_defaut() {
    let mut t = T::new();
    let w = t.walls[0].clone();
    let o = t.object(&w);
    assert_eq!(o["layer_category"], "wall");
    let murs = t.layer("Murs");
    assert_eq!(murs["default_for"], "wall");
    assert_eq!(o["layer_id"], murs["layer_id"]);
    assert_eq!(murs["object_count"], 4);
    // La porte est dans le calque « Ouvertures ».
    let door = t.run(
        "project.describe",
        json!({"detail": "full", "categories": ["door"]}),
    )["objects"][0]
        .clone();
    assert_eq!(door["layer_id"], t.layer("Ouvertures")["layer_id"]);
    // Un calque par défaut par catégorie, tous protégés.
    assert!(t.layers().iter().all(|l| l["default_for"].is_string()));
}

#[test]
fn req04_req07_req08_creation_deplacement_suppression() {
    let mut t = T::new();
    let releve = t.run(
        "layer.create",
        json!({"name": "Relevé", "color": "#cc3300"}),
    )["layer_id"]
        .clone();
    let l = t.layer("Relevé");
    assert_eq!(l["locked"], false);
    assert_eq!(l["hidden_in"], json!([]));
    assert_eq!(l["color"], "#cc3300");
    let e = t
        .exec("layer.create", json!({"name": "relevé"}))
        .unwrap_err();
    assert_eq!(e.code, "layer_name_taken");
    // REQ-07 : deux murs dans « Relevé ».
    let (w0, w1) = (t.walls[0].clone(), t.walls[1].clone());
    let out = t.run(
        "object.set_layer",
        json!({"object_ids": [w0, w1], "layer_id": releve}),
    );
    assert_eq!(out["count"], 2);
    assert_eq!(t.object(&w0)["layer_id"], releve);
    assert_eq!(t.layer("Relevé")["object_count"], 2);
    assert_eq!(t.layer("Murs")["object_count"], 2);
    let e = t
        .exec(
            "object.set_layer",
            json!({"object_ids": ["01a24f84-4c00-7000-8000-00000000ffff"], "layer_id": releve}),
        )
        .unwrap_err();
    assert_eq!(e.code, "object_not_found");
    // REQ-08 : suppression, les murs reviennent dans « Murs ».
    assert_eq!(
        t.run("layer.delete", json!({"layer_id": releve}))["moved"],
        2
    );
    assert_eq!(t.layer("Murs")["object_count"], 4);
    assert!(t.layers().iter().all(|l| l["name"] != "Relevé"));
    // Annuler remet le calque et ses murs.
    t.run("history.undo", json!({}));
    assert_eq!(t.layer("Relevé")["object_count"], 2);
    assert_eq!(t.object(&w1)["layer_id"], releve);
}

#[test]
fn req05_visibilite_par_vue() {
    let mut t = T::new();
    let murs = t.layer("Murs")["layer_id"].clone();
    t.run(
        "layer.update",
        json!({"layer_id": murs, "visibility": {"plan": false}}),
    );
    assert_eq!(t.layer("Murs")["hidden_in"], json!(["plan"]));
    assert_eq!(
        t.run("view.get", json!({"view_id": "plan"}))["hidden_layers"],
        json!([murs])
    );
    // Masqué dans la vue, toujours décrit.
    assert_eq!(
        t.run("project.describe", json!({"categories": ["wall"]}))["levels"][0]["counts"]["wall"],
        4
    );
    let e = t
        .exec(
            "layer.update",
            json!({"layer_id": murs, "visibility": {"coupe": false}}),
        )
        .unwrap_err();
    assert_eq!(e.code, "view_not_found");
    t.run(
        "layer.update",
        json!({"layer_id": murs, "visibility": {"plan": true}}),
    );
    assert_eq!(t.layer("Murs")["hidden_in"], json!([]));
}

#[test]
fn req06_verrouillage() {
    let mut t = T::new();
    let murs = t.layer("Murs")["layer_id"].clone();
    let w = t.walls[0].clone();
    let height = t.object(&w)["properties"]["height"].clone();
    t.run("layer.update", json!({"layer_id": murs, "locked": true}));
    let e = t
        .exec("wall.update", json!({"wall_id": w, "height": 2000}))
        .unwrap_err();
    assert_eq!(e.code, "layer_locked");
    assert_eq!(e.params["layer"], "Murs");
    assert_eq!(t.object(&w)["properties"]["height"], height);
    let e = t.exec("wall.delete", json!({"wall_id": w})).unwrap_err();
    assert_eq!(e.code, "layer_locked");
    // Créer un mur dans un calque verrouillé est refusé aussi.
    let l0 = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    let e = t
        .exec(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 6000], [3000, 6000]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "layer_locked");
    // Une porte (calque « Ouvertures », déverrouillé) se pose toujours dans un mur verrouillé.
    t.run(
        "door.place",
        json!({"wall_id": t.walls[2].clone(), "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
    );
    // Sortir un objet d'un calque verrouillé est refusé.
    let releve = t.run("layer.create", json!({"name": "Relevé"}))["layer_id"].clone();
    let e = t
        .exec(
            "object.set_layer",
            json!({"object_ids": [w], "layer_id": releve}),
        )
        .unwrap_err();
    assert_eq!(e.code, "layer_locked");
    // Déverrouillé : la modification passe.
    t.run("layer.update", json!({"layer_id": murs, "locked": false}));
    t.run("wall.update", json!({"wall_id": w, "height": 2000}));
    assert_eq!(t.object(&w)["properties"]["height"], 2000.0);
}

#[test]
fn req09_calque_protege() {
    let mut t = T::new();
    let murs = t.layer("Murs")["layer_id"].clone();
    let e = t
        .exec("layer.delete", json!({"layer_id": murs}))
        .unwrap_err();
    assert_eq!(e.code, "layer_protected");
    let e = t
        .exec(
            "layer.delete",
            json!({"layer_id": "01a24f84-4c00-7000-8000-00000000ffff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "layer_not_found");
}

#[test]
fn req10_filtre_par_categorie() {
    let mut t = T::new();
    let only = |v: &Value, cats: &[&str]| {
        v["objects"]
            .as_array()
            .unwrap()
            .iter()
            .all(|o| cats.contains(&o["category"].as_str().unwrap()))
    };
    let v = t.run(
        "project.describe",
        json!({"detail": "full", "categories": ["wall"]}),
    );
    assert_eq!(v["objects"].as_array().unwrap().len(), 4);
    assert!(only(&v, &["wall"]));
    // Catégorie de calque : `opening` couvre portes et fenêtres.
    let v = t.run(
        "project.describe",
        json!({"detail": "full", "categories": ["opening"]}),
    );
    assert_eq!(v["objects"].as_array().unwrap().len(), 1);
    assert!(only(&v, &["door", "window"]));
}
