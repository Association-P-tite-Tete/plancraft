//! Tests de la story S10.1 : meubles de cuisine modulaires (tableau « Vérification »).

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
    /// en y = 0, x = 3470, y = 2500, x = 0. Le long du mur du bas, la face intérieure (à gauche
    /// du tracé) va de 100 à 3570.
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
    fn place(&mut self, kind: &str, width: f64, extra: Value) -> Value {
        let mut input = json!({"level_id": self.l0, "kind": kind, "width_mm": width});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("kitchen.cabinet.place", input)
    }
    /// Meuble posé sur la face intérieure du mur du bas, bord à `offset` le long du tracé.
    fn on_bottom(&mut self, kind: &str, width: f64, offset: f64) -> Value {
        let w = self.walls[0].clone();
        self.place(
            kind,
            width,
            json!({"wall_id": w, "side": "left", "offset": offset}),
        )
    }
    fn run_on_bottom(&mut self, kind: &str, from: f64, to: f64) -> Result<Value, CommandError> {
        let w = self.walls[0].clone();
        self.exec(
            "kitchen.run.create",
            json!({"wall_id": w, "side": "left", "from": from, "to": to, "kind": kind}),
        )
    }
    fn list(&mut self) -> Vec<Value> {
        self.run("kitchen.list", json!({}))["cabinets"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn get(&mut self, id: &Value) -> Value {
        self.list()
            .into_iter()
            .find(|c| c["cabinet_id"] == *id)
            .unwrap()
    }
}

fn close(a: &Value, b: f64) -> bool {
    (a.as_f64().unwrap() - b).abs() < 0.01
}

/// REQ-01, REQ-08 : meuble bas de 60 posé près du mur : créé, adossé, devant vers la pièce.
#[test]
fn req01_req08_meuble_bas() {
    let mut t = T::new();
    let out = t.place("base", 600.0, json!({"point": [500, 350]}));
    assert_eq!(out["wall_id"], json!(t.walls[0]));
    assert!(close(&out["point"][1], 300.0), "{out}");
    assert!(close(&out["point"][0], 500.0), "{out}");
    assert_eq!(out["rotation_deg"], 0.0);
    assert_eq!(out["warnings"], json!([]));
    let c = t.get(&out["cabinet_id"]);
    assert_eq!(c["kind"], "base");
    assert_eq!(c["width"], 600.0);
    assert_eq!(c["name"], "Meuble bas");
    t.run("history.undo", json!({}));
    assert!(t.list().is_empty());
}

/// REQ-02 : chaque type est accepté.
#[test]
fn req02_types() {
    let mut t = T::new();
    let kinds = [
        "base", "wall", "tall", "corner", "sink", "drawers", "filler",
    ];
    for (i, k) in kinds.iter().enumerate() {
        t.on_bottom(k, 400.0, 100.0 + 450.0 * i as f64);
    }
    let listed: Vec<String> = t
        .list()
        .iter()
        .map(|c| c["kind"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(listed, kinds);
    let e = t
        .exec(
            "kitchen.cabinet.place",
            json!({"level_id": t.l0, "kind": "island", "width_mm": 600, "point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-03 : largeur standard 45 et largeur libre 37 ; liste des largeurs standard.
#[test]
fn req03_largeurs() {
    let mut t = T::new();
    let a = t.on_bottom("base", 450.0, 100.0)["cabinet_id"].clone();
    let b = t.on_bottom("base", 370.0, 550.0)["cabinet_id"].clone();
    assert_eq!(t.get(&a)["width"], 450.0);
    assert_eq!(t.get(&b)["width"], 370.0);
    let widths = t.run("kitchen.list", json!({}))["standard_widths"].clone();
    assert_eq!(
        widths,
        json!([150.0, 200.0, 300.0, 400.0, 450.0, 500.0, 600.0, 800.0, 900.0, 1200.0])
    );
    let e = t
        .exec(
            "kitchen.cabinet.place",
            json!({"level_id": t.l0, "kind": "base", "width_mm": 0, "point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.path, "/width_mm");
}

/// REQ-04 : hauteurs et profondeurs du style ; un meuble haut sans hauteur prend la hauteur de
/// pose du style.
#[test]
fn req04_hauteurs() {
    let mut t = T::new();
    let styles = t.run("kitchen.list", json!({}))["styles"][0].clone();
    assert_eq!(styles["id"], "standard");
    let wall = t.on_bottom("wall", 600.0, 100.0)["cabinet_id"].clone();
    let base = t.on_bottom("base", 600.0, 700.0)["cabinet_id"].clone();
    let tall = t.on_bottom("tall", 600.0, 1300.0)["cabinet_id"].clone();
    let w = t.get(&wall);
    assert_eq!(w["elevation"], styles["wall"]["elevation"]);
    assert_eq!(w["height"], styles["wall"]["height"]);
    assert_eq!(w["depth"], styles["wall"]["depth"]);
    assert!(close(&w["point"][1], 175.0), "adossé : {}", w["point"]);
    let b = t.get(&base);
    assert_eq!(b["elevation"], 0.0);
    assert_eq!(b["height"], styles["base"]["height"]);
    let c = t.get(&tall);
    assert_eq!(c["height"], styles["tall"]["height"]);
    // Le haut d'une colonne s'aligne sur le haut des meubles hauts.
    assert_eq!(
        c["height"].as_f64().unwrap(),
        w["elevation"].as_f64().unwrap() + w["height"].as_f64().unwrap()
    );
    // Autre style.
    let haute = t.place(
        "wall",
        600.0,
        json!({"wall_id": t.walls[0], "side": "left", "offset": 1900, "style": "haute"}),
    )["cabinet_id"]
        .clone();
    assert_eq!(t.get(&haute)["elevation"], 1500.0);
}

/// REQ-05 : mur de 3000 : modules standard posés, sans fileur.
#[test]
fn req05_lineaire() {
    let mut t = T::new();
    let out = t.run_on_bottom("base", 100.0, 3100.0).unwrap();
    let widths: Vec<f64> = out["widths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert_eq!(widths.iter().sum::<f64>(), 3000.0);
    assert!(widths.len() <= 4, "peu de modules larges : {widths:?}");
    assert_eq!(out["fillers"], json!([]));
    assert_eq!(out["warnings"], json!([]));
    // Modules bord à bord depuis la borne de départ.
    let mut at = 100.0;
    for (id, w) in out["cabinet_ids"].as_array().unwrap().iter().zip(&widths) {
        let c = t.get(id);
        assert!(close(&c["offset"], at), "{} {at}", c["offset"]);
        assert_eq!(c["run_id"], out["run_id"]);
        at += w;
    }
    // Annuler retire tout le linéaire.
    t.run("history.undo", json!({}));
    assert!(t.list().is_empty());
}

/// REQ-06 : mur de 2470 : modules et fileur totalisent 2470.
#[test]
fn req06_fileur() {
    let mut t = T::new();
    let out = t.run_on_bottom("base", 100.0, 2570.0).unwrap();
    let sum: f64 = out["widths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .sum();
    let fillers = out["fillers"].as_array().unwrap();
    assert_eq!(fillers.len(), 1);
    let f = fillers[0]["width"].as_f64().unwrap();
    assert!((30.0..=100.0).contains(&f), "{f}");
    assert!((sum + f - 2470.0).abs() < 0.01);
    let filler = t.get(&fillers[0]["cabinet_id"]);
    assert_eq!(filler["kind"], "filler");
    assert_eq!(filler["fronts"], json!([]));
    // Meubles hauts sur la même face : fileur à la hauteur des meubles hauts.
    let out = t.run_on_bottom("wall", 100.0, 2570.0).unwrap();
    let filler = t.get(&out["fillers"][0]["cabinet_id"]);
    assert_eq!(filler["elevation"], 1450.0);
    assert_eq!(out["warnings"], json!([]));
}

/// REQ-07 : reste de 20 (fileur minimal 30) : un module voisin plus étroit, fileur d'au moins
/// 30 ; un linéaire trop court est refusé.
#[test]
fn req07_fileur_minimal() {
    let mut t = T::new();
    let w = t.walls[0].clone();
    let out = t.run(
        "kitchen.run.create",
        json!({"wall_id": w, "side": "left", "from": 100, "to": 2520, "kind": "base", "preferred_widths": [900, 600, 500]}),
    );
    let widths: Vec<f64> = out["widths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let f = out["fillers"][0]["width"].as_f64().unwrap();
    assert!((30.0..=100.0).contains(&f), "{widths:?} {f}");
    assert!((widths.iter().sum::<f64>() + f - 2420.0).abs() < 0.01);
    // 900 + 900 + 600 laisserait 20, et aucune combinaison des largeurs préférées ne tombe
    // juste : le module voisin du fileur prend une largeur standard inférieure (45 cm).
    assert_eq!(widths, vec![900.0, 500.0, 500.0, 450.0]);
    let e = t.run_on_bottom("base", 100.0, 220.0).unwrap_err();
    assert_eq!(e.code, "run_too_short");
    let e = t.run_on_bottom("base", 3000.0, 2000.0).unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-08 : un meuble posé à 50 mm d'un autre se colle à lui.
#[test]
fn req08_accole() {
    let mut t = T::new();
    t.on_bottom("base", 600.0, 100.0);
    // Bord gauche voulu à 750 le long du tracé (x = 650), soit 50 mm de jeu.
    let b = t.place("base", 600.0, json!({"point": [950, 300]}))["cabinet_id"].clone();
    let c = t.get(&b);
    assert!(close(&c["offset"], 700.0), "{}", c["offset"]);
    assert!(c.get("conflicts").is_none(), "{c}");
    // Un meuble haut au-dessus ne se colle pas à un meuble bas.
    let h = t.place("wall", 600.0, json!({"point": [1050, 175]}))["cabinet_id"].clone();
    assert!(close(&t.get(&h)["offset"], 850.0));
}

/// REQ-09 : meuble devant une porte, meubles qui se chevauchent, meuble dans un mur : posés et
/// signalés.
#[test]
fn req09_conflits() {
    let mut t = T::new();
    let w = t.walls[0].clone();
    let door = t.run(
        "door.place",
        json!({"wall_id": w, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
    )["opening_id"]
        .clone();
    let out = t.on_bottom("base", 600.0, 1200.0);
    assert_eq!(out["warnings"][0]["code"], "cabinet_conflict");
    assert_eq!(out["warnings"][0]["kind"], "opening");
    if !door.is_null() {
        assert_eq!(out["warnings"][0]["object_id"], door);
    }
    assert_eq!(t.list().len(), 1, "posé quand même");
    // Meuble haut au-dessus de la porte (pose à 1450, porte de 2040) : conflit aussi.
    let out = t.on_bottom("wall", 600.0, 1200.0);
    assert_eq!(out["warnings"][0]["kind"], "opening");
    // Chevauchement de deux meubles bas.
    let out = t.on_bottom("base", 600.0, 2400.0);
    assert_eq!(out["warnings"], json!([]));
    let out = t.on_bottom("base", 600.0, 2800.0);
    let kinds: Vec<&str> = out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"cabinet"), "{kinds:?}");
    // Meuble haut qui entre dans le mur de droite (face intérieure à 3570 le long du tracé).
    let out = t.on_bottom("wall", 600.0, 3050.0);
    assert_eq!(out["warnings"][0]["kind"], "wall");
    assert_eq!(out["warnings"][0]["object_id"], json!(t.walls[1]));
    // Le conflit reste visible dans la liste.
    assert!(t.list().iter().any(|c| c.get("conflicts").is_some()));
}

/// REQ-10 : façades par défaut et données ; sens d'ouverture contrôlé.
#[test]
fn req10_facades() {
    let mut t = T::new();
    let d = t.on_bottom("drawers", 600.0, 100.0)["cabinet_id"].clone();
    let fronts = t.get(&d)["fronts"].clone();
    assert_eq!(fronts.as_array().unwrap().len(), 3);
    assert!(fronts
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["kind"] == "drawer" && f["opening"] == "pull"));
    let two = t.on_bottom("base", 800.0, 700.0)["cabinet_id"].clone();
    assert_eq!(
        t.get(&two)["fronts"],
        json!([{"kind": "door", "opening": "left"}, {"kind": "door", "opening": "right"}])
    );
    let w = t.walls[0].clone();
    let up = t.place(
        "wall",
        600.0,
        json!({"wall_id": w, "side": "left", "offset": 1500, "fronts": [{"kind": "door", "opening": "up"}]}),
    )["cabinet_id"]
        .clone();
    assert_eq!(t.get(&up)["fronts"][0]["opening"], "up");
    let e = t
        .exec(
            "kitchen.cabinet.place",
            json!({"level_id": t.l0, "kind": "base", "width_mm": 600, "point": [2000, 300], "fronts": [{"kind": "door", "opening": "pull"}]}),
        )
        .unwrap_err();
    assert_eq!(e.path, "/fronts/0/opening");
    // Changement de type : façades du nouveau type.
    t.run(
        "kitchen.cabinet.update",
        json!({"cabinet_id": two, "kind": "drawers"}),
    );
    assert_eq!(t.get(&two)["fronts"].as_array().unwrap().len(), 3);
}

/// REQ-11 : la liste donne type, largeur, hauteur, profondeur et façades.
#[test]
fn req11_liste() {
    let mut t = T::new();
    let id = t.on_bottom("sink", 800.0, 100.0)["cabinet_id"].clone();
    let c = t.get(&id);
    for k in [
        "cabinet_id",
        "level_id",
        "kind",
        "name",
        "width",
        "height",
        "depth",
        "elevation",
        "point",
        "rotation_deg",
        "wall_id",
        "side",
        "offset",
        "fronts",
    ] {
        assert!(c.get(k).is_some(), "{k} : {c}");
    }
    assert_eq!(c["name"], "Meuble sous évier");
    // Modifier puis supprimer, avec annulation.
    t.run(
        "kitchen.cabinet.update",
        json!({"cabinet_id": id, "width_mm": 900}),
    );
    assert_eq!(t.get(&id)["width"], 900.0);
    t.run("kitchen.cabinet.delete", json!({"cabinet_id": id}));
    assert!(t.list().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.get(&id)["width"], 900.0);
    let e = t
        .exec(
            "kitchen.cabinet.delete",
            json!({"cabinet_id": "01900000-0000-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "cabinet_not_found");
}

/// REQ-08 : un meuble adossé suit son mur quand le mur bouge.
#[test]
fn suit_le_mur() {
    let mut t = T::new();
    let id = t.on_bottom("base", 600.0, 100.0)["cabinet_id"].clone();
    let w = t.walls[0].clone();
    t.run("wall.update", json!({"wall_id": w, "thickness": 300}));
    let c = t.get(&id);
    assert!(close(&c["point"][1], 350.0), "{}", c["point"]);
}
