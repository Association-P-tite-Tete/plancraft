//! Tests de la story S10.3 : électroménager et contrôles d'ergonomie (tableau « Vérification »).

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
    /// Murs (bas, droite, haut, gauche) de la pièce intérieure 3470 × 2500 : faces intérieures
    /// en y = 0, x = 3470, y = 2500, x = 0. Le long du mur du bas, la face intérieure va de
    /// x = 0 (offset 100) à x = 3470 ; le long du mur de gauche, tracé de haut en bas depuis
    /// y = 2600.
    walls: Vec<String>,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Cuisine"}), &mut ws)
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
            l0: l0.clone(),
            walls: Vec::new(),
        };
        let out = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [3570, -100], [3570, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
        );
        t.walls = out["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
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
    /// Meuble posé sur la face intérieure du mur `wall`, bord à `offset` le long du tracé.
    fn on_wall(&mut self, wall: usize, kind: &str, width: f64, offset: f64) -> Value {
        let w = self.walls[wall].clone();
        let l0 = self.l0.clone();
        self.run(
            "kitchen.cabinet.place",
            json!({"level_id": l0, "kind": kind, "width_mm": width, "wall_id": w, "side": "left", "offset": offset}),
        )["cabinet_id"]
            .clone()
    }
    /// Quatre meubles bas de 60 sur le mur du bas, de x = 0 à x = 2400.
    fn four(&mut self) -> Vec<Value> {
        (0..4)
            .map(|i| self.on_wall(0, "base", 600.0, 100.0 + 600.0 * i as f64))
            .collect()
    }
}

impl T {
    fn place(&mut self, input: Value) -> Result<Value, CommandError> {
        self.exec("kitchen.appliance.place", input)
    }
    fn free(&mut self, kind: &str, point: [f64; 2], rotation: f64) -> Value {
        let l0 = self.l0.clone();
        self.place(json!({"kind": kind, "level_id": l0, "point": point, "rotation_deg": rotation}))
            .unwrap()["appliance_id"]
            .clone()
    }
    fn cabinet_at(&mut self, point: [f64; 2], rotation: f64) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "kitchen.cabinet.place",
            json!({"level_id": l0, "kind": "base", "width_mm": 600, "point": point, "rotation_deg": rotation}),
        )["cabinet_id"]
            .clone()
    }
    fn appliances(&mut self) -> Vec<Value> {
        self.run("kitchen.list", json!({}))["appliances"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn check(&mut self, extra: Value) -> Value {
        self.run("kitchen.check", extra)
    }
}

fn of_kind<'a>(issues: &'a Value, kind: &str) -> Vec<&'a Value> {
    issues["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == kind)
        .collect()
}

/// REQ-01 : four dans une colonne : appareil hébergé, à la hauteur de pose d'une colonne ; il
/// suit son meuble et redevient libre si le meuble disparaît.
#[test]
fn req01_four_dans_colonne() {
    let mut t = T::new();
    let col = t.on_wall(0, "tall", 600.0, 100.0);
    let out = t
        .place(json!({"kind": "oven", "host_cabinet_id": col}))
        .unwrap();
    assert_eq!(out["elevation"], 900.0, "{out}");
    let a = &t.appliances()[0];
    assert_eq!(a["host_cabinet_id"], col);
    assert_eq!(a["name"], "Four");
    t.run(
        "kitchen.cabinet.update",
        json!({"cabinet_id": col, "wall_id": t.walls[0].clone(), "side": "left", "offset": 1100}),
    );
    let a = &t.appliances()[0];
    assert!(
        (a["point"][0].as_f64().unwrap() - 1300.0).abs() < 0.1,
        "{a}"
    );
    t.run("kitchen.cabinet.delete", json!({"cabinet_id": col}));
    assert!(t.appliances()[0].get("host_cabinet_id").is_none());
    t.run("history.undo", json!({}));
    assert_eq!(t.appliances()[0]["host_cabinet_id"], col);
}

/// REQ-02 : chaque type est accepté.
#[test]
fn req02_types() {
    let mut t = T::new();
    let kinds = [
        "hob",
        "oven",
        "microwave",
        "hood",
        "fridge",
        "freezer",
        "dishwasher",
        "sink",
    ];
    for (i, k) in kinds.iter().enumerate() {
        t.free(k, [800.0 * i as f64, 6000.0], 0.0);
    }
    let list = t.appliances();
    assert_eq!(list.len(), kinds.len());
    let hood = list.iter().find(|a| a["kind"] == "hood").unwrap();
    assert_eq!(hood["elevation"], 1650.0);
}

/// REQ-03 : lave-vaisselle de 60 dans un meuble de 45 : `host_too_small`.
#[test]
fn req03_encastrement() {
    let mut t = T::new();
    let narrow = t.on_wall(0, "base", 450.0, 100.0);
    let e = t
        .place(json!({"kind": "dishwasher", "host_cabinet_id": narrow}))
        .unwrap_err();
    assert_eq!(e.code, "host_too_small");
    let wide = t.on_wall(0, "base", 600.0, 600.0);
    let out = t
        .place(json!({"kind": "dishwasher", "host_cabinet_id": wide}))
        .unwrap();
    assert_eq!(out["elevation"], 0.0, "au sol : {out}");
}

/// REQ-04 : plaque sur le plan de travail : découpe créée, retirée avec l'appareil.
#[test]
fn req04_decoupe_liee() {
    let mut t = T::new();
    let ids = t.four();
    let wt = t.run("kitchen.worktop.create", json!({"cabinet_ids": ids}))["worktop_id"].clone();
    let out = t
        .place(json!({"kind": "hob", "worktop_id": wt, "point": [600, 310]}))
        .unwrap();
    let cut = out["cutout_id"].clone();
    assert!(cut.is_string(), "{out}");
    assert_eq!(out["elevation"], 908.0, "dessus du plan : {out}");
    let w = &t.run("kitchen.list", json!({}))["worktops"][0];
    assert_eq!(w["cutouts"][0]["cutout_id"], cut);
    assert_eq!(w["cutouts"][0]["kind"], "hob");
    assert_eq!(w["cutouts"][0]["width"], 560.0);
    // Évier sans position : au-dessus d'un meuble libre.
    let sink = t.place(json!({"kind": "sink", "worktop_id": wt})).unwrap();
    assert!(sink["cutout_id"].is_string(), "{sink}");
    let id = out["appliance_id"].clone();
    t.run("kitchen.appliance.delete", json!({"appliance_id": id}));
    let w = &t.run("kitchen.list", json!({}))["worktops"][0];
    assert_eq!(w["cutouts"].as_array().unwrap().len(), 1);
    t.run("history.undo", json!({}));
    let w = &t.run("kitchen.list", json!({}))["worktops"][0];
    assert_eq!(w["cutouts"].as_array().unwrap().len(), 2);
    assert_eq!(t.appliances().len(), 2);
    // Découpe hors du plan refusée.
    let e = t
        .place(json!({"kind": "hob", "worktop_id": wt, "point": [2300, 310]}))
        .unwrap_err();
    assert_eq!(e.code, "cutout_outside_worktop");
}

/// REQ-05 : besoins électriques et en eau.
#[test]
fn req05_besoins() {
    let mut t = T::new();
    t.free("hob", [0.0, 6000.0], 0.0);
    t.free("sink", [1000.0, 6000.0], 0.0);
    t.free("dishwasher", [2000.0, 6000.0], 0.0);
    let list = t.appliances();
    assert_eq!(list[0]["needs"]["electrical"]["device"], "hob");
    assert_eq!(list[0]["needs"]["electrical"]["circuit"], "cooking");
    assert!(list[0]["needs"].get("water").is_none());
    assert_eq!(list[1]["needs"]["water"]["fixture"], "sink");
    assert_eq!(list[2]["needs"]["electrical"]["device"], "dishwasher");
    assert_eq!(list[2]["needs"]["water"]["fixture"], "dishwasher");
}

/// REQ-06, REQ-09 : îlot à 800 du linéaire, passage réglé à 900 : alerte `clearance`.
#[test]
fn req06_req09_degagement() {
    let mut t = T::new();
    t.four();
    for x in [600.0, 1200.0, 1800.0] {
        t.cabinet_at([x, 1700.0], 180.0);
    }
    let out = t.check(json!({"clearance_mm": 900}));
    assert_eq!(out["category"], "ergonomics");
    let c = of_kind(&out, "clearance");
    assert!(!c.is_empty(), "{out}");
    assert!(
        c.iter()
            .all(|i| i["value"] == 800.0 && i["expected"] == 900.0),
        "{out}"
    );
    assert!(c.iter().all(|i| i["severity"] == "recommendation"));
    let out = t.check(json!({"clearance_mm": 700}));
    assert!(of_kind(&out, "clearance").is_empty(), "{out}");
}

/// REQ-07 : triangle de 7500 pour une plage 3600–6600 : alerte `triangle`.
#[test]
fn req07_triangle() {
    let mut t = T::new();
    let s = t.free("sink", [0.0, 5000.0], 0.0);
    t.free("hob", [2500.0, 5000.0], 0.0);
    let f = t.free("fridge", [1250.0, 5000.0 + 2_165.063_509_461_097], 0.0);
    let out = t.check(json!({"triangle_range_mm": [3600, 6600]}));
    let tr = of_kind(&out, "triangle");
    assert_eq!(tr.len(), 1, "{out}");
    assert_eq!(tr[0]["value"], 7500.0);
    assert_eq!(tr[0]["expected"], json!([3600.0, 6600.0]));
    assert_eq!(tr[0]["objects"].as_array().unwrap().len(), 3);
    assert!(tr[0]["objects"].as_array().unwrap().contains(&s));
    assert!(tr[0]["objects"].as_array().unwrap().contains(&f));
    let out = t.check(json!({"triangle_range_mm": [3600, 8000]}));
    assert!(of_kind(&out, "triangle").is_empty());
}

/// REQ-08 : lave-vaisselle face à une porte de meuble à 500 : alerte `door_clash`.
#[test]
fn req08_portes() {
    let mut t = T::new();
    let host = t.on_wall(0, "base", 600.0, 1300.0);
    let dw = t
        .place(json!({"kind": "dishwasher", "host_cabinet_id": host}))
        .unwrap()["appliance_id"]
        .clone();
    let island = t.cabinet_at([1500.0, 1400.0], 180.0);
    let out = t.check(json!({}));
    let clash = of_kind(&out, "door_clash");
    assert_eq!(clash.len(), 1, "{out}");
    let objs = clash[0]["objects"].as_array().unwrap();
    assert!(objs.contains(&dw) && objs.contains(&island), "{out}");
    // Le meuble hôte ne compte pas : seule la porte de l'appareil s'ouvre.
    assert!(!objs.contains(&host));
    // Meuble reculé contre le mur du haut : plus de heurt.
    t.run(
        "kitchen.cabinet.update",
        json!({"cabinet_id": island, "point": [1500, 2200]}),
    );
    assert!(of_kind(&t.check(json!({})), "door_clash").is_empty());
}

/// Contrôles d'entrée : un seul hôte, meuble inconnu, appareil inconnu.
#[test]
fn controles() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let e = t.place(json!({"kind": "fridge"})).unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .place(json!({"kind": "fridge", "level_id": l0}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input", "point manquant");
    let e = t
        .place(json!({"kind": "oven", "host_cabinet_id": "0196a8f2-0000-7000-8000-00000000ffff"}))
        .unwrap_err();
    assert_eq!(e.code, "cabinet_not_found");
    let e = t
        .exec(
            "kitchen.appliance.delete",
            json!({"appliance_id": "0196a8f2-0000-7000-8000-00000000ffff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "appliance_not_found");
}

/// #610 : `attach` place l'appareil visé d'un clic. Une plaque perce le plan au milieu du meuble,
/// un évier prend la largeur disponible, un four entre dans le meuble bas, un réfrigérateur
/// s'adosse au mur ; rejoué, l'historique rend le même projet.
#[test]
fn t610_appareils_a_leur_place() {
    let mut t = T::new();
    let base = t.on_wall(0, "base", 600.0, 100.0);
    t.on_wall(0, "wall", 600.0, 100.0);
    let l0 = t.l0.clone();
    let at = |kind: &str, point: [f64; 2]| json!({"kind": kind, "level_id": l0, "point": point, "attach": true});
    let e = t.place(at("hob", [300.0, 300.0])).unwrap_err();
    assert_eq!(e.code, "worktop_required");
    let top = t.run("kitchen.worktop.create", json!({"cabinet_ids": [base]}))["worktop_id"].clone();

    // Un seul meuble de 60 : l'évier de 80 se réduit, à 5 cm des bords.
    let out = t.place(at("sink", [250.0, 200.0])).unwrap();
    assert_eq!(out["point"][0], 300.0, "centré sur le meuble : {out}");
    let w = &out["warnings"][0];
    assert_eq!(
        (&w["code"], &w["width"], &w["usual_width"]),
        (&json!("cutout_reduced"), &json!(500.0), &json!(780.0)),
        "{out}"
    );
    let text =
        plancraft_commands::i18n::translate("fr", "warning-cutout-reduced", w.as_object().unwrap());
    assert!(
        text.ends_with("500 × 480 mm au lieu de 780 × 480 mm."),
        "{text}"
    );
    let cut = t.ws.docs[&t.doc].project.levels[0].worktops[0].cutouts[0].clone();
    assert!((cut.width - 500.0).abs() < 1e-6, "{}", cut.width);
    t.run("history.undo", json!({}));
    assert!(t.appliances().is_empty());

    t.place(at("hob", [250.0, 200.0])).unwrap();
    t.place(at("oven", [250.0, 200.0])).unwrap();
    t.place(at("fridge", [1500.0, 500.0])).unwrap();
    let all = t.appliances();
    assert_eq!(all[0]["worktop_id"], top);
    assert!(all[0]["cutout_id"].is_string(), "{all:?}");
    assert_eq!(
        all[1]["host_cabinet_id"], base,
        "meuble bas, pas le meuble haut"
    );
    assert_eq!(all[2]["point"], json!([1500.0, 325.0]), "dos au mur");
    let before = serde_json::to_value(&t.ws.docs[&t.doc].project).unwrap();
    for _ in 0..3 {
        t.run("history.undo", json!({}));
    }
    for _ in 0..3 {
        t.run("history.redo", json!({}));
    }
    let after = serde_json::to_value(&t.ws.docs[&t.doc].project).unwrap();
    assert_eq!(before, after);
}

/// #610 : découpe sans mesures, réduite au plan ; une mesure donnée est gardée, et une découpe qui
/// ne tient pas est refusée sans identifiant dans le message.
#[test]
fn t610_decoupe_a_la_largeur_disponible() {
    let mut t = T::new();
    let base = t.on_wall(0, "base", 600.0, 100.0);
    let top = t.run("kitchen.worktop.create", json!({"cabinet_ids": [base]}))["worktop_id"].clone();
    let add = |extra: Value| {
        let mut v = json!({"worktop_id": top, "kind": "sink", "center": [300.0, 310.0]});
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        v
    };
    let out = t.run("kitchen.cutout.add", add(json!({})));
    assert_eq!(
        (&out["width"], &out["depth"]),
        (&json!(500.0), &json!(480.0)),
        "{out}"
    );
    assert_eq!(out["warnings"][0]["code"], "cutout_reduced");
    t.run("history.undo", json!({}));
    let out = t.run("kitchen.cutout.add", add(json!({"width": 300.0})));
    assert_eq!(out["width"], 300.0);
    assert_eq!(out["warnings"], json!([]), "largeur demandée : {out}");
    t.run("history.undo", json!({}));
    let e = t
        .exec("kitchen.cutout.add", add(json!({"width": 800.0})))
        .unwrap_err();
    assert_eq!(e.code, "cutout_outside_worktop");
    let text = plancraft_commands::i18n::translate("fr", &e.message_key, &e.params);
    assert_eq!(text, "La découpe sort du plan de travail.");
    assert!(t
        .exec("kitchen.cutout.add", add(json!({"center": [595.0, 310.0]})))
        .is_err());
}

/// #610 : aux tailles par défaut, l'évier et la plaque de deux meubles voisins ne se touchent pas ;
/// deux découpes au même endroit sont refusées, l'historique d'un ancien projet les garde.
#[test]
fn t610_decoupes_separees() {
    let mut t = T::new();
    let cabs: Vec<Value> = (0..3)
        .map(|i| t.on_wall(0, "base", 600.0, 100.0 + 600.0 * i as f64))
        .collect();
    let top = t.run("kitchen.worktop.create", json!({"cabinet_ids": cabs}))["worktop_id"].clone();
    let l0 = t.l0.clone();
    let at = |kind: &str, x: f64| json!({"kind": kind, "level_id": l0, "point": [x, 300.0], "attach": true});
    t.place(at("sink", 900.0)).unwrap();
    t.place(at("hob", 1500.0)).unwrap();
    let cuts = t.ws.docs[&t.doc].project.levels[0].worktops[0]
        .cutouts
        .clone();
    let ends = |i: usize| {
        let c = &cuts[i];
        [
            c.center[0] - c.width / 2.0,
            c.center[0] + c.width / 2.0,
            c.width,
        ]
    };
    let (sink, hob) = (ends(0), ends(1));
    assert!(sink[1] + 20.0 <= hob[0] + 1.0, "{sink:?} {hob:?}");
    assert!((sink[2] - 580.0).abs() < 1e-6, "{sink:?}");
    assert!((hob[2] - 500.0).abs() < 1e-6, "{hob:?}");

    // Même clic, ou découpe demandée à cheval : refus, rien ne change.
    for x in [900.0, 1500.0] {
        let e = t.place(at("hob", x)).unwrap_err();
        assert_eq!(e.code, "cutout_overlap", "{x}");
    }
    let across = json!({"worktop_id": top, "kind": "other", "center": [1200.0, 300.0], "width": 200.0, "depth": 200.0});
    let e = t.exec("kitchen.cutout.add", across.clone()).unwrap_err();
    assert_eq!(e.code, "cutout_overlap");
    assert_eq!(t.appliances().len(), 2);

    // Place libre à gauche : la plaque suivante y tient.
    t.place(at("hob", 300.0)).unwrap();
}

/// #610 : un clic ne met pas un appareil dans un meuble qui n'est pas fait pour lui, ni deux
/// fours dans le même meuble ; une colonne en empile de différents.
#[test]
fn t610_meuble_qui_convient() {
    let mut t = T::new();
    let base = t.on_wall(0, "base", 600.0, 100.0);
    t.on_wall(0, "wall", 600.0, 800.0);
    let tall = t.on_wall(0, "tall", 600.0, 1500.0);
    let l0 = t.l0.clone();
    let at = |kind: &str, x: f64| json!({"kind": kind, "level_id": l0, "point": [x, 200.0], "attach": true});
    t.place(at("oven", 300.0)).unwrap();
    for (kind, x, code) in [
        ("oven", 300.0, "host_occupied"),
        ("dishwasher", 300.0, "host_occupied"),
        ("fridge", 300.0, "host_unsuitable"),
        ("oven", 1000.0, "host_unsuitable"),
        ("dishwasher", 1700.0, "host_unsuitable"),
    ] {
        let e = t.place(at(kind, x)).unwrap_err();
        assert_eq!(e.code, code, "{kind} en {x}");
    }
    t.place(at("oven", 1700.0)).unwrap();
    t.place(at("microwave", 1700.0)).unwrap();
    assert_eq!(
        t.place(at("oven", 1700.0)).unwrap_err().code,
        "host_occupied"
    );
    // Sous un meuble haut, le réfrigérateur passe, dos au mur.
    t.place(at("fridge", 1100.0)).unwrap();
    let hosts: Vec<Value> = t
        .appliances()
        .iter()
        .map(|a| a["host_cabinet_id"].clone())
        .collect();
    assert_eq!(hosts[..3], [base, tall.clone(), tall]);
    assert!(hosts[3].is_null());
}
