//! Tests de la story S09.2 : réseaux d'eau froide, d'eau chaude et d'évacuation (tableau
//! « Vérification »).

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
    /// Murs (bas, droite, haut, gauche) de la pièce intérieure 3000 × 2500 : faces intérieures
    /// en y = 0, x = 3000, y = 2500, x = 0.
    walls: Vec<String>,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Salle d'eau"}), &mut ws)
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
            json!({"level_id": l0, "points": [[-100, -100], [3100, -100], [3100, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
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
    fn place(&mut self, kind: &str, point: [f64; 2], extra: Value) -> Value {
        let mut input = json!({"level_id": self.l0, "kind": kind, "point": point});
        if let Some(m) = extra.as_object() {
            for (k, v) in m {
                input[k] = v.clone();
            }
        }
        self.run("plumb.fixture.place", input)
    }
    /// Raccordement `kind` de l'appareil `fixture_id` : point en plan et hauteur.
    fn connection(&mut self, fixture: &Value, kind: &str) -> ([f64; 2], f64) {
        let id = fixture["fixture_id"].clone();
        let listed = self.run("plumb.fixture.list", json!({}))["fixtures"].clone();
        let f = listed
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["fixture_id"] == id)
            .unwrap()
            .clone();
        let c = f["connections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["kind"] == kind)
            .unwrap()
            .clone();
        (
            [
                c["point"][0].as_f64().unwrap(),
                c["point"][1].as_f64().unwrap(),
            ],
            c["height"].as_f64().unwrap(),
        )
    }
    fn pipe(&mut self, network: &str, points: Value, extra: Value) -> Value {
        let mut input = json!({"level_id": self.l0, "network": network, "points": points});
        if let Some(m) = extra.as_object() {
            for (k, v) in m {
                input[k] = v.clone();
            }
        }
        self.run("plumb.pipe.create", input)
    }
    fn pipes(&mut self) -> Vec<Value> {
        self.run("plumb.pipe.list", json!({}))["pipes"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn issues(&mut self) -> Vec<Value> {
        self.run("plumb.check", json!({}))["issues"]
            .as_array()
            .unwrap()
            .clone()
    }
}

/// Évacuation de l'appareil `fixture` jusqu'au point `to` (en plan), à la pente `pct` %.
fn drain(t: &mut T, fixture: &Value, to: [f64; 2], pct: f64) -> Value {
    let (c, h) = t.connection(fixture, "waste");
    let d = (to[0] - c[0]).hypot(to[1] - c[1]);
    t.pipe(
        "waste",
        json!([[c[0], c[1], h], [to[0], to[1], h - d * pct / 100.0]]),
        json!({}),
    )
}

/// REQ-01 : tracé d'eau froide de 3 points.
#[test]
fn req01_trace() {
    let mut t = T::new();
    let out = t.pipe(
        "cold",
        json!([[500, 500, 300], [1500, 500, 300], [1500, 1500, 300]]),
        json!({"material": "PER", "diameter_mm": 16}),
    );
    let listed = t.pipes();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["pipe_id"], out["pipe_id"]);
    assert_eq!(listed[0]["network"], "cold");
    assert_eq!(listed[0]["material"], "PER");
    assert_eq!(listed[0]["length_mm"], 2000.0);
    assert!(
        listed[0].get("slope_pct").is_none(),
        "pas de pente hors évacuation"
    );
    // Annuler le tracé le retire, rétablir le remet.
    t.run("history.undo", json!({}));
    assert!(t.pipes().is_empty());
    t.run("history.redo", json!({}));
    assert_eq!(t.pipes()[0]["pipe_id"], out["pipe_id"]);
    // Moins de deux points, point répété, diamètre nul, niveau inconnu.
    for (points, d) in [
        (json!([[0, 0, 0]]), json!(null)),
        (json!([[0, 0, 0], [0, 0, 0]]), json!(null)),
        (json!([[0, 0, 0], [100, 0, 0]]), json!(0)),
    ] {
        let mut input = json!({"level_id": t.l0, "network": "hot", "points": points});
        if !d.is_null() {
            input["diameter_mm"] = d;
        }
        let e = t.exec("plumb.pipe.create", input).unwrap_err();
        assert_eq!(e.code, "invalid_input");
    }
    let e = t
        .exec(
            "plumb.pipe.create",
            json!({"level_id": "01900000-0000-7000-8000-0000000000ff", "network": "hot", "points": [[0, 0, 0], [100, 0, 0]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    // Mise à jour et suppression.
    let id = out["pipe_id"].clone();
    t.run(
        "plumb.pipe.update",
        json!({"pipe_id": id, "points": [[500, 500, 300], [2500, 500, 300]]}),
    );
    assert_eq!(t.pipes()[0]["length_mm"], 2000.0);
    t.run("plumb.pipe.delete", json!({"pipe_id": id}));
    assert!(t.pipes().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.pipes().len(), 1);
    let e = t
        .exec(
            "plumb.pipe.delete",
            json!({"pipe_id": "01900000-0000-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "pipe_not_found");
}

/// REQ-02 : extrémité à 20 mm du raccord d'eau froide du lavabo : reliée au lavabo, et portée
/// sur le raccord.
#[test]
fn req02_raccordement() {
    let mut t = T::new();
    let basin = t.place("washbasin", [1000.0, 1200.0], json!({"rotation_deg": 0}));
    let (c, h) = t.connection(&basin, "cold");
    let out = t.pipe(
        "cold",
        json!([[c[0] + 20.0, c[1], h], [c[0] + 20.0, 300, h]]),
        json!({}),
    );
    assert_eq!(out["connected_to"], json!([basin["fixture_id"]]), "{out}");
    assert!((out["points"][0][0].as_f64().unwrap() - c[0]).abs() < 1e-6);
    // Un tronçon d'eau chaude au même endroit ne se raccorde pas au raccord d'eau froide.
    let (hc, _) = t.connection(&basin, "hot");
    let far = t.pipe(
        "hot",
        json!([[c[0] + 20.0, c[1], h], [c[0] + 20.0, 300, h]]),
        json!({}),
    );
    if (hc[0] - c[0] - 20.0).hypot(hc[1] - c[1]) > 50.0 {
        assert_eq!(far["connected_to"], json!([]));
    }
    // Loin de tout raccord : rien.
    let free = t.pipe("cold", json!([[2500, 300, 0], [2500, 900, 0]]), json!({}));
    assert_eq!(free["connected_to"], json!([]));
}

/// REQ-03 : les altitudes des points sont enregistrées.
#[test]
fn req03_altitudes() {
    let mut t = T::new();
    t.pipe(
        "hot",
        json!([[500, 500, 1050], [500, 1500, 300], [1500, 1500, -50]]),
        json!({}),
    );
    let p = &t.pipes()[0];
    let z: Vec<f64> = p["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q[2].as_f64().unwrap())
        .collect();
    assert_eq!(z, vec![1050.0, 300.0, -50.0]);
}

/// REQ-04 : 2000 mm de long, 40 mm de dénivelé : pente 2 %.
#[test]
fn req04_pente() {
    let mut t = T::new();
    let out = t.pipe(
        "waste",
        json!([[500, 500, 100], [2500, 500, 60]]),
        json!({}),
    );
    assert_eq!(out["slope_pct"], json!([2.0]));
    // Saisi dans l'autre sens, sans appareil : l'eau descend toujours du point le plus haut.
    let out = t.pipe(
        "waste",
        json!([[2500, 900, 60], [500, 900, 100]]),
        json!({}),
    );
    assert_eq!(out["slope_pct"], json!([2.0]));
    // Descente verticale : pas de pente.
    let out = t.pipe(
        "waste",
        json!([[500, 2000, 100], [500, 2000, -300]]),
        json!({}),
    );
    assert_eq!(out["slope_pct"], json!([null]));
}

/// REQ-05 : évacuation de douche raccordée sans diamètre : la règle FR ne donne pas de minimum
/// universel par appareil (NF DTU 60.11 P2), aucun diamètre n'est proposé et le
/// dimensionnement est signalé à vérifier.
#[test]
fn req05_diametre_propose() {
    let mut t = T::new();
    let shower = t.place("shower", [1500.0, 1250.0], json!({}));
    let out = drain(&mut t, &shower, [2700.0, 1250.0], 2.0);
    let r = plancraft_rules::Referential::builtin()
        .get("fr.plumbing.waste_diameter", "2026-12-16")
        .unwrap();
    assert_eq!(r.number("shower"), None);
    assert!(out["diameter_mm"].is_null(), "{out}");
    assert_eq!(out["warnings"][0]["code"], "diameter_to_verify");
    assert_eq!(out["warnings"][0]["rule_id"], "fr.plumbing.waste_diameter");
    assert!(t.pipes()[0]["diameter_mm"].is_null());
    // Un diamètre saisi est gardé.
    let wc = t.place("wc", [800.0, 2150.0], json!({}));
    let (c, h) = t.connection(&wc, "waste");
    let out = t.pipe(
        "waste",
        json!([[c[0], c[1], h], [c[0], 300, h - 30.0]]),
        json!({"diameter_mm": 110}),
    );
    assert_eq!(out["diameter_mm"], 110.0);
}

/// REQ-06 : pente de 0,5 % sous le minimum de 1 % : `slope_low` ; 4 % : aucun plafond opposable
/// dans la règle FR, pas d'écart.
#[test]
fn req06_controle_pente() {
    let mut t = T::new();
    let low = t.pipe(
        "waste",
        json!([[500, 500, 100], [2500, 500, 90]]),
        json!({}),
    );
    let issues = t.issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0]["pipe_id"], low["pipe_id"]);
    assert_eq!(issues[0]["kind"], "slope_low");
    assert_eq!(issues[0]["segment"], 0);
    assert_eq!(issues[0]["value"], 0.5);
    assert_eq!(issues[0]["expected"], 1.0);
    assert_eq!(issues[0]["rule_id"], "fr.plumbing.waste_slope");
    assert_eq!(issues[0]["severity"], "warning");
    t.run("plumb.pipe.delete", json!({"pipe_id": low["pipe_id"]}));
    t.pipe(
        "waste",
        json!([[500, 500, 100], [1500, 500, 60]]),
        json!({}),
    );
    assert!(t.issues().is_empty(), "{:?}", t.issues());
    // Les réseaux d'eau ne sont pas contrôlés en pente.
    t.run("history.undo", json!({}));
    t.pipe(
        "cold",
        json!([[500, 500, 100], [2500, 500, 100]]),
        json!({}),
    );
    assert!(t.issues().is_empty());
    let out = t.run("plumb.check", json!({}));
    assert_eq!(out["warnings"][0]["code"], "rule_unverified");
}

/// REQ-07 : WC sur un tronçon de 40 : la règle FR ne fixe plus de minimum universel par
/// appareil (NF DTU 60.11 P2) ; pas d'écart `diameter_small`, le contrôle signale le
/// dimensionnement à vérifier.
#[test]
fn req07_controle_diametre() {
    let mut t = T::new();
    let wc = t.place("wc", [1500.0, 1250.0], json!({}));
    let (c, h) = t.connection(&wc, "waste");
    t.pipe(
        "waste",
        json!([[c[0], c[1], h], [2700, c[1], h - 0.02 * (2700.0 - c[0])]]),
        json!({"diameter_mm": 40}),
    );
    assert!(t.issues().is_empty(), "{:?}", t.issues());
    let out = t.run("plumb.check", json!({}));
    let codes: Vec<_> = out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| (w["code"].clone(), w["rule_id"].clone()))
        .collect();
    assert!(
        codes.contains(&(
            json!("diameter_to_verify"),
            json!("fr.plumbing.waste_diameter")
        )),
        "{codes:?}"
    );
}

/// REQ-08 : un segment qui remonte dans le sens d'écoulement est une erreur, quel que soit le
/// sens de saisie des points (le sens vient de l'appareil).
#[test]
fn req08_contre_pente() {
    let mut t = T::new();
    let shower = t.place("shower", [1500.0, 1250.0], json!({}));
    let (c, h) = t.connection(&shower, "waste");
    // Saisi de la douche vers l'aval, en remontant.
    let a = t.pipe(
        "waste",
        json!([[c[0], c[1], h - 50.0], [2700, c[1], h + 20.0]]),
        json!({}),
    );
    let issues = t.issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0]["kind"], "counter_slope");
    assert_eq!(issues[0]["severity"], "error");
    assert!(issues[0]["value"].as_f64().unwrap() < 0.0);
    t.run("plumb.pipe.delete", json!({"pipe_id": a["pipe_id"]}));
    // Saisi de l'aval vers la douche : même tracé, même erreur.
    t.pipe(
        "waste",
        json!([[2700, c[1], h + 20.0], [c[0], c[1], h - 50.0]]),
        json!({}),
    );
    let issues = t.issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0]["kind"], "counter_slope");
    // Une bonne pente saisie de l'aval vers la douche ne remonte pas.
    t.run("history.undo", json!({}));
    t.pipe(
        "waste",
        json!([[2700, c[1], h - 30.0], [c[0], c[1], h]]),
        json!({}),
    );
    assert!(t.issues().is_empty(), "{:?}", t.issues());
}

/// REQ-10 : un tronçon qui traverse une cloison et un plancher enregistre ses traversées.
#[test]
fn req10_traversees() {
    let mut t = T::new();
    let p = t.run(
        "partition.create",
        json!({"level_id": t.l0, "points": [[1500, 0], [1500, 2500]]}),
    );
    let partition = p["wall_ids"][0].clone();
    let out = t.pipe(
        "cold",
        json!([[500, 1000, 300], [2500, 1000, 300], [2500, 1000, -500]]),
        json!({}),
    );
    let crossings = out["crossings"].as_array().unwrap();
    let wall: Vec<&Value> = crossings.iter().filter(|c| c["kind"] == "wall").collect();
    assert_eq!(wall.len(), 1, "{crossings:?}");
    assert_eq!(wall[0]["element_id"], partition);
    assert_eq!(wall[0]["segment"], 0);
    assert!((wall[0]["point"][0].as_f64().unwrap() - 1500.0).abs() < 1.0);
    let floor: Vec<&Value> = crossings.iter().filter(|c| c["kind"] == "floor").collect();
    assert_eq!(floor.len(), 1, "{crossings:?}");
    assert_eq!(floor[0]["segment"], 1);
    // Au-dessus du haut de la cloison : pas de traversée de mur.
    let high = t.pipe(
        "cold",
        json!([[500, 1200, 5000], [2500, 1200, 5000]]),
        json!({}),
    );
    assert!(high.get("crossings").is_none_or(|c| c
        .as_array()
        .unwrap()
        .iter()
        .all(|c| c["kind"] != "wall")));
    // Les traversées sont aussi dans la liste des tronçons (métrés).
    assert_eq!(t.pipes()[0]["crossings"], out["crossings"]);
}

/// Vérification de la story : douche, vasque et WC d'une salle d'eau reliés à une chute :
/// `plumb.check` ne signale rien ; baisser le départ de la douche fait une contre-pente.
#[test]
fn s09_2_salle_d_eau() {
    let mut t = T::new();
    let shower = t.place("shower", [500.0, 500.0], json!({}));
    let basin = t.place("basin", [1500.0, 400.0], json!({}));
    let wc = t.place("wc", [1500.0, 2150.0], json!({}));
    let stack = [2700.0, 1250.0];
    t.pipe(
        "waste",
        json!([[stack[0], stack[1], 1000], [stack[0], stack[1], -400]]),
        json!({"diameter_mm": 100}),
    );
    let s = drain(&mut t, &shower, stack, 2.0);
    let b = drain(&mut t, &basin, stack, 2.0);
    let w = drain(&mut t, &wc, stack, 2.0);
    // Pas de minimum universel par appareil dans la règle FR : aucun diamètre proposé.
    for x in [&s, &b, &w] {
        assert!(x["diameter_mm"].is_null(), "{x}");
        assert_eq!(x["warnings"][0]["code"], "diameter_to_verify");
    }
    assert!(t.issues().is_empty(), "{:?}", t.issues());
    let listed = t.pipes();
    let mut upstream: Vec<Value> = listed[0]["upstream"].as_array().unwrap().clone();
    upstream.sort_by_key(|v| v.to_string());
    let mut all = vec![
        shower["fixture_id"].clone(),
        basin["fixture_id"].clone(),
        wc["fixture_id"].clone(),
    ];
    all.sort_by_key(|v| v.to_string());
    assert_eq!(upstream, all, "la chute reçoit les trois appareils");
    // Baisser le départ de la douche sous l'arrivée à la chute.
    let mut points = s["points"].clone();
    let end_z = points[1][2].as_f64().unwrap();
    points[0][2] = json!(end_z - 50.0);
    t.run(
        "plumb.pipe.update",
        json!({"pipe_id": s["pipe_id"], "points": points}),
    );
    let issues = t.issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0]["pipe_id"], s["pipe_id"]);
    assert_eq!(issues[0]["kind"], "counter_slope");
}

/// #516 : une chute qui part du milieu d'un tronçon en reçoit l'eau, sans contre-pente, quel que
/// soit le sens de saisie. Elle ne reçoit pas les appareils raccordés plus loin en aval.
#[test]
fn chute_partie_du_milieu_d_un_troncon() {
    for reversed in [false, true] {
        let mut t = T::new();
        let shower = t.place("shower", [600.0, 1250.0], json!({}));
        let basin = t.place("basin", [2200.0, 2200.0], json!({}));
        let (c, h) = t.connection(&shower, "waste");
        let (l, lh) = t.connection(&basin, "waste");
        let end = c[0] + 2000.0;
        t.pipe(
            "waste",
            json!([[c[0], c[1], h], [end, c[1], h - 40.0]]),
            json!({}),
        );
        // Raccordement du lavabo, en aval de la chute.
        let far = c[0] + 1500.0;
        t.pipe(
            "waste",
            json!([
                [l[0], l[1], lh],
                [l[0], l[1], h + 20.0],
                [far, c[1], h - 30.0]
            ]),
            json!({}),
        );
        let mut points = vec![
            json!([c[0] + 500.0, c[1], h - 10.0]),
            json!([c[0] + 500.0, c[1], h - 580.0]),
        ];
        if reversed {
            points.reverse();
        }
        let drop = t.pipe("waste", json!(points), json!({}));
        let kinds: Vec<Value> = t.issues().iter().map(|i| i["kind"].clone()).collect();
        assert!(!kinds.contains(&json!("counter_slope")), "{kinds:?}");
        let listed = t.pipes();
        let row = listed
            .iter()
            .find(|p| p["pipe_id"] == drop["pipe_id"])
            .unwrap();
        assert_eq!(
            row["upstream"],
            json!([shower["fixture_id"]]),
            "la chute reçoit la douche, pas le lavabo raccordé plus loin"
        );
    }
}

/// #516 : un branchement en pente douce qui remonte vers le milieu d'un tronçon reste en erreur.
#[test]
fn branchement_qui_remonte_vers_un_troncon() {
    let mut t = T::new();
    let shower = t.place("shower", [600.0, 1250.0], json!({}));
    let (c, h) = t.connection(&shower, "waste");
    t.pipe(
        "waste",
        json!([[c[0], c[1], h], [c[0] + 2000.0, c[1], h - 40.0]]),
        json!({}),
    );
    t.pipe(
        "waste",
        json!([
            [c[0] + 1000.0, c[1] + 800.0, h - 60.0],
            [c[0] + 1000.0, c[1], h - 20.0]
        ]),
        json!({}),
    );
    let issues = t.issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0]["kind"], "counter_slope");
}

/// #516 : un lavabo se vide dans un tronçon bas, puis une montée raide remonte l'eau au milieu du
/// collecteur de la douche. C'est une contre-pente, quels que soient l'ordre et le sens de saisie,
/// et le lavabo compte en amont du collecteur. Avec une sortie basse au pied, la même pièce est une
/// chute.
#[test]
fn montee_raide_vers_le_milieu_d_un_collecteur() {
    for outlet in [false, true] {
        for case in 0..12 {
            let mut t = T::new();
            let shower = t.place("shower", [600.0, 1250.0], json!({}));
            let basin = t.place("basin", [2200.0, 2200.0], json!({}));
            let (c, h) = t.connection(&shower, "waste");
            let (l, lh) = t.connection(&basin, "waste");
            let mid = c[0] + 1000.0;
            let low = h - 600.0;
            let collector = vec![[c[0], c[1], h], [c[0] + 2000.0, c[1], h - 40.0]];
            let branch = vec![[l[0], l[1], lh], [l[0], l[1], low + 20.0], [mid, c[1], low]];
            let mut riser = vec![[mid, c[1], low], [mid, c[1], h - 20.0]];
            if case % 2 == 1 {
                riser.reverse();
            }
            let mut order = [(0, collector), (1, branch), (2, riser)];
            order.rotate_left(case / 2 % 3);
            if case >= 6 {
                order.reverse();
            }
            if outlet {
                let sewer = json!([[mid, c[1], low], [mid, c[1] - 1000.0, low - 20.0]]);
                t.pipe("waste", sewer, json!({}));
            }
            let mut ids = [Value::Null, Value::Null, Value::Null];
            for (k, points) in order {
                ids[k] = t.pipe("waste", json!(points), json!({}))["pipe_id"].clone();
            }
            let issues = t.issues();
            let up: Vec<&Value> = issues
                .iter()
                .filter(|i| i["kind"] == "counter_slope")
                .map(|i| &i["pipe_id"])
                .collect();
            let listed = t.pipes();
            let feeds = |id: &Value, fixture: &Value| {
                let row = listed.iter().find(|p| p["pipe_id"] == *id).unwrap();
                let upstream = row["upstream"].as_array().unwrap();
                upstream.contains(&fixture["fixture_id"])
            };
            if outlet {
                assert!(up.is_empty(), "cas {case} : {issues:?}");
                assert!(feeds(&ids[2], &shower) && !feeds(&ids[2], &basin));
            } else {
                assert_eq!(up, [&ids[2]], "cas {case} : {issues:?}");
                assert!(feeds(&ids[2], &basin) && !feeds(&ids[2], &shower));
                assert!(feeds(&ids[0], &basin) && !feeds(&ids[1], &shower));
            }
        }
    }
}

/// Toutes les saisies d'un même dessin : chaque ordre de tracé et, pour les tronçons `turning`,
/// chaque sens. Au-delà de cinq tronçons, un ordre sur sept, pour la durée.
fn every_drawing(
    pipes: &[Vec<[f64; 3]>],
    turning: &[usize],
    mut seen: impl FnMut(&str, &mut T, &[Value]),
) {
    fn orders(n: usize) -> Vec<Vec<usize>> {
        if n == 0 {
            return vec![Vec::new()];
        }
        (orders(n - 1).into_iter())
            .flat_map(|o| {
                (0..n).map(move |at| {
                    let mut o = o.clone();
                    o.insert(at, n - 1);
                    o
                })
            })
            .collect()
    }
    let mut t = T::new();
    t.place("shower", [600.0, 1250.0], json!({}));
    t.place("basin", [2200.0, 2200.0], json!({}));
    let step = if pipes.len() > 5 { 7 } else { 1 };
    for order in orders(pipes.len()).into_iter().step_by(step) {
        for turned in 0..1u32 << turning.len() {
            let project = &mut t.ws.docs.get_mut(&t.doc).unwrap().project;
            project.levels[0].pipes.clear();
            let mut ids = vec![Value::Null; pipes.len()];
            for &k in &order {
                let mut points = pipes[k].clone();
                if (turning.iter().enumerate()).any(|(b, &x)| x == k && turned >> b & 1 == 1) {
                    points.reverse();
                }
                ids[k] = t.pipe("waste", json!(points), json!({}))["pipe_id"].clone();
            }
            seen(&format!("ordre {order:?}, sens {turned:b}"), &mut t, &ids);
        }
    }
}

/// Raccordements de la douche et du lavabo de `every_drawing`.
fn two_fixtures() -> ([f64; 3], [f64; 3]) {
    let mut t = T::new();
    let shower = t.place("shower", [600.0, 1250.0], json!({}));
    let basin = t.place("basin", [2200.0, 2200.0], json!({}));
    let ((c, h), (l, lh)) = (
        t.connection(&shower, "waste"),
        t.connection(&basin, "waste"),
    );
    ([c[0], c[1], h], [l[0], l[1], lh])
}

fn counter_slopes(t: &mut T) -> Vec<Value> {
    let mut up: Vec<Value> = (t.issues().iter())
        .filter(|i| i["kind"] == "counter_slope")
        .map(|i| i["pipe_id"].clone())
        .collect();
    up.dedup();
    up
}

/// #516 : tant que la sortie n'est pas dessinée, une chute dont le pied reçoit un appareil n'est
/// pas une montée, même prolongée au-dessus par une ventilation.
#[test]
fn chute_dont_la_sortie_manque_encore() {
    let ([x, y, h], [bx, by, bh]) = two_fixtures();
    let (mid, low) = (x + 1000.0, h - 600.0);
    let collector = vec![[x, y, h], [mid, y, h - 20.0]];
    let branch = vec![[bx, by, bh], [bx, by, low + 20.0], [mid, y, low]];
    for top in [h - 20.0, h + 2000.0] {
        let chute = vec![[mid, y, top], [mid, y, low]];
        every_drawing(
            &[collector.clone(), branch.clone(), chute],
            &[0, 1, 2],
            |case, t, _| {
                assert_eq!(counter_slopes(t), [] as [Value; 0], "haut à {top}, {case}");
            },
        );
    }
}

/// #516 : une branche en pente vers le haut de la chute, pas encore reliée à son appareil, n'est
/// pas une sortie ; elle part de la tête de chute ou du collecteur, en un ou deux tronçons.
#[test]
fn chute_avec_une_branche_sans_appareil() {
    let ([x, y, h], [bx, by, bh]) = two_fixtures();
    let (mid, low, top) = (x + 1000.0, h - 600.0, h - 20.0);
    let collector = vec![[x, y, h], [mid, y, top]];
    let branch = vec![[bx, by, bh], [bx, by, low + 20.0], [mid, y, low]];
    let chute = vec![[mid, y, top], [mid, y, low]];
    let head = vec![vec![[mid + 1000.0, y, h], [mid, y, top]]];
    let tee = vec![vec![[x + 500.0, y + 500.0, h], [x + 500.0, y, h - 10.0]]];
    let long = vec![
        vec![[mid + 1000.0, y, h], [mid + 500.0, y, h - 10.0]],
        vec![[mid + 500.0, y, h - 10.0], [mid, y, top]],
    ];
    // Bout plat : une polyligne, un tronçon doux puis un plat, ou deux doux puis un plat ; en tête
    // de chute et sur le collecteur.
    let flat = |from: [f64; 3], dx: f64, dy: f64| {
        let at = |k: f64, z: f64| [from[0] + dx * k, from[1] + dy * k, from[2] + z];
        [
            vec![vec![at(3.0, 5.0), at(2.0, 5.0), at(0.0, 0.0)]],
            vec![
                vec![at(3.0, 5.0), at(2.0, 5.0)],
                vec![at(2.0, 5.0), at(0.0, 0.0)],
            ],
            vec![
                vec![at(3.0, 5.0), at(2.0, 5.0)],
                vec![at(2.0, 5.0), at(1.0, 2.5)],
                vec![at(1.0, 2.5), at(0.0, 0.0)],
            ],
        ]
    };
    let ends = flat([mid, y, top], 300.0, 0.0);
    let tees = flat([x + 500.0, y, h - 10.0], 0.0, 200.0);
    let waitings = [head, tee, long].into_iter().chain(ends).chain(tees);
    for waiting in waitings {
        let mut pipes = vec![collector.clone(), branch.clone(), chute.clone()];
        pipes.extend(waiting);
        let turning: &[usize] = match pipes.len() {
            4 => &[0, 2, 3],
            5 => &[3],
            _ => &[],
        };
        every_drawing(&pipes, turning, |case, t, ids| {
            let up = counter_slopes(t);
            assert!(up.is_empty(), "{pipes:?}, {case} : {up:?}, {ids:?}");
        });
    }
}

/// #516 : une montée vers un collecteur lui-même en contre-pente, d'un ou de deux tronçons, reste
/// signalée avec lui.
#[test]
fn montee_vers_un_collecteur_en_contre_pente() {
    let ([x, y, h], [bx, by, bh]) = two_fixtures();
    let (mid, low) = (x + 1000.0, h - 600.0);
    let branch = vec![[bx, by, bh], [bx, by, low + 20.0], [mid, y, low]];
    let riser = vec![[mid, y, low], [mid, y, h + 20.0]];
    let whole = vec![vec![[x, y, h], [x + 2000.0, y, h + 40.0]]];
    let halves = vec![
        vec![[x, y, h], [mid, y, h + 20.0]],
        vec![[mid, y, h + 20.0], [x + 2000.0, y, h + 40.0]],
    ];
    for collector in [whole, halves] {
        let mut pipes = vec![branch.clone(), riser.clone()];
        pipes.extend(collector);
        every_drawing(&pipes, &[1, 2], |case, t, ids| {
            let up = counter_slopes(t);
            assert!(
                ids[1..].iter().all(|id| up.contains(id)),
                "{pipes:?}, {case} : {up:?}"
            );
        });
    }
}

/// #516 : deux montées depuis le même tronçon bas sont deux contre-pentes : l'une n'est pas une
/// sortie pour l'autre.
#[test]
fn deux_montees_depuis_le_meme_troncon() {
    let ([x, y, h], [bx, by, bh]) = two_fixtures();
    let (a, b, low) = (x + 600.0, x + 1200.0, h - 600.0);
    let collector = vec![[x, y, h], [x + 2000.0, y, h - 40.0]];
    let branch = vec![
        [bx, by, bh],
        [bx, by, low + 20.0],
        [b, y, low + 10.0],
        [a, y, low],
    ];
    let first = vec![[a, y, low], [a, y, h - 12.0]];
    let second = vec![[b, y, low + 10.0], [b, y, h - 24.0]];
    every_drawing(
        &[collector, branch, first, second],
        &[0, 1, 2, 3],
        |case, t, ids| {
            let up = counter_slopes(t);
            assert!(
                up.len() == 2 && up.contains(&ids[2]) && up.contains(&ids[3]),
                "{case} : {up:?}"
            );
        },
    );
}

/// #516 : deux montées à la suite, par un tronçon intermédiaire, sont deux contre-pentes.
#[test]
fn deux_montees_a_la_suite() {
    let ([x, y, h], [bx, by, bh]) = two_fixtures();
    let (a, b, low, half) = (x + 1000.0, x + 1500.0, h - 600.0, h - 300.0);
    let collector = vec![[x, y, h], [x + 2000.0, y, h - 40.0]];
    let branch = vec![[bx, by, bh], [bx, by, low + 20.0], [b, y + 500.0, low]];
    let first = vec![[b, y + 500.0, low], [b, y + 500.0, half]];
    let link = vec![
        [b, y + 500.0, half],
        [a, y + 500.0, half - 10.0],
        [a, y, half - 20.0],
    ];
    let second = vec![[a, y, half - 20.0], [a, y, h - 20.0]];
    every_drawing(
        &[collector, branch, first, link, second],
        &[2, 4],
        |case, t, ids| {
            let up = counter_slopes(t);
            assert!(
                up.contains(&ids[2]) && up.contains(&ids[4]),
                "{case} : {up:?}"
            );
        },
    );
}

/// #516 : une montée raide suivie d'une pente douce qui remonte, puis peut-être d'une autre montée
/// raide, jusqu'à un collecteur bien posé : chaque tronçon qui remonte est signalé.
#[test]
fn montee_raide_puis_douce() {
    let ([x, y, h], [bx, by, bh]) = two_fixtures();
    let (a, b, low) = (x + 1000.0, x + 1500.0, h - 600.0);
    let collector = vec![[x, y, h], [x + 2000.0, y, h - 40.0]];
    let branch = vec![[bx, by, bh], [bx, by, low + 20.0], [b, y + 500.0, low]];
    let first = vec![[b, y + 500.0, low], [b, y + 500.0, low + 200.0]];
    let joined = h - 20.0;
    let direct = vec![vec![[b, y + 500.0, low + 200.0], [a, y, joined]]];
    let steps = vec![
        vec![[b, y + 500.0, low + 200.0], [a, y, low + 220.0]],
        vec![[a, y, low + 220.0], [a, y, joined]],
    ];
    for rising in [direct, steps] {
        let mut pipes = vec![collector.clone(), branch.clone(), first.clone()];
        pipes.extend(rising);
        let turning: &[usize] = if pipes.len() > 4 { &[2, 3] } else { &[0, 2, 3] };
        every_drawing(&pipes, turning, |case, t, ids| {
            let up = counter_slopes(t);
            assert!(
                up.len() == ids.len() - 2 && ids[2..].iter().all(|id| up.contains(id)),
                "{pipes:?}, {case} : {up:?}, {ids:?}"
            );
        });
    }
}
