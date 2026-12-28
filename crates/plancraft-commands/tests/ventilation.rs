//! Tests de la story S19.2 : contrôle de ventilation par pièce (tableau « Vérification »).
//!
//! Logement de référence (T3, VMC simple flux) : trois pièces principales (séjour, deux
//! chambres) avec une entrée d'air chacune, cuisine 105 m³/h, salle de bains 30, WC 15 (débits
//! de `fr.ventilation.extract_rates` pour 3 pièces principales), porte entre chambre et salle de
//! bains détalonnée. Le contrôle ne signale que les écarts introduits par chaque test.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_rules::Referential;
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
    /// Pièces par nom : living, bed1, kitchen, bed2, bath, wc.
    rooms: BTreeMap<&'static str, String>,
    /// Équipements par nom : inlet_living, inlet_bed1, inlet_bed2, vent_kitchen, vent_bath,
    /// vent_wc.
    gear: BTreeMap<&'static str, String>,
    /// Porte entre la chambre 1 et la salle de bains.
    door: String,
}

/// Rectangle intérieur 9000 × 6000 coupé en six pièces de 3000 × 3000 :
/// en bas séjour, chambre 1, cuisine ; en haut chambre 2, salle de bains, WC.
const LAYOUT: [(&str, [f64; 2], &str); 6] = [
    ("living", [1500.0, 1500.0], "living"),
    ("bed1", [4500.0, 1500.0], "bedroom"),
    ("kitchen", [7500.0, 1500.0], "kitchen"),
    ("bed2", [1500.0, 4500.0], "bedroom"),
    ("bath", [4500.0, 4500.0], "bathroom"),
    ("wc", [7500.0, 4500.0], "wc"),
];

fn inside(poly: &Value, q: [f64; 2]) -> bool {
    let pts: Vec<[f64; 2]> = poly[0]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
        .collect();
    let (x0, x1) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    let (y0, y1) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
    (x0..=x1).contains(&q[0]) && (y0..=y1).contains(&q[1])
}

impl T {
    fn new() -> Self {
        Self::with_country("FR")
    }
    fn with_country(country: &str) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Appartement", "country": country}),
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
            rooms: BTreeMap::new(),
            gear: BTreeMap::new(),
            door: String::new(),
        };
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [9100, -100], [9100, 6100], [-100, 6100]], "closed": true, "thickness": 200}),
        );
        for x in [3000, 6000] {
            t.run(
                "wall.create",
                json!({"level_id": l0, "points": [[x, -100], [x, 6100]], "thickness": 100}),
            );
        }
        let mid = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, 3000], [9100, 3000]], "thickness": 100}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned();
        let rooms = t.run("room.list", json!({}))["rooms"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(rooms.len(), 6);
        for (name, at, usage) in LAYOUT {
            let r = rooms
                .iter()
                .find(|r| inside(&r["polygon"], at))
                .unwrap_or_else(|| panic!("{name}"));
            let id = r["room_id"].as_str().unwrap().to_owned();
            t.run("room.update", json!({"room_id": id, "usage": usage}));
            t.rooms.insert(name, id);
        }
        // Entrées d'air des pièces principales, au mur extérieur le plus proche.
        for (name, at) in [
            ("inlet_living", [1500, 200]),
            ("inlet_bed1", [4500, 200]),
            ("inlet_bed2", [1500, 5800]),
        ] {
            let id = t.run(
                "hvac.place",
                json!({"type": "air_inlet", "host": {"level_id": l0, "surface": "wall"}, "position": at}),
            )["equipment_id"]
                .as_str()
                .unwrap()
                .to_owned();
            t.gear.insert(name, id);
        }
        // Bouches d'extraction au plafond.
        for (name, at, rate) in [
            ("vent_kitchen", [7500, 1500], 105),
            ("vent_bath", [4500, 4500], 30),
            ("vent_wc", [7500, 4500], 15),
        ] {
            let id = t.run(
                "hvac.place",
                json!({"type": "extract_vent", "host": {"level_id": l0}, "position": at, "props": {"airflow_m3h": rate}}),
            )["equipment_id"]
                .as_str()
                .unwrap()
                .to_owned();
            t.gear.insert(name, id);
        }
        // Porte chambre 1 / salle de bains, détalonnée de 15 mm.
        t.door = t.run(
            "door.place",
            json!({"wall_id": mid, "offset": 4000, "width": 800, "height": 2040, "kind": "swing"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let d = t.door.clone();
        t.run(
            "opening.set_air_transfer",
            json!({"opening_ids": [d], "undercut_mm": 15}),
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
    fn check(&mut self) -> Value {
        self.run("ventilation.check", json!({}))
    }
    fn findings(&mut self) -> Vec<Value> {
        self.check()["findings"].as_array().unwrap().clone()
    }
    fn room(&self, name: &str) -> String {
        self.rooms[name].clone()
    }
    fn gear(&self, name: &str) -> String {
        self.gear[name].clone()
    }
}

/// REQ-01 : logement de référence → rapport sans écart, 3 pièces principales, règles citées.
#[test]
fn req01_rapport_logement_de_reference() {
    let mut t = T::new();
    let out = t.check();
    assert_eq!(out["findings"], json!([]), "{out}");
    assert_eq!(out["dwellings"][0]["main_rooms"], 3);
    assert_eq!(
        out["rule_ids"],
        json!(["fr.ventilation.principles", "fr.ventilation.extract_rates"])
    );
}

/// REQ-02 : WC sans bouche → écart `extract_missing` sur le WC.
#[test]
fn req02_wc_sans_bouche() {
    let mut t = T::new();
    let v = t.gear("vent_wc");
    t.run("hvac.delete", json!({"equipment_id": v}));
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "extract_missing");
    assert_eq!(f[0]["room_id"], json!(t.room("wc")));
    assert_eq!(f[0]["rule_id"], "fr.ventilation.principles");
}

/// REQ-03 : chambre sans entrée d'air → écart `air_inlet_missing`.
#[test]
fn req03_chambre_sans_entree_d_air() {
    let mut t = T::new();
    let v = t.gear("inlet_bed2");
    t.run("hvac.delete", json!({"equipment_id": v}));
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "air_inlet_missing");
    assert_eq!(f[0]["room_id"], json!(t.room("bed2")));
}

/// REQ-04 : T3, cuisine à 30 m³/h → écart trouvé 30, exigé 105 (règle de S18.10) ; au seuil
/// exact, pas d'écart ; bouche sans débit → `extract_rate_unknown`.
#[test]
fn req04_debits_selon_pieces_principales() {
    let mut t = T::new();
    let v = t.gear("vent_kitchen");
    t.run(
        "hvac.update",
        json!({"equipment_id": v, "props": {"airflow_m3h": 30}}),
    );
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "extract_rate");
    assert_eq!(f[0]["found"], 30.0);
    assert_eq!(f[0]["required"], 105.0);
    assert_eq!(f[0]["rule_id"], "fr.ventilation.extract_rates");
    // Une chambre de moins : T2, cuisine exigée à 90 ; 90 passe au seuil exact.
    let bed = t.room("bed2");
    t.run("room.update", json!({"room_id": bed, "usage": "storage"}));
    t.run(
        "hvac.update",
        json!({"equipment_id": v, "props": {"airflow_m3h": 90}}),
    );
    let out = t.check();
    assert_eq!(out["dwellings"][0]["main_rooms"], 2);
    assert_eq!(out["findings"], json!([]), "{out}");
    // Salle de bains à 15 : en T2 la règle demande 15, pas d'écart ; en T3, 30.
    let b = t.gear("vent_bath");
    t.run(
        "hvac.update",
        json!({"equipment_id": b, "props": {"airflow_m3h": 15}}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());
    t.run("room.update", json!({"room_id": bed, "usage": "bedroom"}));
    let f = t.findings();
    let bath: Vec<_> = f
        .iter()
        .filter(|x| x["room_id"] == json!(t.room("bath")))
        .collect();
    assert_eq!(bath.len(), 1, "{f:?}");
    assert_eq!(bath[0]["required"], 30.0);
}

/// REQ-04 : bouche sans débit → `extract_rate_unknown` ; deux WC → débit « WC multiples »
/// (15 en T4, au lieu de 30 pour un WC unique).
#[test]
fn req04_wc_multiples_et_debit_inconnu() {
    let mut t = T::new();
    let l0 = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    let v = t.gear("vent_kitchen");
    t.run("hvac.delete", json!({"equipment_id": v}));
    t.run(
        "hvac.place",
        json!({"type": "extract_vent", "host": {"level_id": l0}, "position": [7500, 1500]}),
    );
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "extract_rate_unknown");
    assert_eq!(f[0]["found"], Value::Null);
    assert_eq!(f[0]["required"], 105.0);

    // T4 avec un seul WC : le WC à 15 m³/h est en dessous des 30 exigés (cuisine portée à 120).
    let mut t = T::new();
    let k = t.gear("vent_kitchen");
    t.run(
        "hvac.update",
        json!({"equipment_id": k, "props": {"airflow_m3h": 120}}),
    );
    let bath = t.room("bath");
    t.run("room.update", json!({"room_id": bath, "usage": "office"}));
    let b = t.gear("vent_bath");
    t.run("hvac.delete", json!({"equipment_id": b}));
    t.run(
        "hvac.place",
        json!({"type": "air_inlet", "host": {"level_id": l0, "surface": "wall"}, "position": [4500, 5800]}),
    );
    let out = t.check();
    assert_eq!(out["dwellings"][0]["main_rooms"], 4);
    let f = out["findings"].as_array().unwrap().clone();
    assert_eq!(f.len(), 1, "{out}");
    assert_eq!(f[0]["room_id"], json!(t.room("wc")));
    assert_eq!(f[0]["required"], 30.0);
    // Le séjour devient un second WC (pièce principale en moins, T3) : WC multiples, 15 suffit.
    let living = t.room("living");
    t.run("room.update", json!({"room_id": living, "usage": "wc"}));
    t.run(
        "hvac.place",
        json!({"type": "extract_vent", "host": {"level_id": l0}, "position": [1500, 1500], "props": {"airflow_m3h": 15}}),
    );
    let out = t.check();
    assert_eq!(out["dwellings"][0]["main_rooms"], 3);
    assert_eq!(out["findings"], json!([]), "{out}");
}

/// REQ-05 : porte de salle de bains sans détalonnage → écart sur la salle de bains ; une grille
/// le lève ; l'annulation rétablit l'état précédent.
#[test]
fn req05_transit_sous_les_portes() {
    let mut t = T::new();
    let d = t.door.clone();
    t.run(
        "opening.set_air_transfer",
        json!({"opening_ids": [d], "undercut_mm": 0}),
    );
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "air_transfer_missing");
    assert_eq!(f[0]["opening_id"], json!(d));
    assert_eq!(f[0]["room_id"], json!(t.room("bath")));
    t.run(
        "opening.set_air_transfer",
        json!({"opening_ids": [d], "grille": true}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());
    t.run("history.undo", json!({}));
    assert_eq!(t.findings().len(), 1);
    // Une fenêtre n'a pas de transit.
    let e = t
        .exec(
            "opening.set_air_transfer",
            json!({"opening_ids": [t.gear("vent_wc")], "grille": true}),
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_not_found");
}

/// REQ-06 : les règles du pack sont vérifiées, aucun avertissement ; les mêmes règles non vérifiées
/// → `rule_unverified` pour chacune ; sans règle de ventilation (pack « sans pays »), aucun
/// contrôle ni avertissement.
#[test]
fn req06_regle_non_verifiee() {
    let mut t = T::new();
    assert_eq!(t.check()["warnings"], json!([]));
    let mut pack: Value =
        serde_json::from_str(include_str!("../../../data/rules/fr/ventilation.json")).unwrap();
    for rule in pack["rules"].as_array_mut().unwrap() {
        for v in rule["versions"].as_array_mut().unwrap() {
            let o = v.as_object_mut().unwrap();
            o.insert("status".into(), "unverified".into());
            o.remove("verified_on");
            o.remove("verified_by");
        }
    }
    let text = pack.to_string();
    t.ws.set_referential(Referential::load(&[("fr/ventilation.json", &text)]).unwrap());
    assert_eq!(
        t.check()["warnings"],
        json!([
            {"code": "rule_unverified", "message_key": "warning-rule-unverified", "params": {"rule_id": "fr.ventilation.principles"}},
            {"code": "rule_unverified", "message_key": "warning-rule-unverified", "params": {"rule_id": "fr.ventilation.extract_rates"}}
        ])
    );
    let mut z = T::with_country("ZZ");
    let out = z.check();
    assert_eq!(out["rule_ids"], json!([]));
    assert_eq!(out["findings"], json!([]));
    assert_eq!(warned(&out, "rule_missing_for_country").len(), 2);
}

/// REQ-05 : une ouverture libre laisse passer l'air et refuse un détalonnage ; une porte vers un
/// garage reste étanche ; une porte démolie ne compte pas.
#[test]
fn req05_portes_sans_transit_a_controler() {
    let mut t = T::new();
    let wall = {
        let p = &t.ws.docs[&t.doc].project;
        let owner = p.levels[0]
            .walls
            .iter()
            .find(|w| w.openings.iter().any(|o| o.id.to_string() == t.door));
        owner.unwrap().id.to_string()
    };
    // Séjour / chambre 2 : ouverture libre.
    let free = t.run(
        "opening.free.place",
        json!({"wall_id": wall, "offset": 1000, "width": 900, "height": 2100}),
    )["opening_id"]
        .clone();
    assert_eq!(t.findings(), Vec::<Value>::new());
    let e = t
        .exec(
            "opening.set_air_transfer",
            json!({"opening_ids": [free], "grille": true}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    // Cuisine / WC : une porte pleine manque de transit ; vers un garage, elle n'en a pas besoin.
    let solid = t.run(
        "door.place",
        json!({"wall_id": wall, "offset": 7000, "width": 800, "height": 2040, "kind": "swing"}),
    )["opening_id"]
        .clone();
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["opening_id"], solid);
    let wc = t.room("wc");
    t.run("room.update", json!({"room_id": wc, "usage": "garage"}));
    assert_eq!(t.findings(), Vec::<Value>::new());
    t.run("room.update", json!({"room_id": wc, "usage": "wc"}));
    assert_eq!(t.findings().len(), 1);
    t.run(
        "phase.set",
        json!({"object_ids": [solid], "created": "existing"}),
    );
    t.run("phase.demolish", json!({"object_ids": [solid]}));
    assert_eq!(t.findings(), Vec::<Value>::new());
}

/// Logement donné par lot : seules ses pièces comptent ; lot inconnu refusé.
#[test]
fn lot_controle() {
    let mut t = T::new();
    let lot = t.run("lot.create", json!({"number": "1", "kind": "dwelling"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let rooms = vec![t.room("living"), t.room("kitchen")];
    t.run(
        "lot.assign_rooms",
        json!({"lot_id": lot, "room_ids": rooms}),
    );
    let out = t.run("ventilation.check", json!({"lot_id": lot}));
    assert_eq!(out["dwellings"][0]["main_rooms"], 1);
    // T1 : cuisine exigée à 75, la bouche à 105 passe.
    assert_eq!(out["findings"], json!([]), "{out}");
    let e = t
        .exec(
            "ventilation.check",
            json!({"lot_id": "0190f3b2-0000-7000-8000-000000000000"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "lot_not_found");
}

/// Chambre d'une extension effacée : sa pièce reste dans le modèle, ouverte, mais ne compte ni dans
/// les pièces principales, ni parmi les pièces sans entrée d'air.
#[test]
fn chambre_d_une_extension_effacee() {
    let mut t = T::new();
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    let before = t.run("ventilation.check", json!({}));
    let ext = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[9100, -100], [12000, -100], [12000, 6100], [9100, 6100]], "thickness": 200}),
    )["wall_ids"]
        .clone();
    let rooms = t.run("room.list", json!({}))["rooms"].clone();
    let room = rooms.as_array().unwrap().last().unwrap()["room_id"].clone();
    t.run("room.update", json!({"room_id": room, "usage": "bedroom"}));
    let with = t.run("ventilation.check", json!({}));
    assert_eq!(with["dwellings"][0]["main_rooms"], 4);
    t.run("edit.delete", json!({"ids": ext}));
    let rooms = t.run("room.list", json!({}))["rooms"].clone();
    assert_eq!(rooms.as_array().unwrap().len(), 7);
    let after = t.run("ventilation.check", json!({}));
    for k in ["findings", "dwellings"] {
        assert_eq!(after[k], before[k]);
    }
    assert_eq!(warned(&after, "ventilation_room_open").len(), 1);
}

fn warned<'a>(out: &'a Value, code: &str) -> Vec<&'a Value> {
    let all = out["warnings"].as_array().unwrap();
    all.iter().filter(|w| w["code"] == code).collect()
}

impl T {
    fn room_mut(&mut self, room: &str) -> &mut plancraft_model::Room {
        let id = self.room(room);
        let level = &mut self.ws.docs.get_mut(&self.doc).unwrap().project.levels[0];
        let mut rooms = level.rooms.iter_mut();
        rooms.find(|r| r.id.to_string() == id).unwrap()
    }
    fn usage(&mut self, room: &str, usage: Value) {
        if usage.is_null() {
            self.room_mut(room).usage = None;
            return;
        }
        let id = self.room(room);
        self.run("room.update", json!({"room_id": id, "usage": usage}));
    }
    fn rate(&mut self, gear: &str, rate: f64) {
        let id = self.gear(gear);
        self.run(
            "hvac.update",
            json!({"equipment_id": id, "props": {"airflow_m3h": rate}}),
        );
    }
    fn remove(&mut self, gear: &str) {
        let id = self.gear(gear);
        self.run("hvac.delete", json!({"equipment_id": id}));
    }
    fn vent(&mut self, at: [f64; 2], rate: f64) {
        let l0 = self.ws.docs[&self.doc].project.levels[0].id;
        self.run(
            "hvac.place",
            json!({"type": "extract_vent", "host": {"level_id": l0}, "position": at, "props": {"airflow_m3h": rate}}),
        );
    }
    /// Écarts, hors passages d'air des portes.
    fn gaps(&mut self) -> Vec<(String, String, f64)> {
        let names: BTreeMap<String, &str> =
            self.rooms.iter().map(|(k, v)| (v.clone(), *k)).collect();
        let text = |v: &Value| v.as_str().unwrap().to_owned();
        self.findings()
            .iter()
            .filter(|f| f["key"] != "air_transfer_missing")
            .map(|f| {
                let room = names[f["room_id"].as_str().unwrap()].to_owned();
                (room, text(&f["key"]), f["required"].as_f64().unwrap())
            })
            .collect()
    }
}

/// Ce que le contrôle ne peut pas lire est dit : pièce sans usage, cuisine introuvable, aucune
/// pièce principale, séjour sans chambre, pièce ouverte par une démolition.
#[test]
fn rien_de_controle_en_silence() {
    let mut t = T::new();
    t.usage("bed1", Value::Null);
    let out = t.check();
    let w = warned(&out, "ventilation_usage_undefined");
    assert_eq!(w.len(), 1, "{out}");
    assert_eq!(w[0]["params"]["lot"], "none");
    // L'interface remplit elle-même les textes : sans lot, aucun ne doit en parler.
    assert_eq!(w[0]["message_key"], "warning-ventilation-usage-undefined");
    for lang in ["fr", "en"] {
        let texts = plancraft_commands::i18n::messages(lang).unwrap();
        for (key, text) in texts
            .iter()
            .filter(|(k, _)| k.starts_with("warning-ventilation-"))
        {
            assert!(!text.contains("$lot") || key.ends_with("-lot"), "{key}");
        }
    }
    assert!(warned(&out, "ventilation_no_kitchen").is_empty());
    assert!(warned(&out, "ventilation_open_bedroom").is_empty());

    for r in ["living", "bed1", "bed2", "kitchen", "bath", "wc"] {
        t.usage(r, Value::Null);
    }
    let out = t.check();
    assert_eq!(out["findings"], json!([]));
    assert_eq!(warned(&out, "ventilation_no_main_room").len(), 1);
    assert_eq!(warned(&out, "ventilation_no_kitchen").len(), 1);

    let mut t = T::new();
    for r in ["bed1", "bed2", "kitchen"] {
        t.usage(r, json!("storage"));
    }
    let out = t.check();
    assert_eq!(out["dwellings"][0]["main_rooms"], 1);
    assert_eq!(warned(&out, "ventilation_no_kitchen").len(), 1);
    assert_eq!(warned(&out, "ventilation_open_bedroom").len(), 1);

    let mut t = T::new();
    let front = t.ws.docs[&t.doc].project.levels[0].walls[0].id;
    t.run(
        "phase.set",
        json!({"object_ids": [front], "created": "existing"}),
    );
    t.run("phase.demolish", json!({"object_ids": [front]}));
    let out = t.check();
    assert_eq!(out["dwellings"][0]["main_rooms"], 1);
    assert_eq!(warned(&out, "ventilation_room_open").len(), 3, "{out}");
    // Un autre lot demandé n'a que faire de ces pièces.
    let lot = t.run("lot.create", json!({"number": "1", "kind": "dwelling"}))["lot_id"].clone();
    let out = t.run("ventilation.check", json!({"lot_id": lot}));
    assert!(warned(&out, "ventilation_room_open").is_empty());
}

/// Logement d'une rangée de pièces de 3 × 3 m, dans l'ordre donné ; rend leurs identifiants.
fn row(t: &mut T, usages: &[&str]) -> Vec<String> {
    let out = t.reg.execute(
        "project.new",
        json!({"name": "Rangée", "country": "FR"}),
        &mut t.ws,
    );
    t.doc = out.unwrap().output["doc"].as_str().unwrap().to_owned();
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    let w = 3000 * usages.len() as i64;
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[-100, -100], [w + 100, -100], [w + 100, 3100], [-100, 3100]], "closed": true, "thickness": 200}),
    );
    for i in 1..usages.len() as i64 {
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[3000 * i, -100], [3000 * i, 3100]], "thickness": 100}),
        );
    }
    let rooms = t.run("room.list", json!({}))["rooms"].clone();
    let rooms = rooms.as_array().unwrap();
    assert_eq!(rooms.len(), usages.len());
    let mut ids = Vec::new();
    for (i, u) in usages.iter().enumerate() {
        let c = [3000.0 * i as f64 + 1500.0, 1500.0];
        let room = rooms.iter().find(|r| inside(&r["polygon"], c)).unwrap();
        let id = room["room_id"].as_str().unwrap().to_owned();
        t.run("room.update", json!({"room_id": id, "usage": u}));
        ids.push(id);
    }
    ids
}

fn place(t: &mut T, i: usize, kind: &str) {
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    let point = [3000.0 * i as f64 + 1500.0, 1500.0];
    t.run(
        "plumb.fixture.place",
        json!({"level_id": l0, "kind": kind, "point": point}),
    );
}

/// Débit exigé de chaque pièce, en m³/h.
fn required(t: &mut T, ids: &[String]) -> Vec<Option<f64>> {
    let out = t.run("ventilation.check", json!({}));
    let rooms = out["rooms"].as_array().unwrap();
    ids.iter()
        .map(|id| {
            let room = rooms.iter().find(|r| r["room_id"] == json!(id));
            room.and_then(|r| r["required_m3h"].as_f64())
        })
        .collect()
}

/// Les 25 cases du tableau de l'article 3 (arrêté du 24 mars 1982), recopiées ici sans lire la
/// règle ; six pièces principales suivent la ligne « 5 et plus ».
#[test]
fn article_3_toutes_les_cases() {
    // Cuisine, bains ou douches, autre salle d'eau, WC unique, WC multiples.
    let table = [
        [75.0, 15.0, 15.0, 15.0, 15.0],
        [90.0, 15.0, 15.0, 15.0, 15.0],
        [105.0, 30.0, 15.0, 15.0, 15.0],
        [120.0, 30.0, 15.0, 30.0, 15.0],
        [135.0, 30.0, 15.0, 30.0, 15.0],
        [135.0, 30.0, 15.0, 30.0, 15.0],
    ];
    let mut t = T::new();
    for (i, line) in table.iter().enumerate() {
        let mut usages = vec!["kitchen", "bathroom", "shower_room", "wc", "storage"];
        usages.extend(["bedroom"].repeat(i + 1));
        let ids = row(&mut t, &usages);
        place(&mut t, 2, "washbasin");
        let wet = |t: &mut T| required(t, &ids[..5]);
        let [kitchen, bath, other, single, multiple] = line.map(Some);
        assert_eq!(wet(&mut t), [kitchen, bath, other, single, None], "{i}");
        t.run("room.update", json!({"room_id": ids[4], "usage": "wc"}));
        let both = [kitchen, bath, other, multiple, multiple];
        assert_eq!(wet(&mut t), both, "{i}");
    }
}

/// Deux salles de bains ou de douche en T3 : 30 m³/h dans chacune, quel que soit l'ordre et le nom ;
/// à 15 dans l'une, l'écart est dit.
#[test]
fn chaque_salle_de_bains_ou_de_douche() {
    for (first, second) in [("bed1", "bath"), ("bath", "bed1")] {
        let mut t = T::new();
        // Troisième pièce principale à la place du WC.
        t.usage("wc", json!("bedroom"));
        t.remove("vent_wc");
        let l0 = t.ws.docs[&t.doc].project.levels[0].id;
        t.run(
            "hvac.place",
            json!({"type": "air_inlet", "host": {"level_id": l0, "surface": "wall"}, "position": [7500, 5800]}),
        );
        t.remove("inlet_bed1");
        t.vent([4500.0, 1500.0], 15.0);
        for usage in ["bathroom", "shower_room"] {
            t.usage(first, json!(usage));
            t.usage(second, json!("shower_room"));
            let gap = vec![("bed1".to_owned(), "extract_rate".to_owned(), 30.0)];
            assert_eq!(t.gaps(), gap);
        }
        t.vent([4500.0, 1500.0], 15.0);
        assert_eq!(t.gaps(), vec![]);
    }
}

/// Une salle d'eau avec un lavabo, sans baignoire ni douche, passe à la colonne « autre salle
/// d'eau », et le rapport le dit ; la douche posée, elle revient à 30. Un autre appareil posé en
/// premier ne baisse rien.
#[test]
fn salle_d_eau_sans_douche() {
    let mut t = T::new();
    let ids = row(
        &mut t,
        &["shower_room", "living", "bedroom", "bedroom", "kitchen"],
    );
    let bath = |t: &mut T| required(t, &ids[..1])[0];
    let told = |t: &mut T| {
        warned(
            &t.run("ventilation.check", json!({})),
            "ventilation_no_shower",
        )
        .len()
    };
    assert_eq!((bath(&mut t), told(&mut t)), (Some(30.0), 0));
    for kind in ["washing_machine", "water_heater", "wc"] {
        place(&mut t, 0, kind);
        assert_eq!((bath(&mut t), told(&mut t)), (Some(30.0), 0), "{kind}");
    }
    place(&mut t, 0, "washbasin");
    assert_eq!((bath(&mut t), told(&mut t)), (Some(15.0), 1));
    place(&mut t, 0, "shower");
    assert_eq!((bath(&mut t), told(&mut t)), (Some(30.0), 0));
    // En T2, les deux colonnes ont le même débit : rien à dire.
    t.run(
        "room.update",
        json!({"room_id": ids[3], "usage": "storage"}),
    );
    assert_eq!((bath(&mut t), told(&mut t)), (Some(15.0), 0));
}

/// Quatre pièces, un WC posé ou suspendu dans la salle de bains et un WC séparé : bains 30, WC
/// séparé 15 ; sans cuvette dans les bains, WC séparé 30.
#[test]
fn cuvette_posee_ou_suspendue_dans_la_salle_de_bains() {
    for kind in ["wc", "wall_hung_wc"] {
        let mut t = T::new();
        let mut usages = vec!["bathroom", "wc", "kitchen", "living"];
        usages.extend(["bedroom"; 3]);
        let ids = row(&mut t, &usages);
        assert_eq!(required(&mut t, &ids[..2]), [Some(30.0), Some(30.0)]);
        place(&mut t, 0, kind);
        assert_eq!(
            required(&mut t, &ids[..2]),
            [Some(30.0), Some(15.0)],
            "{kind}"
        );
    }
}

/// La cuvette compte aussi dans une buanderie ou une pièce sans usage.
#[test]
fn cuvette_dans_une_autre_piece() {
    let mut t = T::new();
    let ids = row(
        &mut t,
        &[
            "laundry", "wc", "kitchen", "living", "bedroom", "bedroom", "bedroom",
        ],
    );
    assert_eq!(required(&mut t, &ids[1..2]), [Some(30.0)]);
    place(&mut t, 0, "wc");
    assert_eq!(required(&mut t, &ids[1..2]), [Some(15.0)]);
    t.run(
        "room.update",
        json!({"room_id": ids[0], "usage": Value::Null}),
    );
    assert_eq!(required(&mut t, &ids[1..2]), [Some(15.0)]);
}

/// Deux lots, chacun avec une salle d'eau sans douche : un avertissement par lot, qui le nomme.
#[test]
fn salle_d_eau_sans_douche_par_lot() {
    let mut t = T::new();
    let home = ["shower_room", "living", "bedroom", "bedroom"];
    let ids = row(&mut t, &[home, home].concat());
    for (n, rooms) in [("1", &ids[..4]), ("2", &ids[4..])] {
        let lot = t.run("lot.create", json!({"number": n, "kind": "dwelling"}))["lot_id"].clone();
        t.run(
            "lot.assign_rooms",
            json!({"lot_id": lot, "room_ids": rooms}),
        );
    }
    place(&mut t, 0, "washbasin");
    place(&mut t, 4, "washbasin");
    let r = t.run("ventilation.check", json!({}));
    let told = warned(&r, "ventilation_no_shower");
    let lots: Vec<_> = told.iter().map(|w| w["params"]["lot"].clone()).collect();
    assert_eq!(lots, [json!("1"), json!("2")]);
    assert!(told
        .iter()
        .all(|w| w["message_key"] == "warning-ventilation-no-shower-lot"));
}

/// Deux lots de logement : chacun a ses pièces principales et ses débits ; une porte d'un lot à
/// l'autre n'a pas de transit à offrir ; une pièce oubliée hors lot est signalée.
#[test]
fn chaque_logement_a_part() {
    let mut t = T::new();
    let mut lots = Vec::new();
    for (n, rooms) in [
        ("1", vec!["living", "bed2"]),
        ("2", vec!["bed1", "kitchen", "bath", "wc"]),
    ] {
        let lot = t.run("lot.create", json!({"number": n, "kind": "dwelling"}))["lot_id"].clone();
        let ids: Vec<String> = rooms.iter().map(|r| t.room(r)).collect();
        t.run("lot.assign_rooms", json!({"lot_id": lot, "room_ids": ids}));
        lots.push(lot);
    }
    t.rate("vent_kitchen", 75.0);
    t.rate("vent_bath", 15.0);
    let out = t.check();
    assert_eq!(
        out["dwellings"],
        json!([{"lot_id": lots[0], "main_rooms": 2}, {"lot_id": lots[1], "main_rooms": 1}])
    );
    assert_eq!(out["findings"], json!([]), "{out}");
    let w = warned(&out, "ventilation_no_kitchen");
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["params"]["lot"], "1");
    assert_eq!(w[0]["message_key"], "warning-ventilation-no-kitchen-lot");
    assert!(warned(&out, "ventilation_rooms_without_lot").is_empty());

    // Le WC, resté hors lot, n'est contrôlé dans aucun logement.
    t.room_mut("wc").lot_id = None;
    let out = t.check();
    assert_eq!(warned(&out, "ventilation_rooms_without_lot").len(), 1);
}

/// Un lot de logement encore vide n'éteint pas le contrôle ; un projet sans logement le dit ; deux
/// pièces du même nom se distinguent par leur niveau.
#[test]
fn lot_vide_et_projet_sans_logement() {
    let mut t = T::new();
    t.remove("vent_wc");
    let before = t.check();
    assert_eq!(before["findings"][0]["key"], "extract_missing");
    let kind = |t: &mut T, n: &str, kind: &str| {
        t.run("lot.create", json!({"number": n, "kind": kind}))["lot_id"].clone()
    };
    let empty = kind(&mut t, "1", "dwelling");
    assert_eq!(t.check(), before);

    // Demandé, le lot vide répond pour lui seul, sans les pièces ouvertes d'ailleurs.
    let one = t.run("ventilation.check", json!({"lot_id": empty}));
    assert_eq!(
        one["dwellings"],
        json!([{"lot_id": empty, "main_rooms": 0}])
    );

    let shop = kind(&mut t, "2", "professional");
    let all: Vec<String> = t.rooms.values().cloned().collect();
    t.run("lot.assign_rooms", json!({"lot_id": shop, "room_ids": all}));
    let out = t.check();
    assert_eq!(out["dwellings"], json!([]));
    assert_eq!(warned(&out, "ventilation_no_dwelling").len(), 1);

    let mut t = T::new();
    for r in ["bed1", "bed2"] {
        t.usage(r, Value::Null);
        t.room_mut(r).name = "Chambre".into();
    }
    let level = t.ws.docs[&t.doc].project.levels[0].name.clone();
    let out = t.check();
    assert_eq!(
        warned(&out, "ventilation_usage_undefined")[0]["params"]["rooms"],
        format!("Chambre ({level}), Chambre ({level})")
    );
}

/// Logement d'une pièce : la salle de bains sans bouche passe si le WC contigu porte la sortie
/// commune, à 15 m³/h au moins ; pas si elle n'est pas contiguë, ni en T2.
#[test]
fn sortie_commune_d_un_studio() {
    let mut t = T::new();
    for r in ["bed1", "bed2"] {
        t.usage(r, json!("storage"));
    }
    t.remove("vent_bath");
    assert_eq!(t.gaps(), vec![]);
    // Les 15 m³/h comptent une fois, au WC.
    let ids = ["bath", "wc"].map(|r| t.rooms[r].clone());
    assert_eq!(required(&mut t, &ids), [None, Some(15.0)]);
    let missing = vec![("bath".to_owned(), "extract_missing".to_owned(), 1.0)];
    t.usage("bed1", json!("bedroom"));
    assert_eq!(t.gaps(), missing);
    t.usage("bed1", json!("storage"));
    t.rate("vent_wc", 10.0);
    assert!(t.gaps().contains(&missing[0]));
    // Bain dans la pièce du bas à gauche : en diagonale du WC, pas contigu.
    t.rate("vent_wc", 15.0);
    t.usage("bath", json!("living"));
    t.usage("living", json!("bathroom"));
    assert!(t
        .gaps()
        .contains(&("living".to_owned(), "extract_missing".to_owned(), 1.0)));
}

/// WC posé dans une salle d'eau : il compte pour les WC multiples (15 au lieu de 30 en T4).
#[test]
fn wc_dans_une_salle_d_eau() {
    let mut t = T::new();
    t.rate("vent_kitchen", 120.0);
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[3000, 1500], [6000, 1500]], "thickness": 50}),
    );
    let extra = t.run("room.list", json!({}))["rooms"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()["room_id"]
        .clone();
    t.run("room.update", json!({"room_id": extra, "usage": "office"}));
    let wc = |t: &mut T| t.gaps().iter().any(|g| g.0 == "wc" && g.2 == 30.0);
    t.rooms.insert("extra", extra.as_str().unwrap().to_owned());
    assert!(wc(&mut t));
    t.run(
        "plumb.fixture.place",
        json!({"level_id": l0, "kind": "wc", "point": [4500, 4500]}),
    );
    assert!(!wc(&mut t));
}
