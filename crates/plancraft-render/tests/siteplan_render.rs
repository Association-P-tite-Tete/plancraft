//! Tests de rendu de la story S20.3 : plan de masse (scène, échelles, symboles, altitudes et
//! nord, pose sur une feuille A3 à l'échelle, image par `view.render`).

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{Env, Registry, Workspace};
use plancraft_model::{ProjectId, SitePlan};
use plancraft_render::command::registry;
use plancraft_render::scene::{bbox, Item};
use plancraft_render::sheet::sheet_scene;
use plancraft_render::siteplan::siteplan_scene;
use plancraft_render::Scene;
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
    /// Parcelle 20 × 30 m, maison 8 × 6 m à 3 m de la limite nord, un bâtiment existant de
    /// référence, altitudes et nord réglés.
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
        let mut t = Self { reg, ws, doc };
        t.ok(
            "site.parcel.set",
            json!({"points": [[0, 0], [20000, 0], [20000, 30000], [0, 30000]]}),
        );
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[6100, 21100], [13900, 21100], [13900, 26900], [6100, 26900]], "closed": true, "thickness": 200}),
        );
        t.ok(
            "site.set_altitude",
            json!({"ground_ngf_m": 245.3, "level0_ngf_m": 245.5}),
        );
        t.ok("site.set_north", json!({"angle_deg": 15}));
        let doc = t.doc.clone();
        t.ws.docs
            .get_mut(&doc)
            .unwrap()
            .project
            .site
            .reference_buildings = vec![plancraft_model::ReferenceBuilding {
            polygon: vec![[1000.0, 1000.0], [4000.0, 1000.0], [4000.0, 3000.0]],
            kind: "light".into(),
        }];
        t
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn plan(&self, id: &Value) -> SitePlan {
        let id: ProjectId = id.as_str().unwrap().parse().unwrap();
        self.ws.docs[&self.doc]
            .project
            .site
            .plans
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .clone()
    }

    fn scene(&self, id: &Value) -> Scene {
        let p = &self.ws.docs[&self.doc].project;
        siteplan_scene(p, &self.plan(id)).unwrap().0
    }
}

fn of<'a>(scene: &'a Scene, category: &str) -> Vec<&'a Item> {
    scene
        .items
        .iter()
        .filter(|i| i.category == category)
        .collect()
}

fn texts(scene: &Scene) -> Vec<String> {
    scene.items.iter().filter_map(|i| i.text.clone()).collect()
}

#[test]
fn req01_parcelle_bati_projete_et_existant() {
    let mut t = T::new();
    let id = t.ok("siteplan.create", json!({}))["view_id"].clone();
    let s = t.scene(&id);
    assert_eq!(of(&s, "parcel").len(), 1);
    let b = of(&s, "siteplan_building");
    assert_eq!(b.len(), 1, "emprise projetée en aplat");
    let e = bbox(b[0].shape.points().iter());
    assert_eq!(e, [6000.0, 21000.0, 14000.0, 27000.0]);
    assert_eq!(of(&s, "site_building").len(), 1, "bâtiment existant");
}

#[test]
fn req02_echelle_appliquee() {
    let mut t = T::new();
    let a = t.ok("siteplan.create", json!({}))["view_id"].clone();
    let b = t.ok("siteplan.create", json!({"scale": 500}))["view_id"].clone();
    // Textes de 2,5 mm sur le papier : 500 mm du dessin au 1/200, 1 250 mm au 1/500.
    let height = |s: &Scene| {
        let a = s
            .items
            .iter()
            .find(|i| i.text.is_some())
            .unwrap()
            .shape
            .points()
            .to_vec();
        (a[2][1] - a[0][1]).abs()
    };
    assert!((height(&t.scene(&a)) - 500.0).abs() < 1e-6);
    assert!((height(&t.scene(&b)) - 1250.0).abs() < 1e-6);
}

#[test]
fn req03_cotes_de_retrait_dessinees() {
    let mut t = T::new();
    let id = t.ok("siteplan.create", json!({}))["view_id"].clone();
    assert!(of(&t.scene(&id), "dimension").is_empty());
    t.ok("siteplan.setback_dims", json!({"view_id": id}));
    let s = t.scene(&id);
    assert_eq!(of(&s, "dimension").len(), 4);
    let tx = texts(&s);
    assert!(tx.contains(&"3,00".to_owned()), "{tx:?}");
    assert!(tx.contains(&"21,00".to_owned()), "{tx:?}");
}

#[test]
fn req04_symboles_poses() {
    let mut t = T::new();
    t.ok(
        "site.feature.place",
        json!({"kind": "access", "position": [10000, 0], "props": {"rotation_deg": 90}}),
    );
    t.ok(
        "site.feature.place",
        json!({"kind": "water", "position": [9000, 500], "props": {"label": "Compteur"}}),
    );
    t.ok(
        "site.feature.place",
        json!({"kind": "sewer", "points": [[8000, 21000], [8000, 0]]}),
    );
    t.ok(
        "site.feature.place",
        json!({"kind": "tree", "position": [3000, 25000]}),
    );
    t.ok(
        "site.feature.place",
        json!({"kind": "parking", "position": [3000, 5000]}),
    );
    t.ok(
        "site.feature.place",
        json!({"kind": "fence", "points": [[0, 0], [20000, 0]]}),
    );
    let id = t.ok("siteplan.create", json!({}))["view_id"].clone();
    let s = t.scene(&id);
    assert!(of(&s, "site_feature").len() >= 6);
    assert_eq!(of(&s, "site_network").len(), 1, "tracé de l'assainissement");
    let tx = texts(&s);
    for m in ["AEP", "EU", "P", "Compteur"] {
        assert!(tx.contains(&m.to_owned()), "{m} : {tx:?}");
    }
}

#[test]
fn req05_altitudes_et_nord() {
    let mut t = T::new();
    let id = t.ok("siteplan.create", json!({}))["view_id"].clone();
    let s = t.scene(&id);
    let tx = texts(&s);
    assert!(tx.contains(&"TN 245,30 NGF".to_owned()), "{tx:?}");
    assert!(tx.contains(&"Niv. 0,00 = 245,50 NGF".to_owned()), "{tx:?}");
    let arrow = of(&s, "north_arrow");
    assert!(arrow.len() >= 3, "pointe, tige, lettre N");
    // Flèche à droite de la parcelle.
    let b = bbox(arrow.iter().flat_map(|i| i.shape.points().iter()));
    assert!(b[0] > 20000.0, "{b:?}");
    // Tous les caractères des marques ont un dessin.
    for m in &tx {
        assert!(plancraft_render::text::drawable(m), "{m}");
    }
}

#[test]
fn req06_planche_a3_au_1_200() {
    let mut t = T::new();
    let id = t.ok("siteplan.create", json!({}))["view_id"].clone();
    let sheet = t.ok(
        "sheet.create",
        json!({"name": "PCMI2", "format": "A3", "orientation": "landscape"}),
    )["sheet_id"]
        .clone();
    t.ok(
        "viewport.add",
        json!({"sheet_id": sheet, "view_id": id, "rect_mm": [20, 20, 300, 250]}),
    );
    let p = &t.ws.docs[&t.doc].project;
    let sh = p
        .sheets
        .iter()
        .find(|s| s.id.to_string() == sheet.as_str().unwrap())
        .unwrap();
    let scene = sheet_scene(p, sh).unwrap();
    // Parcelle de 20 m : 100 mm sur la feuille au 1/200.
    let parcel: Vec<&Item> = scene
        .items
        .iter()
        .filter(|i| i.category == "parcel")
        .collect();
    assert_eq!(parcel.len(), 1);
    let e = bbox(parcel[0].shape.points().iter());
    assert!((e[2] - e[0] - 100.0).abs() < 1e-6, "{e:?}");
    assert!((e[3] - e[1] - 150.0).abs() < 1e-6, "{e:?}");
}

#[test]
fn image_par_view_render() {
    let mut t = T::new();
    let id = t.ok("siteplan.create", json!({}))["view_id"].clone();
    t.ok("siteplan.setback_dims", json!({"view_id": id}));
    if gpu::open(plancraft_render::Adapter::Auto).is_none() {
        return;
    }
    let out = t.ok(
        "view.render",
        json!({"view": id, "width": 400, "height": 300}),
    );
    assert_eq!(out["scale"], "1:200");
    assert!(out["png_base64"].as_str().unwrap().len() > 100);
}
