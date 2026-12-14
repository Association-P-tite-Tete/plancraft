//! S06.6 : vues enregistrées (`view.save`, `view.update`, `view.delete`, `view.list`,
//! `view.apply`) et vues fournies.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_model::LayerCategory;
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
        Self { reg, ws, doc }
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

    fn views(&mut self) -> Vec<Value> {
        self.ok("view.list", json!({}))["views"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn view(&mut self, name: &str) -> Value {
        self.views()
            .into_iter()
            .find(|v| v["name"] == name)
            .unwrap_or_else(|| panic!("vue {name}"))
    }

    fn layer(&self, c: LayerCategory) -> String {
        self.ws.docs[&self.doc]
            .project
            .default_layer(c)
            .unwrap()
            .id
            .to_string()
    }
}

#[test]
fn req03_vues_fournies_a_la_creation() {
    let mut t = T::new();
    let views = t.views();
    let names: Vec<&str> = views.iter().map(|v| v["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "Plan général",
            "Électricité",
            "Plomberie",
            "Démolition",
            "Projet",
            "Lots",
            "Métrés"
        ]
    );
    // REQ-04 : un style par vue.
    let styles: Vec<&str> = views
        .iter()
        .map(|v| v["style_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        styles,
        [
            "standard",
            "electricite",
            "plomberie",
            "standard",
            "standard",
            "lots",
            "takeoff"
        ]
    );
    // Électricité : calques utiles seulement.
    let elec = &views[1];
    assert_eq!(elec["builtin"], "electrical");
    let layers: Vec<String> = elec["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert!(layers.contains(&t.layer(LayerCategory::Electrical)));
    assert!(!layers.contains(&t.layer(LayerCategory::Plumbing)));
    assert!(!layers.contains(&t.layer(LayerCategory::Furniture)));
    assert!(views[0].get("layers").is_none());
    assert_eq!(views[3]["phase"], "demolition");
    assert_eq!(views[4]["phase"], "project");
    assert!(views
        .iter()
        .all(|v| v["kind"] == "plan" && v["scale"] == "1:50"));
}

#[test]
fn req01_req10_enregistrer_depuis_la_vue_ouverte() {
    let mut t = T::new();
    let r1 = t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    let furniture = t.layer(LayerCategory::Furniture);
    t.ok(
        "view.plan.set",
        json!({"view_id": "plan", "level_id": r1, "scale": "1:100"}),
    );
    t.ok(
        "layer.update",
        json!({"layer_id": furniture, "visibility": {"plan": false}}),
    );
    let id = t.ok(
        "view.save",
        json!({"name": "Élec R+1", "style_id": "electricite", "phase": "existing"}),
    )["view_id"]
        .clone();
    let v = t.view("Élec R+1");
    assert_eq!(v["view_id"], id);
    assert_eq!(v["level_id"], r1);
    assert_eq!(v["scale"], "1:100");
    assert_eq!(v["style_id"], "electricite");
    assert_eq!(v["phase"], "existing");
    assert_eq!(v["kind"], "plan");
    assert!(v.get("builtin").is_none());
    let layers = v["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 9);
    assert!(!layers.contains(&json!(furniture)));
    // Cadrage : la partie visible de la vue ouverte.
    let visible = t.ok("view.get", json!({"view_id": "plan"}))["visible"].clone();
    assert_eq!(v["bbox"], visible);
    // Annuler l'enregistrement retire la vue.
    t.ok("history.undo", json!({}));
    assert_eq!(t.views().len(), 7);
}

#[test]
fn req02_appliquer_une_vue_enregistree() {
    let mut t = T::new();
    let rdc = t.ok("view.get", json!({"view_id": "plan"}))["level_id"].clone();
    let r1 = t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    let elec = t.view("Électricité")["view_id"].clone();
    // Électricité au R+1 enregistrée sous un autre nom.
    let elec_layers = t.view("Électricité")["layers"].clone();
    let id = t.ok(
        "view.save",
        json!({
            "name": "Élec R+1",
            "level_id": r1,
            "layers": elec_layers,
            "style_id": "electricite",
            "scale": "1:75",
            "bbox": [0.0, 0.0, 8000.0, 6000.0],
        }),
    )["view_id"]
        .clone();
    t.ok("view.plan.set", json!({"view_id": "plan", "level_id": rdc}));
    let undo_before = t.ws.docs[&t.doc].history.len();
    t.ok("view.apply", json!({"view_id": id}));
    let g = t.ok("view.get", json!({"view_id": "plan"}));
    assert_eq!(g["level_id"], r1);
    assert_eq!(g["style_id"], "electricite");
    assert_eq!(g["scale"], "1:75");
    assert_eq!(g["center"], json!([4000.0, 3000.0]));
    let hidden = g["hidden_layers"].as_array().unwrap();
    assert!(hidden.contains(&json!(t.layer(LayerCategory::Plumbing))));
    assert!(!hidden.contains(&json!(t.layer(LayerCategory::Electrical))));
    // État d'affichage seulement : rien dans l'historique.
    assert_eq!(t.ws.docs[&t.doc].history.len(), undo_before);
    // Vue fournie sans niveau : le niveau affiché reste ; tous les calques revenus avec
    // « Plan général », phase de « Démolition ».
    t.ok("view.apply", json!({"view_id": elec}));
    assert_eq!(t.ok("view.get", json!({"view_id": "plan"}))["level_id"], r1);
    let demolition = t.view("Démolition")["view_id"].clone();
    t.ok("view.apply", json!({"view_id": demolition}));
    let g = t.ok("view.get", json!({"view_id": "plan"}));
    assert!(g.get("hidden_layers").is_none());
    assert_eq!(g["phase"], "demolition");
    assert_eq!(g["style_id"], "standard");
    let e = t
        .run(
            "view.apply",
            json!({"view_id": id, "target_view_id": "autre"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "view_not_found");
}

#[test]
fn req08_nom_unique() {
    let mut t = T::new();
    let e = t
        .run("view.save", json!({"name": "électricité"}))
        .unwrap_err();
    assert_eq!(e.code, "view_name_taken");
    assert_eq!(e.path, "/name");
    let id = t.ok("view.save", json!({"name": "Élec RDC"}))["view_id"].clone();
    let e = t
        .run("view.update", json!({"view_id": id, "name": "Projet"}))
        .unwrap_err();
    assert_eq!(e.code, "view_name_taken");
    // Garder son propre nom est permis.
    t.ok("view.update", json!({"view_id": id, "name": "élec rdc"}));
}

#[test]
fn modifier_supprimer_annuler() {
    let mut t = T::new();
    let id = t.ok("view.save", json!({"name": "Élec RDC"}))["view_id"].clone();
    t.ok(
        "view.update",
        json!({"view_id": id, "style_id": "plomberie", "layers": null, "bbox": null, "scale": "1:20"}),
    );
    let v = t.view("Élec RDC");
    assert_eq!(v["style_id"], "plomberie");
    assert_eq!(v["scale"], "1:20");
    assert!(v.get("layers").is_none() && v.get("bbox").is_none());
    t.ok("history.undo", json!({}));
    assert_eq!(t.view("Élec RDC")["style_id"], "standard");
    t.ok("view.delete", json!({"view_id": id}));
    assert_eq!(t.views().len(), 7);
    t.ok("history.undo", json!({}));
    assert_eq!(t.views().len(), 8);
    // Erreurs.
    let unknown = "01890a5d-ac96-774b-bcce-b302099a8057";
    for (cmd, input) in [
        ("view.delete", json!({"view_id": unknown})),
        ("view.update", json!({"view_id": unknown, "name": "X"})),
        ("view.apply", json!({"view_id": unknown})),
    ] {
        assert_eq!(
            t.run(cmd, input).unwrap_err().code,
            "view_not_found",
            "{cmd}"
        );
    }
    let e = t
        .run("view.update", json!({"view_id": id, "level_id": unknown}))
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let e = t
        .run("view.update", json!({"view_id": id, "style_id": "fluo"}))
        .unwrap_err();
    assert_eq!(e.code, "style_not_found");
    let e = t
        .run("view.update", json!({"view_id": id, "layers": [unknown]}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("layer_not_found", "/layers/0")
    );
    let e = t
        .run("view.save", json!({"name": "Y", "bbox": [0, 0, 0, 10]}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req07_vue_vivante_niveau_ou_calque_disparu() {
    let mut t = T::new();
    let r1 = t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    let id = t.ok("view.save", json!({"name": "R+1", "level_id": r1}))["view_id"].clone();
    // Un mur ajouté apparaît dans la vue : elle ne garde que des réglages.
    t.ok(
        "wall.create",
        json!({"level_id": r1, "points": [[0, 0], [4000, 0]]}),
    );
    let p = &t.ws.docs[&t.doc].project;
    assert!(p
        .views
        .iter()
        .all(|v| v.name != "R+1" || v.level_id.is_some()));
    // Niveau supprimé : la vue s'applique sans lui.
    t.ok("level.delete", json!({"level_id": r1, "force": true}));
    t.ok("view.apply", json!({"view_id": id}));
    let g = t.ok("view.get", json!({"view_id": "plan"}));
    assert_ne!(g["level_id"], r1);
}
