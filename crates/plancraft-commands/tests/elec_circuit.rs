//! Tests de la story S08.3 : circuits et tableau électrique (tableau « Vérification »).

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
}

impl T {
    /// Pièce de 6000 × 1200 (murs de 200).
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
        let mut t = Self { reg, ws, doc, l0 };
        let l0 = t.l0.clone();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [6100, -100], [6100, 1300], [-100, 1300]], "closed": true, "thickness": 200}),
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
    fn place(&mut self, kind: &str, point: [f64; 2]) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "elec.place",
            json!({"level_id": l0, "kind": kind, "point": point}),
        )["device_id"]
            .clone()
    }
    fn panel(&mut self) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "elec.panel.create",
            json!({"level_id": l0, "point": [5800, 600], "rows": 3, "gtl": true}),
        )["panel_id"]
            .clone()
    }
    fn circuit(&mut self, panel: &Value, extra: Value) -> Value {
        let mut input = json!({"panel_id": panel});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("elec.circuit.create", input)
    }
    fn sockets(&mut self, n: usize) -> Vec<Value> {
        (0..n)
            .map(|i| self.place("socket", [300.0 + 500.0 * i as f64, 0.0]))
            .collect()
    }
    fn circuits(&mut self) -> Value {
        self.run("elec.circuit.list", json!({}))
    }
}

/// REQ-01 : tableau de 3 rangées en gaine technique.
#[test]
fn req01_tableau() {
    let mut t = T::new();
    let id = t.panel();
    let panels = t.run("elec.panel.list", json!({}))["panels"].clone();
    assert_eq!(panels[0]["id"], id);
    assert_eq!(panels[0]["rows"], 3);
    assert_eq!(panels[0]["gtl"], true);
    assert_eq!(panels[0]["level_id"], json!(t.l0));
    assert_eq!(panels[0]["name"], "Tableau 1");
    t.run("history.undo", json!({}));
    assert_eq!(t.run("elec.panel.list", json!({}))["panels"], json!([]));
    let e = t
        .exec(
            "elec.panel.create",
            json!({"level_id": "01900000-0000-7000-8000-0000000000ff", "point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let l0 = t.l0.clone();
    let e = t
        .exec(
            "elec.panel.create",
            json!({"level_id": l0, "point": [0, 0], "rows": 0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-02 : circuit de prises numéroté ; numéros jamais redonnés après une suppression.
#[test]
fn req02_circuit() {
    let mut t = T::new();
    let panel = t.panel();
    let c1 = t.circuit(&panel, json!({"usage": "sockets"}));
    assert_eq!(c1["number"], 1);
    assert_eq!(c1["section_mm2"], 2.5);
    assert_eq!(c1["breaker_a"], 20.0);
    let c2 = t.circuit(&panel, json!({"usage": "lighting"}));
    assert_eq!(c2["number"], 2);
    t.run(
        "elec.circuit.delete",
        json!({"circuit_id": c1["circuit_id"]}),
    );
    let c3 = t.circuit(&panel, json!({"usage": "sockets", "label": "Chambres"}));
    assert_eq!(c3["number"], 3, "numéro stable");
    let e = t
        .exec(
            "elec.circuit.create",
            json!({"panel_id": "01900000-0000-7000-8000-0000000000ff", "usage": "sockets"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "panel_not_found");
    t.run(
        "elec.circuit.update",
        json!({"circuit_id": c2["circuit_id"], "breaker_a": 10}),
    );
    let listed = t.circuits()["circuits"].clone();
    assert_eq!(listed[0]["breaker_a"], 10.0);
    assert_eq!(listed[1]["label"], "Chambres");
}

/// REQ-03, REQ-04 : 6 prises affectées ; une prise réaffectée quitte le premier circuit.
#[test]
fn req03_req04_affectation() {
    let mut t = T::new();
    let panel = t.panel();
    let c1 = t.circuit(&panel, json!({"usage": "sockets"}))["circuit_id"].clone();
    let c2 = t.circuit(&panel, json!({"usage": "sockets"}))["circuit_id"].clone();
    let s = t.sockets(6);
    let out = t.run(
        "elec.circuit.assign",
        json!({"circuit_id": c1, "device_ids": s}),
    );
    assert_eq!(out["assigned"].as_array().unwrap().len(), 6);
    assert_eq!(out["moved_from"], json!([]));
    let listed = t.circuits()["circuits"].clone();
    assert_eq!(listed[0]["devices"].as_array().unwrap().len(), 6);
    assert_eq!(listed[0]["points"], 6);
    let out = t.run(
        "elec.circuit.assign",
        json!({"circuit_id": c2, "device_ids": [s[0]]}),
    );
    assert_eq!(
        out["moved_from"],
        json!([{"device_id": s[0], "circuit_id": c1}])
    );
    let listed = t.circuits()["circuits"].clone();
    assert_eq!(listed[0]["points"], 5);
    assert_eq!(listed[1]["devices"], json!([s[0]]));
    // L'appareil donne son circuit dans `elec.list`.
    let devices = t.run("elec.list", json!({}))["devices"].clone();
    let d0 = devices
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["device_id"] == s[0])
        .unwrap()
        .clone();
    assert_eq!(d0["circuit_id"], c2);
    // Annuler remet la prise sur le premier circuit.
    t.run("history.undo", json!({}));
    assert_eq!(t.circuits()["circuits"][0]["points"], 6);
    let e = t
        .exec(
            "elec.circuit.assign",
            json!({"circuit_id": c1, "device_ids": ["01900000-0000-7000-8000-0000000000ff"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "device_not_found");
    t.run("elec.circuit.unassign", json!({"device_ids": [s[1]]}));
    assert_eq!(t.circuits()["circuits"][0]["points"], 5);
}

/// REQ-05 : différentiel type A 30 mA ; les circuits s'y rattachent.
#[test]
fn req05_differentiel() {
    let mut t = T::new();
    let panel = t.panel();
    let rcd = t.run(
        "elec.panel.add_device",
        json!({"panel_id": panel, "kind": "rcd", "rcd_type": "A", "sensitivity_ma": 30}),
    )["equipment_id"]
        .clone();
    let c = t.circuit(&panel, json!({"usage": "cooking", "rcd_id": rcd}));
    let listed = t.circuits()["circuits"].clone();
    assert_eq!(listed[0]["rcd_id"], rcd);
    let eq = t.run("elec.panel.list", json!({}))["panels"][0]["equipment"][0].clone();
    assert_eq!(eq["rcd_type"], "A");
    assert_eq!(eq["sensitivity_ma"], 30);
    assert_eq!(eq["rating_a"], 40.0);
    // Un parafoudre n'est pas un différentiel.
    let surge = t.run(
        "elec.panel.add_device",
        json!({"panel_id": panel, "kind": "surge"}),
    )["equipment_id"]
        .clone();
    let e = t
        .exec(
            "elec.circuit.update",
            json!({"circuit_id": c["circuit_id"], "rcd_id": surge}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    // Retirer le différentiel détache ses circuits.
    t.run("elec.panel.remove_device", json!({"equipment_id": rcd}));
    assert!(t.circuits()["circuits"][0].get("rcd_id").is_none());
}

/// REQ-06 : parafoudre, recharge de véhicule, contacteur et coffret dans le tableau.
#[test]
fn req06_equipements() {
    let mut t = T::new();
    let panel = t.panel();
    for kind in ["surge", "ev", "contactor", "comm"] {
        t.run(
            "elec.panel.add_device",
            json!({"panel_id": panel, "kind": kind}),
        );
    }
    t.circuit(
        &panel,
        json!({"usage": "ev_charging", "section_mm2": 6, "breaker_a": 32}),
    );
    let p = t.run("elec.panel.list", json!({}))["panels"][0].clone();
    let kinds: Vec<&str> = p["equipment"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["surge", "ev", "contactor", "comm"]);
    assert_eq!(p["circuits"][0]["usage"], "ev_charging");
    // Un type de différentiel sur un parafoudre est refusé.
    let e = t
        .exec(
            "elec.panel.add_device",
            json!({"panel_id": panel, "kind": "surge", "rcd_type": "A"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-07 : schéma unifilaire avec chaque protection et chaque circuit.
#[test]
fn req07_schema() {
    let mut t = T::new();
    let panel = t.panel();
    let rcd = t.run(
        "elec.panel.add_device",
        json!({"panel_id": panel, "kind": "rcd", "rcd_type": "A"}),
    )["equipment_id"]
        .clone();
    let surge = t.run(
        "elec.panel.add_device",
        json!({"panel_id": panel, "kind": "surge"}),
    )["equipment_id"]
        .clone();
    let a = t.circuit(&panel, json!({"usage": "sockets", "rcd_id": rcd}))["circuit_id"].clone();
    let b = t.circuit(&panel, json!({"usage": "lighting", "rcd_id": rcd}))["circuit_id"].clone();
    let c = t.circuit(&panel, json!({"usage": "cooking"}))["circuit_id"].clone();
    let out = t.run("elec.panel.diagram", json!({"panel_id": panel}));
    assert_eq!(out["view_id"], panel);
    let lines = out["diagram"]["lines"].as_array().unwrap();
    for id in [&rcd, &surge, &a, &b, &c] {
        assert!(lines.iter().any(|l| l["object_id"] == *id), "{id}");
    }
    let texts: Vec<&str> = out["diagram"]["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["text"].as_str().unwrap())
        .collect();
    for want in [
        "C1",
        "C2",
        "C3",
        "20 A",
        "2,5 mm²",
        "6 mm²",
        "Prises",
        "Parafoudre",
    ] {
        assert!(texts.contains(&want), "{want} dans {texts:?}");
    }
    assert!(
        texts.iter().any(|t| t.contains("30 mA type A")),
        "{texts:?}"
    );
    assert!(out["paper_mm"][0].as_f64().unwrap() > 0.0);
    let e = t
        .exec(
            "elec.panel.diagram",
            json!({"panel_id": "01900000-0000-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "panel_not_found");
}

/// Textes du schéma : `(texte, [xmin, ymin, xmax, ymax])`.
fn diagram_texts(d: &Value) -> Vec<(String, [f64; 4])> {
    d["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let (s, h) = (
                t["text"].as_str().unwrap(),
                t["height_mm"].as_f64().unwrap(),
            );
            let (x, y) = (t["at"][0].as_f64().unwrap(), t["at"][1].as_f64().unwrap());
            let w = plancraft_geom::dimension::text_width(s, h);
            (s.to_owned(), [x, y, x + w, y + h])
        })
        .collect()
}

/// Ni texte sur un autre, ni trait dans un texte.
fn assert_readable(d: &Value) {
    let texts = diagram_texts(d);
    for (k, (name, a)) in texts.iter().enumerate() {
        for (other, b) in &texts[..k] {
            let apart = a[0] >= b[2] || b[0] >= a[2] || a[1] >= b[3] || b[1] >= a[3];
            assert!(apart, "{name} sur {other}");
        }
        for l in d["lines"].as_array().unwrap() {
            let at = |p: &str, k: usize| l[p][k].as_f64().unwrap();
            let (x0, x1) = (at("a", 0).min(at("b", 0)), at("a", 0).max(at("b", 0)));
            let (y0, y1) = (at("a", 1).min(at("b", 1)), at("a", 1).max(at("b", 1)));
            let apart = x0 >= a[2] || x1 <= a[0] || y0 >= a[3] || y1 <= a[1];
            assert!(apart, "trait dans {name}");
        }
    }
}

/// #565, #577 : un point par volet, dessiné ou non, quel que soit le nombre de commandes ; le
/// compte est dit incertain tant qu'il repose sur des volets non dessinés.
#[test]
fn volets_comptes_une_fois() {
    let mut t = T::new();
    let panel = t.panel();
    let controls: Vec<Value> = (1..=3)
        .map(|k| t.place("shutter_control", [1000.0 * f64::from(k), 0.0]))
        .collect();
    let motors: Vec<Value> = (1..=3)
        .map(|k| t.place("cable_outlet", [1000.0 * f64::from(k), 3000.0]))
        .collect();
    let (a, b, c) = (&controls[0], &controls[1], &controls[2]);
    let (m, n, o) = (&motors[0], &motors[1], &motors[2]);
    let points = |t: &mut T, usage: &str, devices: Value| {
        let c = t.circuit(
            &panel,
            json!({"usage": usage, "section_mm2": 1.5, "breaker_a": 16}),
        )["circuit_id"]
            .clone();
        t.run(
            "elec.circuit.assign",
            json!({"circuit_id": c, "device_ids": devices}),
        );
        let list = t.circuits();
        let row = list["circuits"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["circuit_id"] == c)
            .unwrap();
        let out = (row["points"].clone(), row["points_uncertain"] == true);
        t.run("elec.circuit.delete", json!({"circuit_id": c}));
        out
    };
    let sure = |n: u32| (json!(n), false);
    let unsure = |n: u32| (json!(n), true);
    // Sans liaison : une commande seule vaut son volet ; plusieurs, le compte est à confirmer.
    assert_eq!(points(&mut t, "shutters", json!([a])), sure(1));
    assert_eq!(points(&mut t, "shutters", json!([a, b])), unsure(2));
    assert_eq!(points(&mut t, "shutters", json!([a, m])), sure(1));
    assert_eq!(points(&mut t, "shutters", json!([a, m, n])), sure(2));
    // Trois volets dont un seul a sa sortie de câble.
    assert_eq!(points(&mut t, "shutters", json!([a, b, c, m])), unsure(3));
    assert_eq!(points(&mut t, "lighting", json!([a, b])), sure(0));
    // Le schéma le dit ; seules les sorties dessinées peuvent dépasser le maximum.
    let many: Vec<Value> = (0..9)
        .map(|k| t.place("shutter_control", [500.0 * f64::from(k), 6000.0]))
        .collect();
    let circuit = t.circuit(
        &panel,
        json!({"usage": "shutters", "section_mm2": 1.5, "breaker_a": 16}),
    )["circuit_id"]
        .clone();
    t.run(
        "elec.circuit.assign",
        json!({"circuit_id": circuit, "device_ids": many}),
    );
    let row = t.circuits()["circuits"][0].clone();
    assert_eq!(row["points"], 9, "{row}");
    assert_eq!(row["overloaded"], false);
    let marks = |t: &mut T| {
        let d = t.run("elec.panel.diagram", json!({"panel_id": panel}));
        let texts = diagram_texts(&d["diagram"]);
        texts.iter().filter(|(s, _)| s == "à confirmer").count()
    };
    assert_eq!(marks(&mut t), 1);
    t.run("elec.circuit.delete", json!({"circuit_id": circuit}));
    // Deux commandes pour le même volet, et une commande générale.
    let link = |t: &mut T, control: &Value, targets: Value| {
        t.run(
            "elec.link",
            json!({"control_id": control, "target_ids": targets}),
        );
    };
    link(&mut t, a, json!([m]));
    link(&mut t, b, json!([m]));
    assert_eq!(points(&mut t, "shutters", json!([a, b, m])), sure(1));
    // Le volet compte aussi quand seule sa commande est sur le circuit, une seule fois.
    assert_eq!(points(&mut t, "shutters", json!([a, b])), sure(1));
    // Une commande sans liaison à côté d'un volet relié : compte à confirmer.
    assert_eq!(points(&mut t, "shutters", json!([a, c, m])), unsure(2));
    link(&mut t, c, json!([m, n, o]));
    assert_eq!(
        points(&mut t, "shutters", json!([a, b, c, m, n, o])),
        sure(3)
    );
}

/// #537 : 24 circuits sur 4 différentiels tiennent sur une feuille A3 à l'échelle 1:1, sans texte
/// qui se chevauche.
#[test]
fn schema_de_24_circuits_sur_une_feuille_a3() {
    let mut t = T::new();
    let panel = t.panel();
    let usages = ["worktop_sockets", "washing_machine", "heating", "shutters"];
    for k in 0..4 {
        let rcd = t.run(
            "elec.panel.add_device",
            json!({"panel_id": panel, "kind": "rcd", "rcd_type": "AC"}),
        )["equipment_id"]
            .clone();
        for j in 0..6 {
            t.circuit(
                &panel,
                json!({"usage": usages[(k + j) % 4], "rcd_id": rcd, "section_mm2": 2.5, "breaker_a": 20,
                    "label": if j == 0 { json!("Électroménager de l'arrière-cuisine") } else { Value::Null }}),
            );
        }
    }
    for kind in ["surge", "contactor", "comm"] {
        t.run(
            "elec.panel.add_device",
            json!({"panel_id": panel, "kind": kind}),
        );
    }
    let out = t.run("elec.panel.diagram", json!({"panel_id": panel}));
    let (w, h) = (
        out["paper_mm"][0].as_f64().unwrap(),
        out["paper_mm"][1].as_f64().unwrap(),
    );
    // Intérieur du cadre d'une A3 en paysage, marges de 10 mm.
    assert!(w <= 400.0 && h <= 277.0, "{w} × {h}");
    let texts = diagram_texts(&out["diagram"]);
    for n in 1..=24 {
        assert!(texts.iter().any(|(s, _)| *s == format!("C{n}")), "C{n}");
    }
    assert_readable(&out["diagram"]);
}

/// #537 : un différentiel de plus d'une rangée se poursuit à la rangée suivante.
#[test]
fn schema_d_un_groupe_plus_long_qu_une_rangee() {
    let mut t = T::new();
    let panel = t.panel();
    let mut rcds = Vec::new();
    for count in [15, 1, 1] {
        let rcd = t.run(
            "elec.panel.add_device",
            json!({"panel_id": panel, "kind": "rcd", "rcd_type": "AC"}),
        )["equipment_id"]
            .clone();
        for _ in 0..count {
            t.circuit(&panel, json!({"usage": "sockets", "rcd_id": rcd}));
        }
        rcds.push(rcd);
    }
    let out = t.run("elec.panel.diagram", json!({"panel_id": panel}));
    assert!(out["paper_mm"][0].as_f64().unwrap() <= 400.0);
    assert_readable(&out["diagram"]);
    let texts = diagram_texts(&out["diagram"]);
    let mut heights: Vec<i64> = texts
        .iter()
        .filter(|(s, _)| s.starts_with('C'))
        .map(|(_, b)| b[1].round() as i64)
        .collect();
    heights.sort_unstable();
    heights.dedup();
    assert_eq!(heights.len(), 3, "trois rangées de circuits");
    // Le différentiel coupé n'est dessiné qu'une fois.
    assert_eq!(
        texts.iter().filter(|(s, _)| s.starts_with("ID ")).count(),
        3
    );
}

/// #550 : la largeur se demande ; un nom de tableau très long passe à la ligne.
#[test]
fn schema_a_la_largeur_demandee() {
    let mut t = T::new();
    let panel = t.panel();
    let rcd = t.run(
        "elec.panel.add_device",
        json!({"panel_id": panel, "kind": "rcd", "rcd_type": "AC"}),
    )["equipment_id"]
        .clone();
    for _ in 0..14 {
        t.circuit(&panel, json!({"usage": "sockets", "rcd_id": rcd}));
    }
    let name = "Tableau de répartition du logement principal et de la dépendance ".repeat(4);
    t.run(
        "elec.panel.update",
        json!({"panel_id": panel, "name": name.trim()}),
    );
    let mut heights = Vec::new();
    // A4 en portrait, A3 par défaut, A2, et une largeur plus petite qu'une colonne.
    for (width, limit) in [
        (Some(190.0), 190.0),
        (None, 400.0),
        (Some(574.0), 574.0),
        (Some(5.0), 48.0),
    ] {
        let mut input = json!({"panel_id": panel});
        if let Some(w) = width {
            input["width_mm"] = json!(w);
        }
        let out = t.run("elec.panel.diagram", input);
        let w = out["paper_mm"][0].as_f64().unwrap();
        assert!(w <= limit, "{width:?} : {w}");
        assert_readable(&out["diagram"]);
        heights.push(out["paper_mm"][1].as_f64().unwrap());
    }
    assert!(
        heights[0] > heights[1] && heights[1] > heights[2],
        "{heights:?}"
    );
    // Un différentiel par circuit : son libellé ne dépasse pas en bout de rangée.
    let panel = t.panel();
    for _ in 0..12 {
        let rcd = t.run(
            "elec.panel.add_device",
            json!({"panel_id": panel, "kind": "rcd", "rcd_type": "AC"}),
        )["equipment_id"]
            .clone();
        t.circuit(&panel, json!({"usage": "sockets", "rcd_id": rcd}));
    }
    let out = t.run("elec.panel.diagram", json!({"panel_id": panel}));
    assert!(out["paper_mm"][0].as_f64().unwrap() <= 400.0);
    assert_readable(&out["diagram"]);
    for bad in [0.0, -10.0] {
        let e = t
            .exec(
                "elec.panel.diagram",
                json!({"panel_id": panel, "width_mm": bad}),
            )
            .unwrap_err();
        assert_eq!(e.code, "invalid_input");
    }
}

/// REQ-09 : circuit de plaque de cuisson : section et calibre de la règle FR ; prises en
/// 1,5 mm² : 16 A ; sans valeur pour l'usage : il faut les donner.
#[test]
fn req09_valeurs_proposees() {
    let mut t = T::new();
    let panel = t.panel();
    let r = plancraft_rules::Referential::builtin()
        .get("fr.electrical.circuits", "2026-12-17")
        .unwrap();
    let c = t.circuit(&panel, json!({"usage": "cooking"}));
    assert_eq!(c["section_mm2"].as_f64(), r.number("cooking_section"));
    assert_eq!(c["section_mm2"], 6.0);
    assert_eq!(c["breaker_a"], 32.0);
    assert_eq!(c["warnings"][0]["code"], "rule_unverified");
    assert_eq!(c["warnings"][0]["rule_id"], "fr.electrical.circuits");
    let c = t.circuit(&panel, json!({"usage": "sockets", "section_mm2": 1.5}));
    assert_eq!(c["breaker_a"], 16.0);
    assert_eq!(c["max_points"], 8);
    let e = t
        .exec(
            "elec.circuit.create",
            json!({"panel_id": panel, "usage": "heating"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert_eq!(e.path, "/section_mm2");
    // Édition 2002/A3 pour un projet plus ancien : 8 prises en 2,5 mm².
    let old = plancraft_rules::Referential::builtin()
        .get("fr.electrical.circuits", "2014-06-01")
        .unwrap();
    assert_eq!(old.number("sockets_max_points"), Some(8.0));
    assert_eq!(old.number("sockets_small_max_points"), Some(5.0));
}

/// REQ-10 : un point rattaché à aucun circuit est signalé ; une commande ne l'est pas.
#[test]
fn req10_non_affectes() {
    let mut t = T::new();
    let panel = t.panel();
    let c = t.circuit(&panel, json!({"usage": "sockets"}))["circuit_id"].clone();
    let s = t.sockets(2);
    let switch = t.place("switch", [1000.0, 1200.0]);
    t.run(
        "elec.circuit.assign",
        json!({"circuit_id": c, "device_ids": [s[0]]}),
    );
    let out = t.circuits();
    assert_eq!(out["unassigned"], json!([s[1]]));
    assert!(!out["unassigned"].as_array().unwrap().contains(&switch));
}

/// REQ-11 : 9 prises sur un circuit en 1,5 mm² (maximum 8) : dépassement signalé.
#[test]
fn req11_charge() {
    let mut t = T::new();
    let panel = t.panel();
    let c =
        t.circuit(&panel, json!({"usage": "sockets", "section_mm2": 1.5}))["circuit_id"].clone();
    let s = t.sockets(9);
    t.run(
        "elec.circuit.assign",
        json!({"circuit_id": c, "device_ids": s}),
    );
    let listed = t.circuits()["circuits"][0].clone();
    assert_eq!(listed["points"], 9);
    assert_eq!(listed["max_points"], 8);
    assert_eq!(listed["overloaded"], true);
    t.run("elec.circuit.unassign", json!({"device_ids": [s[8]]}));
    assert_eq!(t.circuits()["circuits"][0]["overloaded"], false);
}

/// #577 : un maximum de volets n'est dépassé que par des volets sûrs. Les règles françaises n'en
/// donnent pas ; le maximum des prises (8) en tient lieu ici.
#[test]
fn volets_surs_seuls_au_dela_du_maximum() {
    let mut t = T::new();
    let panel = t.panel();
    let circuit = t.circuit(
        &panel,
        json!({"usage": "shutters", "section_mm2": 1.5, "breaker_a": 16}),
    )["circuit_id"]
        .clone();
    let base = plancraft_rules::Referential::builtin()
        .find("FR", "electrical", "circuits", "2010-01-01")
        .unwrap();
    let mut version = base.version.clone();
    let max = version.parameters["sockets_max_points"].clone();
    version.parameters.insert("shutters_max_points".into(), max);
    let r = plancraft_rules::Resolved {
        rule: base.rule,
        version: &version,
        jurisdiction: base.jurisdiction,
    };
    let row = |t: &T| {
        let p = &t.ws.docs[&t.doc].project;
        let l = plancraft_commands::elec_circuit::listed(p, &p.electrical_panels[0], Some(&r));
        (l[0].points, l[0].overloaded, l[0].points_uncertain)
    };
    let assign = |t: &mut T, kind: &str, y: f64| {
        let ids: Vec<Value> = (0..9)
            .map(|k| t.place(kind, [400.0 * f64::from(k), y]))
            .collect();
        t.run(
            "elec.circuit.assign",
            json!({"circuit_id": circuit, "device_ids": ids}),
        );
    };
    assign(&mut t, "shutter_control", 3000.0);
    assert_eq!(row(&t), (9, false, true));
    assign(&mut t, "cable_outlet", 4000.0);
    assert_eq!(row(&t), (9, true, false));
}
