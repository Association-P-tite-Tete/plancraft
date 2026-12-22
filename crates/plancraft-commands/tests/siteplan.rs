//! S20.3 : plan de masse coté (vue, échelles, retraits aux limites, éléments du terrain,
//! refus sans parcelle, annulation).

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

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        self.run(name, input).expect_err(name)
    }

    fn site(&mut self) -> Value {
        self.ok("site.get", json!({}))
    }

    /// Parcelle 20 × 30 m ; maison 8 × 6 m dont la face extérieure nord est à 3 m de la limite
    /// du haut (murs de 200 mm d'axe à 2,9 m… de la face).
    fn with_house() -> Self {
        let mut t = Self::new();
        t.ok(
            "site.parcel.set",
            json!({"points": [[0, 0], [20000, 0], [20000, 30000], [0, 30000]]}),
        );
        let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[6100, 21100], [13900, 21100], [13900, 26900], [6100, 26900]], "closed": true, "thickness": 200}),
        );
        t
    }
}

#[test]
fn req01_req02_vue_et_echelles() {
    let mut t = T::with_house();
    let out = t.ok("siteplan.create", json!({}));
    assert_eq!(out["scale"], 200);
    let id = out["view_id"].clone();
    let s = t.site();
    assert_eq!(s["plans"][0]["id"], id);
    assert_eq!(s["plans"][0]["name"], "Plan de masse");
    assert_eq!(s["plans"][0]["scale"], 200);
    // 1/500 et toute échelle saisie ; nom numéroté s'il est pris.
    let out = t.ok("siteplan.create", json!({"scale": 500}));
    assert_eq!(out["scale"], 500);
    assert_eq!(t.site()["plans"][1]["name"], "Plan de masse 2");
    let out = t.ok("siteplan.create", json!({"scale": 250, "name": "PCMI2"}));
    assert_eq!(out["scale"], 250);
    assert!(t.err("siteplan.create", json!({"scale": 0})).code == "invalid_input");
    // Suppression, annulable.
    t.ok("siteplan.delete", json!({"view_id": id}));
    assert_eq!(t.site()["plans"].as_array().unwrap().len(), 2);
    t.ok("history.undo", json!({}));
    assert_eq!(t.site()["plans"][0]["id"], id);
    let e = t.err("siteplan.delete", json!({"view_id": "inconnue"}));
    assert_eq!(e.code, "view_not_found");
}

#[test]
fn req03_retraits_aux_limites() {
    let mut t = T::with_house();
    let id = t.ok("siteplan.create", json!({}))["view_id"].clone();
    let out = t.ok("siteplan.setback_dims", json!({"view_id": id}));
    let dims = out["dimensions"].as_array().unwrap();
    assert_eq!(dims.len(), 4, "une cote par limite");
    let by_facing = |f: &str| {
        dims.iter()
            .find(|d| d["facing"] == f)
            .unwrap_or_else(|| panic!("limite {f}"))["distance_mm"]
            .as_f64()
            .unwrap()
    };
    // Maison à 3 m de la limite nord : cote 3,00 m.
    assert_eq!(by_facing("N"), 3000.0);
    assert_eq!(by_facing("S"), 21000.0);
    assert_eq!(by_facing("E"), 6000.0);
    assert_eq!(by_facing("W"), 6000.0);
    let north = dims.iter().find(|d| d["facing"] == "N").unwrap();
    assert_eq!(north["boundary"], 2);
    assert_eq!(north["from"][1], json!(27000.0));
    assert_eq!(north["to"][1], json!(30000.0));
    assert_eq!(t.site()["plans"][0]["setbacks"], true);
    // Nord réglé à droite de la feuille : la limite du haut regarde l'ouest.
    t.ok("site.set_north", json!({"angle_deg": 90}));
    let out = t.ok("siteplan.setback_dims", json!({"view_id": id}));
    let top = out["dimensions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["boundary"] == 2)
        .unwrap()
        .clone();
    assert_eq!(top["facing"], "W");
    // Annulation : les cotes sont retirées.
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    assert!(t.site()["plans"][0].get("setbacks").is_none());
}

#[test]
fn req04_elements_du_terrain() {
    let mut t = T::with_house();
    let mut ids = Vec::new();
    for input in [
        json!({"kind": "access", "position": [10000, 0], "props": {"rotation_deg": 90}}),
        json!({"kind": "parking", "position": [3000, 5000]}),
        json!({"kind": "parking", "points": [[14000, 2000], [19000, 2000], [19000, 4500], [14000, 4500]]}),
        json!({"kind": "fence", "points": [[0, 0], [20000, 0]]}),
        json!({"kind": "tree", "position": [3000, 25000], "props": {"size_mm": 6000}}),
        json!({"kind": "water", "position": [9000, 500], "props": {"label": "Compteur"}}),
        json!({"kind": "electricity", "points": [[11000, 0], [11000, 21000]]}),
        json!({"kind": "sewer", "points": [[8000, 21000], [8000, 0]]}),
    ] {
        ids.push(t.ok("site.feature.place", input)["feature_id"].clone());
    }
    let s = t.site();
    let f = s["features"].as_array().unwrap();
    assert_eq!(f.len(), 8);
    assert_eq!(f[0]["kind"], "access");
    assert_eq!(f[0]["rotation_deg"], json!(90.0));
    assert_eq!(f[4]["size_mm"], json!(6000.0));
    assert_eq!(f[5]["label"], "Compteur");
    assert_eq!(f[6]["points"].as_array().unwrap().len(), 2);
    // Entrées refusées.
    for bad in [
        json!({"kind": "tree", "points": [[0, 0], [1, 1]]}),
        json!({"kind": "fence", "position": [0, 0]}),
        json!({"kind": "fence", "points": [[0, 0]]}),
        json!({"kind": "water"}),
        json!({"kind": "water", "position": [0, 0], "points": [[0, 0], [1, 0]]}),
        json!({"kind": "parking", "points": [[0, 0], [10, 10], [10, 0], [0, 10]]}),
        json!({"kind": "tree", "position": [0, 0], "props": {"size_mm": -5}}),
    ] {
        assert_eq!(
            t.err("site.feature.place", bad.clone()).code,
            "invalid_input",
            "{bad}"
        );
    }
    // Retrait, puis annulation.
    t.ok("site.feature.delete", json!({"feature_id": ids[0]}));
    assert_eq!(t.site()["features"].as_array().unwrap().len(), 7);
    t.ok("history.undo", json!({}));
    assert_eq!(t.site()["features"][0]["id"], ids[0]);
    t.ok("history.undo", json!({}));
    assert_eq!(t.site()["features"].as_array().unwrap().len(), 7);
    let e = t.err(
        "site.feature.delete",
        json!({"feature_id": "01a24f84-4c00-7000-8000-0000000000ff"}),
    );
    assert_eq!(e.code, "feature_not_found");
}

#[test]
fn req07_sans_parcelle() {
    let mut t = T::new();
    let e = t.err("siteplan.create", json!({}));
    assert_eq!(e.code, "parcel_missing");
    assert!(e.message("fr").contains("parcelle"));
    // Vue créée puis parcelle retirée par annulation : retraits refusés.
    t.ok(
        "site.parcel.set",
        json!({"points": [[0, 0], [20000, 0], [20000, 30000]]}),
    );
    let id = t.ok("siteplan.create", json!({}))["view_id"].clone();
    let mut p = t.ws.docs[&t.doc].project.clone();
    p.site.parcel = None;
    t.ws.docs.get_mut(&t.doc).unwrap().project = p;
    let e = t.err("siteplan.setback_dims", json!({"view_id": id}));
    assert_eq!(e.code, "parcel_missing");
}

#[test]
fn retraits_sans_bati() {
    let mut t = T::new();
    t.ok(
        "site.parcel.set",
        json!({"points": [[0, 0], [20000, 0], [20000, 30000]]}),
    );
    let id = t.ok("siteplan.create", json!({}))["view_id"].clone();
    let out = t.ok("siteplan.setback_dims", json!({"view_id": id}));
    assert!(out["dimensions"].as_array().unwrap().is_empty());
}
