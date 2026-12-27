//! S17.9 : nomenclatures des objets, sanitaires, électroménager et équipements CVC.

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
    /// Mur bas (y = 0) du rectangle de 10 × 4 m.
    wall: String,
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
        ws.docs.get_mut(&doc).unwrap().project.display_units.length =
            plancraft_model::LengthUnit::Millimeter;
        let mut t = Self {
            reg,
            ws,
            doc,
            level: level.clone(),
            wall: String::new(),
        };
        t.wall = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [10000, 0], [10000, 4000], [0, 4000]],
                   "closed": true, "thickness": 200, "height": 2500}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned();
        t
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

    fn object(&mut self, item: &str, point: [f64; 2]) -> String {
        let l = self.level.clone();
        self.ok(
            "library.place",
            json!({"item_id": item, "level_id": l, "point": point}),
        )["object_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn cabinet(&mut self, point: [f64; 2]) -> String {
        let l = self.level.clone();
        self.ok(
            "kitchen.cabinet.place",
            json!({"level_id": l, "kind": "base", "width_mm": 600, "point": point}),
        )["cabinet_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn fixture(&mut self, kind: &str, point: [f64; 2]) -> String {
        let l = self.level.clone();
        self.ok(
            "plumb.fixture.place",
            json!({"level_id": l, "kind": kind, "point": point}),
        )["fixture_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn appliance(&mut self, kind: &str, point: [f64; 2], power: f64) {
        let l = self.level.clone();
        self.ok(
            "kitchen.appliance.place",
            json!({"kind": kind, "level_id": l, "point": point, "power_w": power}),
        );
    }

    fn hvac(&mut self, kind: &str, point: [f64; 2], props: Value) {
        let l = self.level.clone();
        self.ok(
            "hvac.place",
            json!({"type": kind, "host": {"level_id": l}, "position": point, "props": props}),
        );
    }

    fn schedule(&mut self, input: Value) -> String {
        self.ok("schedule.create", input)["schedule_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn table(&mut self, id: &str) -> Value {
        self.ok("schedule.compute", json!({"schedule_id": id}))
    }

    /// Valeurs de la colonne `prop` de chaque ligne.
    fn column(&mut self, category: &str, prop: &str) -> Vec<String> {
        let s = self.schedule(json!({"category": category, "columns": [{"prop": prop}]}));
        let t = self.table(&s);
        rows(&t)
            .iter()
            .map(|r| r["values"][0].as_str().unwrap().to_owned())
            .collect()
    }
}

fn rows(t: &Value) -> Vec<Value> {
    t["rows"].as_array().unwrap().clone()
}

/// REQ-01 : 2 chaises, 1 table et 3 caissons donnent 6 lignes `furniture` ; un sanitaire n'y
/// est pas compté (il va en `plumbing`).
#[test]
fn req01_meubles() {
    let mut t = T::new();
    t.object("chair", [1000.0, 2000.0]);
    t.object("chair", [1600.0, 2000.0]);
    t.object("dining-table-4", [1300.0, 2800.0]);
    for i in 0..3 {
        t.cabinet([5000.0 + 600.0 * f64::from(i), 1000.0]);
    }
    t.fixture("washbasin", [8000.0, 300.0]);
    let names = t.column("furniture", "name");
    assert_eq!(names.len(), 6, "{names:?}");
    assert_eq!(names.iter().filter(|n| *n == "Chaise").count(), 2);
    assert_eq!(names.iter().filter(|n| *n == "Meuble bas").count(), 3);
    let refs = t.column("furniture", "reference");
    assert!(refs.contains(&"chair".to_owned()) && refs.contains(&"dining-table-4".to_owned()));
}

/// REQ-02 : lavabo et WC, avec leur type et leurs raccordements.
#[test]
fn req02_sanitaires() {
    let mut t = T::new();
    t.fixture("washbasin", [2000.0, 300.0]);
    t.fixture("wc", [4000.0, 300.0]);
    let s = t.schedule(json!({"category": "plumbing",
        "columns": [{"prop": "kind"}, {"prop": "connections"}], "sort": [{"prop": "kind"}]}));
    let tab = t.table(&s);
    let r = rows(&tab);
    assert_eq!(r.len(), 2);
    assert_eq!(r[0]["values"][0], "Lavabo");
    assert_eq!(r[0]["values"][1], "Eau froide, Eau chaude, Évacuation");
    assert_eq!(r[1]["values"][0], "WC posé");
    assert_eq!(r[1]["values"][1], "Eau froide, Évacuation");
}

/// REQ-03 : four de 3 000 W et plaque de 7 200 W, avec leur puissance ; le libellé porte l'unité.
#[test]
fn req03_electromenager() {
    let mut t = T::new();
    t.appliance("oven", [2000.0, 1000.0], 3000.0);
    t.appliance("hob", [3000.0, 1000.0], 7200.0);
    let s = t.schedule(json!({"category": "appliances",
        "columns": [{"prop": "kind"}, {"prop": "power"}], "sort": [{"prop": "power"}]}));
    let tab = t.table(&s);
    assert_eq!(tab["columns"][1]["label"], "Puissance (W)");
    let r = rows(&tab);
    assert_eq!(r.len(), 2);
    assert_eq!(r[0]["values"], json!(["Four", "3000"]));
    assert_eq!(r[1]["values"], json!(["Plaque de cuisson", "7200"]));
}

/// REQ-04 : 3 radiateurs, 1 PAC et 2 bouches, avec puissance ou débit.
#[test]
fn req04_equipements_cvc() {
    let mut t = T::new();
    for i in 0..3 {
        t.hvac(
            "radiator",
            [1000.0 + 2000.0 * f64::from(i), 1000.0],
            json!({"power_w": 1500}),
        );
    }
    t.hvac(
        "heat_pump_indoor",
        [8000.0, 2000.0],
        json!({"power_w": 8000, "airflow_m3h": 600}),
    );
    for i in 0..2 {
        t.hvac(
            "extract_vent",
            [2000.0 + 3000.0 * f64::from(i), 3000.0],
            json!({"airflow_m3h": 45}),
        );
    }
    let s = t.schedule(json!({"category": "hvac",
        "columns": [{"prop": "kind"}, {"prop": "power"}, {"prop": "airflow"}]}));
    let tab = t.table(&s);
    assert_eq!(tab["columns"][2]["label"], "Débit (m³/h)");
    let r = rows(&tab);
    assert_eq!(r.len(), 6);
    let radiators: Vec<&Value> = r.iter().filter(|x| x["values"][0] == "Radiateur").collect();
    assert_eq!(radiators.len(), 3);
    assert!(radiators.iter().all(|x| x["values"][1] == "1500"));
    let vents: Vec<&Value> = r.iter().filter(|x| x["values"][2] == "45").collect();
    assert_eq!(vents.len(), 2);
    assert!(r
        .iter()
        .any(|x| x["values"][1] == "8000" && x["values"][2] == "600"));
}

/// REQ-05 : au moins repère, niveau, pièce, nom, largeur, profondeur, hauteur, référence et
/// quantité dans chaque nouvelle catégorie.
#[test]
fn req05_proprietes_minimales() {
    let mut t = T::new();
    let out = t.ok("schedule.categories", json!({}));
    let cats = out["categories"].as_array().unwrap();
    for name in ["furniture", "plumbing", "appliances", "hvac"] {
        let c = cats.iter().find(|c| c["category"] == name).unwrap();
        let props: Vec<&str> = c["properties"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["prop"].as_str().unwrap())
            .collect();
        for p in [
            "mark",
            "level",
            "room",
            "name",
            "width",
            "depth",
            "height",
            "reference",
            "quantity",
        ] {
            assert!(props.contains(&p), "{name} sans {p}");
        }
    }
    let labels: Vec<&str> = cats.iter().map(|c| c["label"].as_str().unwrap()).collect();
    assert!(labels.contains(&"Électroménager") && labels.contains(&"Chauffage et ventilation"));
}

/// REQ-06 : 4 chaises identiques fusionnées en une ligne de quantité 4 ; une chaise redimensionnée
/// reste à part.
#[test]
fn req06_fusion() {
    let mut t = T::new();
    for i in 0..4 {
        t.object("chair", [1000.0 + 600.0 * f64::from(i), 2000.0]);
    }
    let big = t.object("chair", [5000.0, 2000.0]);
    t.ok(
        "object.resize",
        json!({"object_id": big, "size_mm": [600, 600, 900]}),
    );
    let s = t.schedule(json!({"category": "furniture", "group": true,
        "columns": [{"prop": "name"}, {"prop": "width"}, {"prop": "depth"}, {"prop": "height"},
                    {"prop": "quantity"}]}));
    let tab = t.table(&s);
    let r = rows(&tab);
    assert_eq!(r.len(), 2, "{r:?}");
    let four = r.iter().find(|x| x["quantity"] == 4).unwrap();
    assert_eq!(four["values"][4], "4");
    assert_eq!(four["object_ids"].as_array().unwrap().len(), 4);
    let one = r.iter().find(|x| x["quantity"] == 1).unwrap();
    assert_eq!(
        one["values"][1], "600",
        "dimensions après redimensionnement"
    );
}

/// REQ-06 : la fusion sépare deux modèles ou deux tailles même quand les colonnes affichées ne les
/// distinguent pas ; les appareils électriques gardent leur colonne « Postes ».
#[test]
fn req06_modeles_et_tailles_hors_colonnes() {
    let mut t = T::new();
    t.object("dining-table-4", [1000.0, 2000.0]);
    t.object("dining-table-6", [3000.0, 2000.0]);
    let big = t.object("dining-table-6", [6000.0, 2000.0]);
    t.ok(
        "object.resize",
        json!({"object_id": big, "size_mm": [2000, 900, 750]}),
    );
    let s = t.schedule(json!({"category": "furniture", "group": true,
        "columns": [{"prop": "kind"}, {"prop": "quantity"}]}));
    let tab = t.table(&s);
    let r = rows(&tab);
    assert_eq!(r.len(), 3, "{r:?}");
    assert!(r.iter().all(|x| x["values"][1] == "1"));

    let l = t.level.clone();
    for (x, n) in [(1000, 1), (2000, 2), (3000, 2)] {
        t.ok(
            "elec.place",
            json!({"level_id": l, "kind": "socket", "point": [x, 100], "quantity": n}),
        );
    }
    let s = t.schedule(json!({"category": "electrical", "group": true,
        "columns": [{"prop": "kind"}, {"prop": "quantity"}]}));
    let tab = t.table(&s);
    let mut got: Vec<(String, u64)> = rows(&tab)
        .iter()
        .map(|x| {
            let gangs = x["values"][1].as_str().unwrap().to_owned();
            (gangs, x["quantity"].as_u64().unwrap())
        })
        .collect();
    got.sort();
    assert_eq!(got, [("1".to_owned(), 1), ("2".to_owned(), 2)]);
}

/// REQ-03 : la puissance se donne après la pose, s'efface et s'annule ; sans elle, la case est
/// vide.
#[test]
fn req03_puissance_modifiable() {
    let mut t = T::new();
    let l = t.level.clone();
    let id = t.ok(
        "kitchen.appliance.place",
        json!({"kind": "oven", "level_id": l, "point": [2000, 1000]}),
    )["appliance_id"]
        .clone();
    assert_eq!(t.column("appliances", "power"), [""]);
    t.ok(
        "kitchen.appliance.update",
        json!({"appliance_id": id, "power_w": 3000}),
    );
    assert_eq!(t.column("appliances", "power"), ["3000"]);
    let e = t
        .run(
            "kitchen.appliance.update",
            json!({"appliance_id": id, "power_w": -1}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    // Absente : inchangée ; `null` : effacée ; annuler la remet.
    t.ok("kitchen.appliance.update", json!({"appliance_id": id}));
    assert_eq!(t.column("appliances", "power"), ["3000"]);
    t.ok(
        "kitchen.appliance.update",
        json!({"appliance_id": id, "power_w": null}),
    );
    let power = |t: &T| t.ws.docs[&t.doc].project.levels[0].appliances[0].power_w;
    assert_eq!(power(&t), None);
    t.ok("history.undo", json!({}));
    assert_eq!(power(&t), Some(3000.0));
    let e = t
        .run(
            "kitchen.appliance.update",
            json!({"appliance_id": l, "power_w": 1}),
        )
        .unwrap_err();
    assert_eq!(e.code, "appliance_not_found");
}

/// REQ-04, REQ-08 : un radiateur accroché au mur est dans la pièce qu'il regarde ; un plancher
/// chauffant a l'emprise de sa zone.
#[test]
fn req08_equipement_mural_et_zone() {
    let mut t = T::new();
    let wall = t.wall.clone();
    let l = t.level.clone();
    t.ok(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": wall}, "position": [2000, 200]}),
    );
    t.ok(
        "hvac.place",
        json!({"type": "underfloor_heating", "host": {"level_id": l},
               "zone": [[1000, 1000], [4000, 1000], [4000, 3000], [1000, 3000]]}),
    );
    let s = t.schedule(json!({"category": "hvac",
        "columns": [{"prop": "kind"}, {"prop": "room"}, {"prop": "width"}],
        "sort": [{"prop": "kind"}]}));
    let tab = t.table(&s);
    let r = rows(&tab);
    assert_eq!(r.len(), 2);
    assert!(r.iter().all(|x| x["values"][1] != "Hors pièce"), "{r:?}");
    assert_eq!(r[0]["values"][2], "3000", "{r:?}");
}

/// REQ-07 : une nomenclature numérotée de meubles pose un repère par objet, lu par le plan.
#[test]
fn req07_reperes() {
    let mut t = T::new();
    let a = t.object("chair", [1000.0, 2000.0]);
    let b = t.object("chair", [2000.0, 2000.0]);
    t.schedule(json!({"category": "furniture", "numbering": {"pattern": "M{n:03}"}}));
    let p = &t.ws.docs[&t.doc].project;
    let marks = plancraft_commands::schedule::plan_marks(p);
    let texts: Vec<(String, String)> = marks
        .iter()
        .map(|(_, o, _, m)| (o.to_string(), m.clone()))
        .collect();
    assert!(texts.contains(&(a, "M001".into())), "{texts:?}");
    assert!(texts.contains(&(b, "M002".into())), "{texts:?}");
}

/// REQ-08 : pièce par le point d'insertion, « hors pièce » en dehors.
#[test]
fn req08_piece() {
    let mut t = T::new();
    t.object("chair", [1000.0, 2000.0]);
    t.object("chair", [15000.0, 2000.0]);
    let rooms = t.column("furniture", "room");
    assert_eq!(rooms.len(), 2);
    assert!(rooms.contains(&"Hors pièce".to_owned()), "{rooms:?}");
    assert!(rooms.iter().any(|r| r != "Hors pièce" && !r.is_empty()));
}

/// REQ-09 : catégorie absente refusée, projet inchangé.
#[test]
fn req09_categorie_inconnue() {
    let mut t = T::new();
    let before = t.ws.docs[&t.doc].project.clone();
    let e = t
        .run("schedule.create", json!({"category": "vehicles"}))
        .unwrap_err();
    assert_eq!(e.code, "unknown_category");
    assert_eq!(t.ws.docs[&t.doc].project, before);
}

/// Vérification de la story : une cuisine (caissons, four, plaque), un lavabo et un radiateur ;
/// chaque objet apparaît une fois, dans une seule catégorie, avec sa pièce.
#[test]
fn verification_cuisine_lavabo_radiateur() {
    let mut t = T::new();
    t.cabinet([2000.0, 400.0]);
    t.cabinet([2600.0, 400.0]);
    t.appliance("oven", [2000.0, 1500.0], 3000.0);
    t.appliance("hob", [2600.0, 1500.0], 7200.0);
    t.fixture("washbasin", [6000.0, 300.0]);
    t.hvac("radiator", [8000.0, 2000.0], json!({"power_w": 1000}));
    let mut all = Vec::new();
    for (c, n) in [
        ("furniture", 2),
        ("appliances", 2),
        ("plumbing", 1),
        ("hvac", 1),
    ] {
        let s = t.schedule(json!({"category": c}));
        let tab = t.table(&s);
        assert_eq!(rows(&tab).len(), n, "{c}");
        let room = tab["columns"]
            .as_array()
            .unwrap()
            .iter()
            .position(|x| x["prop"] == "room")
            .expect("colonne pièce par défaut");
        for r in rows(&tab) {
            assert!(!r["values"][room].as_str().unwrap().is_empty());
            all.extend(r["object_ids"].as_array().unwrap().clone());
        }
    }
    let n = all.len();
    all.sort_by_key(|v| v.to_string());
    all.dedup();
    assert_eq!(all.len(), n, "un objet dans deux catégories");
    assert_eq!(n, 6);
}

/// Le point d'eau créé pour l'évier et le lave-vaisselle n'est pas un second appareil ; un
/// sanitaire de plus, lui, compte.
#[test]
fn point_d_eau_compte_une_fois() {
    let mut t = T::new();
    let level = t.level.clone();
    for (kind, x) in [("sink", 2000.0), ("dishwasher", 3000.0)] {
        t.ok(
            "kitchen.appliance.place",
            json!({"level_id": level, "kind": kind, "point": [x, 400.0]}),
        );
    }
    let counts =
        |t: &mut T| ["furniture", "plumbing", "appliances"].map(|c| t.column(c, "name").len());
    assert_eq!(counts(&mut t), [0, 1, 1]);
    t.ok(
        "kitchen.services.sync",
        json!({"level_id": level, "create": true}),
    );
    let project = &t.ws.docs[&t.doc].project;
    assert_eq!(project.levels[0].objects.len(), 2, "points d'eau créés");
    assert_eq!(counts(&mut t), [0, 1, 1]);
    t.fixture("sink", [8000.0, 2000.0]);
    assert_eq!(counts(&mut t), [0, 2, 1]);
}

/// L'électroménager de la bibliothèque est de l'électroménager, même raccordé à l'eau.
#[test]
fn electromenager_de_la_bibliotheque() {
    let mut t = T::new();
    for (i, item) in ["fridge", "washing-machine", "chair", "wc"]
        .into_iter()
        .enumerate()
    {
        t.object(item, [1000.0 + 1500.0 * i as f64, 2000.0]);
    }
    assert_eq!(
        t.column("appliances", "reference"),
        ["fridge", "washing-machine"]
    );
    assert_eq!(t.column("appliances", "power"), ["", ""]);
    assert_eq!(t.column("furniture", "reference"), ["chair"]);
    assert_eq!(t.column("plumbing", "reference"), ["wc"]);
}

/// Avec la fusion, le tri par quantité suit la quantité de chaque ligne.
#[test]
fn tri_par_quantite_apres_la_fusion() {
    let mut t = T::new();
    for (row, (item, n)) in [
        ("chair", 3),
        ("sofa-3", 1),
        ("coffee-table", 2),
        ("dining-table-6", 1),
    ]
    .into_iter()
    .enumerate()
    {
        for i in 0..n {
            t.object(
                item,
                [1000.0 + 2500.0 * f64::from(i), 500.0 + 900.0 * row as f64],
            );
        }
    }
    for (descending, want) in [(false, ["1", "1", "2", "3"]), (true, ["3", "2", "1", "1"])] {
        let s = t.schedule(json!({"category": "furniture", "group": true,
            "columns": [{"prop": "quantity"}, {"prop": "name"}],
            "sort": [{"prop": "quantity", "descending": descending}, {"prop": "name"}]}));
        let tab = t.table(&s);
        let got: Vec<_> = rows(&tab).iter().map(|r| r["values"][0].clone()).collect();
        assert_eq!(got, want);
        for r in rows(&tab) {
            let n = r["object_ids"].as_array().unwrap().len();
            assert_eq!(r["values"][0], n.to_string(), "ligne et objets ensemble");
        }
    }
}

/// Une puissance décimale garde ses décimales ; au-delà du maximum, elle est refusée.
#[test]
fn puissance_decimale_et_bornee() {
    let mut t = T::new();
    t.appliance("hood", [2000.0, 1000.0], 120.5);
    assert_eq!(t.column("appliances", "power"), ["120,5"]);
    let level = t.level.clone();
    let e = t
        .run(
            "kitchen.appliance.place",
            json!({"level_id": level, "kind": "oven", "point": [3000, 1000], "power_w": 1e9}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}
