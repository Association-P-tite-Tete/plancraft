//! Tests de la story S08.4 : contrôle de l'installation électrique (tableau « Vérification »).
//! Les règles du pack France (S18.5) sont non vérifiées : chaque rapport porte `rule_unverified`.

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
    fn new() -> Self {
        Self::country("FR")
    }
    fn country(country: &str) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": country}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        Self { reg, ws, doc, l0 }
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
    fn date(&mut self, d: &str) {
        self.run("project.regulatory.set", json!({"reference_date": d}));
    }
    /// Pièce intérieure `w` × `h` mm à partir de (`x0`, 0), d'usage `usage` (vide : sans usage) ;
    /// rend son id.
    fn room(&mut self, x0: f64, w: f64, h: f64, usage: &str) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[x0 - 100.0, -100], [x0 + w + 100.0, -100], [x0 + w + 100.0, h + 100.0], [x0 - 100.0, h + 100.0]], "closed": true, "thickness": 200}),
        );
        let rooms = self.run("room.list", json!({}))["rooms"].clone();
        let id = rooms[0]["room_id"].clone();
        if !usage.is_empty() {
            self.run("room.update", json!({"room_id": id, "usage": usage}));
        }
        id
    }
    fn place(&mut self, kind: &str, point: [f64; 2]) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "elec.place",
            json!({"level_id": l0, "kind": kind, "point": point}),
        )["device_id"]
            .clone()
    }
    fn place_n(
        &mut self,
        kind: &str,
        point: [f64; 2],
        quantity: u32,
        height: Option<f64>,
    ) -> Value {
        let id = self.place(kind, point);
        let mut u = json!({"device_id": id, "quantity": quantity});
        if let Some(h) = height {
            u["height"] = h.into();
        }
        self.run("elec.update", u);
        id
    }
    fn check(&mut self) -> Value {
        self.run("elec.check", json!({}))
    }
}

fn find<'a>(c: &'a Value, key: &str) -> Vec<&'a Value> {
    c["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["key"] == key)
        .collect()
}

/// Rend `(trouvé, exigé)` du premier écart `key`, ou `None`.
fn gap(c: &Value, key: &str) -> Option<(f64, f64)> {
    find(c, key).first().map(|f| {
        (
            f["found"].as_f64().unwrap(),
            f["required"].as_f64().unwrap(),
        )
    })
}

impl T {
    fn panel(&mut self) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "elec.panel.create",
            json!({"level_id": l0, "point": [600, 600]}),
        )["panel_id"]
            .clone()
    }
    fn circuit(&mut self, panel: &Value, usage: &str, extra: Value, devices: &[Value]) -> Value {
        let mut input = json!({"panel_id": panel, "usage": usage});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        let id = self.run("elec.circuit.create", input)["circuit_id"].clone();
        if !devices.is_empty() {
            self.run(
                "elec.circuit.assign",
                json!({"circuit_id": id, "device_ids": devices}),
            );
        }
        id
    }
    fn rcd(&mut self, panel: &Value, kind: &str) -> Value {
        self.run(
            "elec.panel.add_device",
            json!({"panel_id": panel, "kind": "rcd", "rcd_type": kind, "sensitivity_ma": 30}),
        )["equipment_id"]
            .clone()
    }
}

/// REQ-01, REQ-02, REQ-06 : chambre avec 2 prises → écart trouvé 2, exigé 3, avec la règle.
#[test]
fn req01_req02_req06_chambre() {
    let mut t = T::new();
    let room = t.room(0.0, 3000.0, 3000.0, "bedroom");
    t.place("socket", [1000.0, 1500.0]);
    t.place("socket", [2000.0, 1500.0]);
    t.place("ceiling_light", [1500.0, 1500.0]);
    t.place("switch", [1500.0, 1000.0]);
    let c = t.check();
    let f = find(&c, "sockets");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0]["rule_id"], "fr.electrical.rooms");
    assert_eq!(f[0]["room_id"], room);
    assert_eq!(f[0]["object_ids"], json!([room]));
    assert_eq!(gap(&c, "sockets"), Some((2.0, 3.0)));
    assert_eq!(f[0]["severity"], "error");
    assert_eq!(f[0]["message_key"], "elec-check-finding-sockets");
    assert!(find(&c, "lights").is_empty());
    assert!(find(&c, "controls").is_empty());
    t.place("socket", [1500.0, 2000.0]);
    assert!(find(&t.check(), "sockets").is_empty());
}

/// Rien de dessiné : un seul conseil, pas un écart par pièce.
#[test]
fn rien_de_dessine() {
    let mut t = T::new();
    assert_eq!(t.check()["findings"], json!([]), "aucune pièce");
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let c = t.check();
    let all = c["findings"].as_array().unwrap();
    assert_eq!(all.len(), 1, "{c}");
    assert_eq!(all[0]["key"], "not_drawn");
    assert_eq!(all[0]["severity"], "advice");
}

/// REQ-02 : pièce sans point lumineux ni commande ; cuisine avec prises du plan de travail.
#[test]
fn req02_points_lumineux_et_cuisine() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "kitchen");
    for i in 0..4 {
        t.place("socket", [800.0 + 400.0 * i as f64, 1500.0]);
    }
    let c = t.check();
    assert_eq!(gap(&c, "lights"), Some((0.0, 1.0)));
    assert_eq!(gap(&c, "controls"), Some((0.0, 1.0)));
    // Le type de local et les accès sont à vérifier : avertissement.
    assert_eq!(find(&c, "lights")[0]["severity"], "warning");
    assert_eq!(gap(&c, "sockets"), Some((4.0, 6.0)));
    assert_eq!(gap(&c, "worktop_sockets"), Some((0.0, 4.0)));
    // Une prise de hotte n'est pas une prise du plan de travail.
    t.place_n("socket", [1000.0, 2200.0], 4, Some(1900.0));
    assert_eq!(gap(&t.check(), "worktop_sockets"), Some((0.0, 4.0)));
    t.place_n("socket", [1400.0, 2200.0], 4, Some(1100.0));
    let c = t.check();
    assert!(find(&c, "worktop_sockets").is_empty());
    assert!(find(&c, "sockets").is_empty());
}

/// Petite cuisine (4 m² inclus) : 3 prises, aucune exigée au-dessus du plan de travail.
#[test]
fn petite_cuisine() {
    for (w, sockets, worktop) in [(2000.0, 3.0, false), (2100.0, 6.0, true)] {
        let mut t = T::new();
        t.room(0.0, w, 2000.0, "kitchen");
        t.place("ceiling_light", [1000.0, 1000.0]);
        let c = t.check();
        assert_eq!(gap(&c, "sockets"), Some((0.0, sockets)), "{w}");
        assert_eq!(!find(&c, "worktop_sockets").is_empty(), worktop, "{w}");
    }
}

/// Salle d'eau et autres pièces : une prise, à vérifier ; WC et petites pièces : aucune ; la salle
/// d'eau n'a pas de minimum avant A5.
#[test]
fn autres_pieces() {
    for (usage, w, date, required, severity) in [
        ("shower_room", 3000.0, "2026-01-01", Some(1.0), "warning"),
        ("shower_room", 3000.0, "2014-01-01", None, ""),
        ("hallway", 3000.0, "2026-01-01", Some(1.0), "warning"),
        ("hallway", 2000.0, "2026-01-01", None, ""),
        ("wc", 3000.0, "2026-01-01", None, ""),
        ("office", 3000.0, "2026-01-01", Some(1.0), "warning"),
    ] {
        let mut t = T::new();
        t.date(date);
        t.room(0.0, w, 2000.0, usage);
        t.place("ceiling_light", [1000.0, 1000.0]);
        let c = t.check();
        assert_eq!(
            gap(&c, "sockets").map(|g| g.1),
            required,
            "{usage} {w} {date}"
        );
        if required.is_some() {
            assert_eq!(find(&c, "sockets")[0]["severity"], severity);
        }
    }
}

/// Interrupteur posé dehors et lié au point lumineux de la pièce : la pièce a sa commande.
#[test]
fn commande_hors_de_la_piece() {
    let mut t = T::new();
    t.room(0.0, 2000.0, 1500.0, "wc");
    let light = t.place("ceiling_light", [1000.0, 750.0]);
    let switch = t.place("switch", [3000.0, -2000.0]);
    assert_eq!(gap(&t.check(), "controls"), Some((0.0, 1.0)));
    t.run(
        "elec.link",
        json!({"control_id": switch, "target_ids": [light]}),
    );
    assert!(find(&t.check(), "controls").is_empty());
}

/// Séjour ouvert sur cuisine : 8 m² retirés du séjour, prises de la cuisine ajoutées.
#[test]
fn sejour_ouvert_sur_cuisine() {
    let mut t = T::new();
    t.room(0.0, 8000.0, 4000.0, "living");
    t.place("ceiling_light", [1000.0, 1000.0]);
    assert_eq!(gap(&t.check(), "sockets"), Some((0.0, 7.0)));
    let l0 = t.l0.clone();
    t.run(
        "kitchen.cabinet.place",
        json!({"level_id": l0, "kind": "base", "point": [7000, 2000], "width_mm": 600}),
    );
    let c = t.check();
    // 32 - 8 = 24 m² → 6, plus les 6 de la cuisine.
    assert_eq!(gap(&c, "sockets"), Some((0.0, 12.0)));
    assert_eq!(gap(&c, "worktop_sockets"), Some((0.0, 4.0)));
    assert_eq!(find(&c, "sockets")[0]["severity"], "warning");
}

/// REQ-03 : plaque de cuisson sans circuit dédié → écart ; sur son circuit de cuisson → aucun.
#[test]
fn req03_circuit_specialise() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "kitchen");
    let hob = t.place("hob", [1500.0, 1500.0]);
    let c = t.check();
    let f = find(&c, "dedicated_circuit");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0]["device_id"], hob);
    assert_eq!(f[0]["rule_id"], "fr.electrical.dedicated");
    // Aucun tableau : les minimums du logement attendent.
    assert!(find(&c, "cooking_circuits").is_empty());
    let panel = t.panel();
    assert_eq!(gap(&t.check(), "cooking_circuits"), Some((0.0, 1.0)));
    let cooking = t.circuit(&panel, "cooking", json!({}), &[hob]);
    let c = t.check();
    assert!(find(&c, "dedicated_circuit").is_empty());
    assert!(find(&c, "cooking_circuits").is_empty());
    assert_eq!(gap(&c, "appliance_circuits"), Some((0.0, 3.0)));
    // Une prise de plus sur le circuit de cuisson : la plaque n'y est plus seule.
    let socket = t.place("socket", [1000.0, 1500.0]);
    t.run(
        "elec.circuit.assign",
        json!({"circuit_id": cooking, "device_ids": [socket]}),
    );
    assert_eq!(find(&t.check(), "dedicated_circuit").len(), 1);
}

/// Borne de recharge : circuit propre dans la série 2024 seulement, et rien sans borne.
#[test]
fn borne_de_recharge() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "garage");
    t.place("ceiling_light", [1500.0, 1500.0]);
    assert!(find(&t.check(), "dedicated_circuit").is_empty());
    t.place("ev_charger", [1000.0, 1500.0]);
    assert_eq!(find(&t.check(), "dedicated_circuit").len(), 1);
    t.date("2020-01-01");
    assert!(find(&t.check(), "dedicated_circuit").is_empty());
}

/// REQ-03 : dès A5, prises de la cuisine sur un circuit qui leur est réservé.
#[test]
fn circuit_des_prises_de_cuisine() {
    let mut t = T::new();
    t.room(0.0, 4000.0, 3000.0, "kitchen");
    let sockets: Vec<Value> = (0..7)
        .map(|i| t.place("socket", [600.0 + 400.0 * i as f64, 1500.0]))
        .collect();
    // Rien de rattaché : les circuits ne sont pas encore faits.
    assert!(find(&t.check(), "kitchen_circuit").is_empty());
    let panel = t.panel();
    t.circuit(&panel, "sockets", json!({}), &sockets);
    assert_eq!(gap(&t.check(), "kitchen_circuit"), Some((0.0, 6.0)));
    let own = t.circuit(&panel, "worktop_sockets", json!({}), &sockets[..6]);
    // La septième prise peut rester sur l'autre circuit.
    assert!(find(&t.check(), "kitchen_circuit").is_empty());
    // Une prise d'une autre pièce : le circuit n'est plus réservé à la cuisine.
    let other = t.place("socket", [9000.0, 1500.0]);
    t.run(
        "elec.circuit.assign",
        json!({"circuit_id": own, "device_ids": [other]}),
    );
    assert_eq!(gap(&t.check(), "kitchen_circuit"), Some((0.0, 6.0)));
    t.date("2014-01-01");
    assert!(find(&t.check(), "kitchen_circuit").is_empty());
}

/// REQ-04 : circuit de 10 prises (période A5 : 8 au plus) → écart ; calibre trop fort, section
/// trop faible.
#[test]
fn req04_points_par_circuit_section_et_calibre() {
    let mut t = T::new();
    t.date("2023-05-01");
    t.room(0.0, 6000.0, 3000.0, "office");
    let ids: Vec<Value> = (0..10)
        .map(|i| t.place("socket", [700.0 + 500.0 * i as f64, 1500.0]))
        .collect();
    let panel = t.panel();
    let circuit = t.circuit(&panel, "sockets", json!({"breaker_a": 32}), &ids);
    let c = t.check();
    let f = find(&c, "points_per_circuit");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0]["circuit_id"], circuit);
    assert_eq!(f[0]["name"], "C1");
    assert_eq!(f[0]["object_ids"], json!(ids));
    assert_eq!(gap(&c, "points_per_circuit"), Some((10.0, 8.0)));
    assert_eq!(f[0]["rule_id"], "fr.electrical.circuits");
    assert_eq!(gap(&c, "breaker"), Some((32.0, 20.0)));
    assert!(find(&c, "section").is_empty());
    t.circuit(&panel, "cooking", json!({"section_mm2": 2.5}), &[]);
    assert_eq!(gap(&t.check(), "section"), Some((2.5, 6.0)));
    // 2024 : 12 prises au plus.
    t.date("2026-01-01");
    assert!(find(&t.check(), "points_per_circuit").is_empty());
}

/// REQ-04 : différentiels (nombre, circuits par différentiel, type) et circuits d'éclairage.
#[test]
fn req04_differentiels_et_eclairage() {
    let mut t = T::new();
    t.room(0.0, 6000.0, 3000.0, "living");
    let panel = t.panel();
    let c = t.check();
    assert_eq!(gap(&c, "rcd_count"), Some((0.0, 2.0)));
    // Une seule pièce principale en 2024 : un circuit d'éclairage suffit.
    assert_eq!(gap(&c, "lighting_circuits"), Some((0.0, 1.0)));
    let ac = t.rcd(&panel, "AC");
    let a = t.rcd(&panel, "A");
    // Protection de tête à 500 mA : ne compte pas.
    t.run(
        "elec.panel.add_device",
        json!({"panel_id": panel, "kind": "rcd", "sensitivity_ma": 500}),
    );
    assert!(find(&t.check(), "rcd_count").is_empty());
    let cooking = t.circuit(&panel, "cooking", json!({"rcd_id": ac}), &[]);
    let c = t.check();
    assert_eq!(find(&c, "rcd_type")[0]["circuit_id"], cooking);
    assert_eq!(find(&c, "rcd_type")[0]["severity"], "warning");
    t.run(
        "elec.circuit.update",
        json!({"circuit_id": cooking, "rcd_id": a}),
    );
    assert!(find(&t.check(), "rcd_type").is_empty());
    for _ in 0..8 {
        t.circuit(&panel, "sockets", json!({"rcd_id": a}), &[]);
    }
    assert_eq!(gap(&t.check(), "circuits_per_rcd"), Some((9.0, 8.0)));
    // Avant A5 : pas de limite de circuits par différentiel.
    t.date("2014-01-01");
    let c = t.check();
    assert!(find(&c, "circuits_per_rcd").is_empty());
    // Période A5 : deux circuits d'éclairage, critère à contrôler.
    t.date("2020-01-01");
    let c = t.check();
    assert_eq!(gap(&c, "lighting_circuits"), Some((0.0, 2.0)));
    assert_eq!(find(&c, "lighting_circuits")[0]["severity"], "warning");
}

/// Barème de surface d'avant A5 : 2, 3 puis 4 différentiels.
#[test]
fn differentiels_selon_la_surface_avant_a5() {
    for (w, min) in [(3500.0, 2.0), (5000.0, 3.0), (11000.0, 4.0)] {
        let mut t = T::new();
        t.date("2014-01-01");
        t.room(0.0, w, 10000.0, "living");
        t.panel();
        assert_eq!(gap(&t.check(), "rcd_count"), Some((0.0, min)), "{w}");
    }
}

/// Immeuble : les minimums se comptent par logement, pas sur le projet entier.
#[test]
fn un_controle_par_logement() {
    let mut t = T::new();
    let mut panels = Vec::new();
    let l0 = t.l0.clone();
    for (i, x0) in [0.0, 10000.0].into_iter().enumerate() {
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[x0 - 100.0, -100], [x0 + 4100.0, -100], [x0 + 4100.0, 4100], [x0 - 100.0, 4100]], "closed": true, "thickness": 200}),
        );
        let rooms = t.run("room.list", json!({}))["rooms"].clone();
        let id = rooms
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] != "Fait")
            .map(|r| r["room_id"].clone())
            .unwrap();
        t.run(
            "room.update",
            json!({"room_id": id, "usage": "living", "name": "Fait"}),
        );
        let lot = t.run(
            "lot.create",
            json!({"number": format!("{}", i + 1), "name": format!("Appartement {}", i + 1), "kind": "dwelling"}),
        )["lot_id"]
            .clone();
        t.run("lot.assign_rooms", json!({"lot_id": lot, "room_ids": [id]}));
        // Tableau sur la face du mur : il appartient quand même au logement.
        panels.push(
            t.run(
                "elec.panel.create",
                json!({"level_id": l0, "point": [x0, 2000]}),
            )["panel_id"]
                .clone(),
        );
    }
    t.rcd(&panels[0], "A");
    t.rcd(&panels[0], "AC");
    let c = t.check();
    let f = find(&c, "rcd_count");
    assert_eq!(f.len(), 1, "{c}");
    assert_eq!(f[0]["name"], "Appartement 2");
    assert_eq!(f[0]["panel_id"], panels[1]);
    assert!(f[0]["lot_id"].is_string());
}

/// REQ-05 : la date de référence choisit l'édition ; sans date, le rapport le dit.
#[test]
fn req05_edition_selon_la_date() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let c = t.check();
    let e2026 = c["edition"].clone();
    assert!(e2026.as_str().unwrap().contains("2024"));
    let undetermined = |c: &Value| {
        c["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "edition_to_determine")
    };
    assert!(undetermined(&c));
    t.date("2023-05-01");
    let c = t.check();
    assert!(c["edition"].as_str().unwrap().contains("A5"));
    assert_eq!(c["date"], "2023-05-01");
    assert!(!undetermined(&c));
}

/// REQ-07 : chaque clé a son message, en français et en anglais.
#[test]
fn req07_messages_traduits() {
    for key in [
        "not_drawn",
        "usage_undefined",
        "panel_not_drawn",
        "unassigned_points",
        "shutter_points",
        "shutter_points_max",
        "sockets",
        "worktop_sockets",
        "lights",
        "controls",
        "dedicated_circuit",
        "cooking_circuits",
        "appliance_circuits",
        "kitchen_circuit",
        "points_per_circuit",
        "section",
        "breaker",
        "rcd_count",
        "circuits_per_rcd",
        "rcd_type",
        "lighting_circuits",
    ] {
        let id = format!("elec-check-finding-{}", key.replace('_', "-"));
        for lang in ["fr", "en"] {
            assert!(plancraft_i18n::has_key(lang, &id), "{lang} : {id}");
        }
    }
}

/// REQ-08 : règles non vérifiées signalées ; pays sans règle électrique signalé.
#[test]
fn req08_regle_non_verifiee() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let c = t.check();
    let ids = json!([
        "fr.electrical.rooms",
        "fr.electrical.dedicated",
        "fr.electrical.circuits",
        "fr.electrical.installation"
    ]);
    let codes = |c: &Value, code: &str| -> Vec<Value> {
        c["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["code"] == code)
            .map(|w| w["rule_id"].clone())
            .collect()
    };
    assert_eq!(json!(codes(&c, "rule_unverified")), ids);
    assert_eq!(c["rule_ids"], ids);

    // Pays sans règle électrique : chaque règle absente est nommée, aucun écart inventé.
    let mut t = T::country("DE");
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    t.place("socket", [1000.0, 1500.0]);
    let c = t.check();
    assert_eq!(codes(&c, "rule_missing_for_country").len(), 4, "{c}");
    assert!(codes(&c, "rule_unverified").is_empty());
    assert_eq!(c["rule_ids"], json!([]));
    assert_eq!(c["findings"], json!([]));
    assert_eq!(c["edition"], "");
}

/// REQ-09 : séjour avec 2 blocs doubles et 1 bloc triple → dès A5 : 7 prises ; avant : 4 prises.
#[test]
fn req09_decompte_des_blocs() {
    let mut t = T::new();
    // Séjour de 6 × 5 = 30 m² : 7 exigées dès A5 ; 8 avant.
    t.room(0.0, 6000.0, 5000.0, "living");
    t.place_n("socket", [1000.0, 2500.0], 2, None);
    t.place_n("socket", [3000.0, 2500.0], 2, None);
    t.place_n("socket", [5000.0, 2500.0], 3, None);
    let c = t.check();
    assert!(find(&c, "sockets").is_empty(), "{c}");
    t.date("2014-05-01");
    let c = t.check();
    assert_eq!(gap(&c, "sockets"), Some((4.0, 8.0)));
    assert_eq!(find(&c, "sockets")[0]["severity"], "warning");
}

/// Séjour dès A5 : arrondi supérieur de S/4, minimum 5, jusqu'à 28 m² inclus ; au moins 7 au-delà.
#[test]
fn paliers_du_sejour() {
    for (w, required) in [
        (4000.0, 5.0),
        (5000.0, 5.0),
        (5250.0, 6.0),
        (6000.0, 6.0),
        (7000.0, 7.0),
        (12000.0, 7.0),
    ] {
        let mut t = T::new();
        t.room(0.0, w, 4000.0, "living");
        t.place("ceiling_light", [1000.0, 1000.0]);
        assert_eq!(gap(&t.check(), "sockets"), Some((0.0, required)), "{w}");
    }
}

/// `checks.run` (panneau Conformité) reprend les écarts avec leurs valeurs et leur pièce.
#[test]
fn repris_par_checks_run() {
    let mut t = T::new();
    let room = t.room(0.0, 3000.0, 3000.0, "bedroom");
    t.place("socket", [1000.0, 1500.0]);
    let out = t.run("checks.run", json!({"sources": ["elec.check"]}));
    let f = out["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["message_key"] == "elec-check-finding-sockets")
        .unwrap()
        .clone();
    assert_eq!(
        (f["value"].clone(), f["limit"].clone()),
        (json!(1.0), json!(3.0))
    );
    assert!(f["params"]["name"].as_str().is_some_and(|n| !n.is_empty()));
    assert_eq!(f["object_ids"], json!([room]));
    assert_eq!(f["rule_status"], "unverified");
    let l0 = t.l0.clone();
    assert_eq!(f["level_id"], l0);
    t.run("selection.set", json!({"object_ids": f["object_ids"]}));
}

/// Niveau inconnu refusé ; lecture seule.
#[test]
fn niveau_inconnu_et_lecture_seule() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let e = t
        .exec(
            "elec.check",
            json!({"level_id": "01900000-0000-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let before = t.ws.docs[&t.doc].project.clone();
    let l0 = t.l0.clone();
    t.run("elec.check", json!({"level_id": l0}));
    assert_eq!(t.ws.docs[&t.doc].project, before);
}

/// Un toit ou un vide dessiné comme un niveau n'est pas une pièce à équiper.
#[test]
fn espace_sans_hauteur() {
    let mut t = T::new();
    t.room(0.0, 3500.0, 3000.0, "bedroom");
    t.place("socket", [1000.0, 0.0]);
    assert!(gap(&t.check(), "sockets").is_some());
    let l0 = t.l0.clone();
    t.run(
        "level.update",
        json!({"level_id": l0, "storey_height": 500}),
    );
    let c = t.check();
    let on_room = |f: &&Value| f["room_id"].is_string();
    let left = c["findings"].as_array().unwrap().iter().filter(on_room);
    assert_eq!(left.count(), 0, "{c}");
}

impl T {
    /// Double les quatre murs de la pièce, côté pièce.
    fn line_walls(&mut self) {
        let walls: Vec<Value> = self.ws.docs[&self.doc].project.levels[0]
            .walls
            .iter()
            .map(|w| json!(w.id))
            .collect();
        for w in walls {
            self.run(
                "lining.create",
                json!({"wall_id": w, "side": "left", "mode": "glued", "insulation": 100, "board": 12.5}),
            );
        }
    }
}

/// Mur doublé : la pièce commence devant le doublage. Une prise posée avant ou après lui compte.
#[test]
fn murs_doubles() {
    for after in [false, true] {
        let mut t = T::new();
        t.room(0.0, 3500.0, 3000.0, "bedroom");
        if after {
            t.line_walls();
        }
        let depth = if after { 112.5 } else { 0.0 };
        let id = t.place("socket", [1000.0, depth]);
        t.place("socket", [2000.0, 3000.0 - depth]);
        t.place("socket", [depth, 1500.0]);
        if !after {
            t.line_walls();
        }
        let p = &t.ws.docs[&t.doc].project;
        let area = plancraft_geom::slabs::area(&p.levels[0].rooms[0].polygon) / 1e6;
        assert!(area < 9.2, "doublage hors de la pièce : {area}");
        let d = p.levels[0]
            .electrical_devices
            .iter()
            .find(|d| json!(d.id) == id);
        assert!(d.unwrap().wall.is_some(), "prise accrochée");
        let c = t.check();
        assert!(find(&c, "sockets").is_empty(), "posée après : {after}, {c}");
    }
}

/// Pièce sans usage : un conseil le dit, le minimum commun reste contrôlé.
#[test]
fn piece_sans_usage() {
    let mut t = T::new();
    let room = t.room(0.0, 6000.0, 5000.0, "");
    t.place("socket", [1000.0, 1500.0]);
    let c = t.check();
    let f = find(&c, "usage_undefined");
    assert_eq!(f.len(), 1, "{c}");
    assert_eq!(f[0]["severity"], "advice");
    assert_eq!(f[0]["object_ids"], json!([room]));
    assert!(find(&c, "sockets").is_empty());
    t.run("room.update", json!({"room_id": room, "usage": "living"}));
    let c = t.check();
    assert!(find(&c, "usage_undefined").is_empty());
    assert_eq!(gap(&c, "sockets"), Some((1.0, 7.0)));
}

/// Sans tableau, puis avec des points sur aucun circuit : un conseil dit ce qui n'est pas contrôlé.
#[test]
fn tableau_ou_circuits_absents() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let a = t.place("socket", [1000.0, 1500.0]);
    let b = t.place("socket", [2000.0, 1500.0]);
    t.place("switch", [1500.0, 1000.0]);
    let c = t.check();
    assert_eq!(find(&c, "panel_not_drawn").len(), 1, "{c}");
    assert_eq!(find(&c, "panel_not_drawn")[0]["name"], "Maison");
    assert_eq!(find(&c, "panel_not_drawn")[0]["severity"], "advice");
    assert!(find(&c, "unassigned_points").is_empty());
    let panel = t.panel();
    let circuit = t.circuit(&panel, "sockets", json!({}), std::slice::from_ref(&a));
    let c = t.check();
    assert!(find(&c, "panel_not_drawn").is_empty());
    assert_eq!(gap(&c, "unassigned_points"), Some((1.0, 2.0)));
    assert_eq!(find(&c, "unassigned_points")[0]["object_ids"], json!([b]));
    t.run(
        "elec.circuit.assign",
        json!({"circuit_id": circuit, "device_ids": [b]}),
    );
    assert!(find(&t.check(), "unassigned_points").is_empty());
}

/// #577 : un conseil quand le compte des volets d'un circuit n'est pas sûr, plus rien une fois les
/// commandes reliées.
#[test]
fn compte_de_volets_incertain() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let a = t.place("shutter_control", [1000.0, 1500.0]);
    let b = t.place("shutter_control", [2000.0, 1500.0]);
    let motor = t.place("cable_outlet", [1500.0, 1000.0]);
    let panel = t.panel();
    t.circuit(
        &panel,
        "shutters",
        json!({"section_mm2": 1.5, "breaker_a": 16}),
        &[a.clone(), b.clone(), motor.clone()],
    );
    let c = t.check();
    let f = find(&c, "shutter_points");
    assert_eq!(f.len(), 1, "{c}");
    assert_eq!(f[0]["severity"], "advice");
    assert_eq!(f[0]["found"], 2.0);
    for control in [&a, &b] {
        t.run(
            "elec.link",
            json!({"control_id": control, "target_ids": [motor]}),
        );
    }
    let c = t.check();
    assert!(find(&c, "shutter_points").is_empty(), "{c}");
}

/// Cuisine ouverte : ses prises aussi vont sur un circuit réservé, à vérifier.
#[test]
fn circuit_des_prises_de_cuisine_ouverte() {
    let mut t = T::new();
    t.room(0.0, 8000.0, 4000.0, "living");
    let l0 = t.l0.clone();
    t.run(
        "kitchen.cabinet.place",
        json!({"level_id": l0, "kind": "base", "point": [7000, 2000], "width_mm": 600}),
    );
    let living = t.place_n("socket", [1000.0, 1500.0], 6, None);
    let worktop = t.place_n("socket", [6500.0, 1500.0], 6, Some(1100.0));
    let panel = t.panel();
    t.circuit(&panel, "sockets", json!({}), &[living, worktop.clone()]);
    let c = t.check();
    assert_eq!(gap(&c, "kitchen_circuit"), Some((0.0, 6.0)));
    let found = find(&c, "kitchen_circuit")[0]["found"].as_f64().unwrap();
    assert!(found.is_sign_positive(), "affiché « -0 »");
    assert_eq!(find(&c, "kitchen_circuit")[0]["severity"], "warning");
    t.run("elec.circuit.unassign", json!({"device_ids": [worktop]}));
    t.circuit(&panel, "worktop_sockets", json!({}), &[worktop]);
    assert!(find(&t.check(), "kitchen_circuit").is_empty());
}

/// Prises en 0,75 mm² : sous la plus petite section admise.
#[test]
fn prises_en_section_trop_petite() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let panel = t.panel();
    let extra = |s: f64| json!({"section_mm2": s, "breaker_a": 16});
    t.circuit(&panel, "sockets", extra(1.5), &[]);
    assert!(find(&t.check(), "section").is_empty());
    t.circuit(&panel, "sockets", extra(0.75), &[]);
    assert_eq!(gap(&t.check(), "section"), Some((0.75, 1.5)));
}

/// Prise 32 A : point de cuisson dans une cuisine, rien d'exigé ailleurs.
#[test]
fn prise_32_a() {
    for (usage, expected) in [("kitchen", 1), ("garage", 0)] {
        let mut t = T::new();
        t.room(0.0, 3000.0, 3000.0, usage);
        let id = t.place("socket32a", [1500.0, 1500.0]);
        assert_eq!(
            find(&t.check(), "dedicated_circuit").len(),
            expected,
            "{usage}"
        );
        let panel = t.panel();
        t.circuit(&panel, "cooking", json!({}), &[id]);
        assert!(find(&t.check(), "dedicated_circuit").is_empty());
    }
}

/// Salle à manger séparée : la formule du séjour y est à vérifier.
#[test]
fn salle_a_manger() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 2000.0, "dining");
    t.place("ceiling_light", [1000.0, 1000.0]);
    let c = t.check();
    assert_eq!(gap(&c, "sockets"), Some((0.0, 5.0)));
    assert_eq!(find(&c, "sockets")[0]["severity"], "warning");
}

/// `checks.run` dit que les règles ne sont pas vérifiées et que l'édition est supposée, même sans
/// écart ; rien de dessiné : rien à dire.
#[test]
fn reserves_reprises_par_checks_run() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let mine = |t: &mut T| -> Vec<Value> {
        t.run("checks.run", json!({}))["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["source"] == "elec.check")
            .cloned()
            .collect()
    };
    assert!(mine(&mut t).is_empty());
    t.place("socket", [1000.0, 1500.0]);
    let w = mine(&mut t);
    let codes: Vec<&str> = w.iter().map(|w| w["code"].as_str().unwrap()).collect();
    assert_eq!(codes, ["rule_unverified", "edition_to_determine"]);
    assert_eq!(w[0]["rule_ids"].as_array().unwrap().len(), 4);
    assert!(w[1]["edition"].as_str().unwrap().contains("2024"));
    for code in [
        "rule-unverified",
        "edition-to-determine",
        "rule-missing-for-country",
    ] {
        for lang in ["fr", "en"] {
            assert!(plancraft_i18n::has_key(
                lang,
                &format!("checks-elec-{code}")
            ));
        }
    }
    t.date("2026-01-01");
    assert_eq!(mine(&mut t).len(), 1);
}
