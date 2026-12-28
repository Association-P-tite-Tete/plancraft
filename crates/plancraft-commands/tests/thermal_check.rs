//! Tests de la story S19.4 : contrôle thermique des éléments travaillés (tableau
//! « Vérification »).
//!
//! Maison de référence : rectangle intérieur 5000 × 4000 (murs de 200) coupé par une cloison, à
//! Dijon (21000, zone H1c : colonne H1). Mur type parpaing (R 0,23) + laine 120 mm + plaque 13 :
//! R des couches 3,71 avec λ laine 0,035, au-dessus du minimum de 3,2 (règle S18.11 en vigueur
//! en 2026). Les valeurs viennent des règles du pack France (S18.11).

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
    /// Murs du tour : bas (face extérieure au sud), droite, haut (au nord), gauche.
    outer: Vec<String>,
}

impl T {
    fn new() -> Self {
        Self::at(Some("21000"))
    }
    fn at(postal: Option<&str>) -> Self {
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
        let mut t = Self {
            reg,
            ws,
            doc,
            outer: Vec::new(),
        };
        let walls = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
        t.outer = walls["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap().to_owned())
            .collect();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[3000, -100], [3000, 4100]], "thickness": 100}),
        );
        if let Some(code) = postal {
            t.run(
                "project.set_info",
                json!({"site_address": {"postal_code": code, "city": "Ville"}}),
            );
        }
        let ty = t.run(
            "walltype.create",
            json!({"name": "Parpaing isolé", "layers": [
                {"material_id": "concrete_block", "thickness": 200, "function": "structure", "load_bearing": true},
                {"material_id": "mineral_wool", "thickness": 120, "function": "insulation", "load_bearing": false},
                {"material_id": "plasterboard", "thickness": 13, "function": "finish", "load_bearing": false}
            ]}),
        )["walltype_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let outer = t.outer.clone();
        t.run(
            "wall.set_type",
            json!({"wall_ids": outer, "walltype_id": ty}),
        );
        for (m, v) in [
            ("concrete_block", json!({"r_m2k_w": 0.23})),
            ("mineral_wool", json!({"lambda_w_mk": 0.035})),
            ("plasterboard", json!({"lambda_w_mk": 0.25})),
        ] {
            let mut input = v;
            input["material_id"] = json!(m);
            t.run("material.set_thermal", input);
        }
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
        self.run("thermal.check", json!({}))
    }
    fn findings(&mut self) -> Vec<Value> {
        self.check()["findings"].as_array().unwrap().clone()
    }
    /// Laine moins performante : R des couches 0,23 + 0,12 / λ + 0,052.
    fn wool(&mut self, lambda: f64) {
        self.run(
            "material.set_thermal",
            json!({"material_id": "mineral_wool", "lambda_w_mk": lambda}),
        );
    }
    fn window(&mut self, wall: usize, extra: Value) -> String {
        let w = self.outer[wall].clone();
        let mut input =
            json!({"wall_id": w, "offset": 1000, "width": 1200, "height": 1350, "kind": "double"});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("window.place", input)["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

/// REQ-01 et REQ-03 : maison de référence à Dijon → zone H1c, colonne H1, aucune paroi sous le
/// minimum ; règles citées.
#[test]
fn req01_req03_rapport_et_zone() {
    let mut t = T::new();
    let out = t.check();
    assert_eq!(out["department"], "21");
    assert_eq!(out["zone"], "H1c");
    assert_eq!(out["column"], "h1");
    assert_eq!(out["findings"], json!([]), "{out}");
    assert_eq!(
        out["rule_ids"],
        json!([
            "fr.thermal.climate_zone",
            "fr.thermal.opaque_min_r",
            "fr.thermal.glazing"
        ])
    );
    // Corse : 20000 → 2A, 20200 → 2B, zone H3.
    let mut c = T::at(Some("20200"));
    let out = c.check();
    assert_eq!(out["department"], "2B");
    assert_eq!(out["zone"], "H3");
    assert_eq!(out["column"], "h3");
}

/// REQ-04 : laine λ 0,05 → R 2,68 < 3,2 sur chaque mur du tour ; au seuil exact, pas d'écart.
#[test]
fn req04_r_minimal() {
    let mut t = T::new();
    t.wool(0.05);
    let f = t.findings();
    assert_eq!(f.len(), 4, "{f:?}");
    for x in &f {
        assert_eq!(x["key"], "wall_r");
        assert_eq!(x["rule_id"], "fr.thermal.opaque_min_r");
        assert_eq!(x["required"], 3.2);
        assert!((x["found"].as_f64().unwrap() - 2.68).abs() < 0.006, "{x}");
    }
    // R des couches = 3,2 tout juste : 0,23 + 0,12 / λ + 0,052 = 3,2 → λ = 0,12 / 2,918.
    t.wool(0.12 / 2.918);
    assert_eq!(t.findings(), Vec::<Value>::new());
    // R 3,1951, affiché 3,20 dans le rapport : sous le minimum, et l'écart ne montre pas 3,20.
    t.wool(0.12 / (3.1951 - 0.282));
    let f = t.findings();
    assert_eq!(f.len(), 4, "{f:?}");
    assert_eq!(f[0]["found"], 3.19);
}

/// REQ-02 : murs existants non modifiés → non contrôlés ; un doublage neuf sur le mur du bas le
/// fait contrôler.
#[test]
fn req02_elements_travailles() {
    let mut t = T::new();
    t.wool(0.05);
    let outer = t.outer.clone();
    t.run(
        "phase.set",
        json!({"object_ids": outer, "created": "existing"}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());
    // Doublage collé neuf de 10 mm de laine et plaque de 13 : 2,68 + 0,2 + 0,052 = 2,93, sous 3,2.
    let bottom = t.outer[0].clone();
    t.run(
        "lining.create",
        json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 10, "board": 13}),
    );
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["object_id"], json!(t.outer[0]));
    assert!(
        (f[0]["found"].as_f64().unwrap() - 2.93).abs() < 0.006,
        "{f:?}"
    );
}

/// Contre-cloison existante devant la façade, façade doublée dehors : c'est la même paroi, contrôlée
/// sur le mur vu de la pièce.
#[test]
fn req02_doublage_neuf_derriere_un_mur_accole() {
    let mut t = T::new();
    t.wool(0.1);
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    let front = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[-100, 116.5], [3000, 116.5]], "thickness": 100}),
    )["wall_ids"][0]
        .clone();
    let ty = t.run(
        "walltype.create",
        json!({"name": "Contre-cloison", "layers": [
            {"material_id": "plasterboard", "thickness": 100, "function": "structure", "load_bearing": true}
        ]}),
    )["walltype_id"]
        .clone();
    t.run(
        "wall.set_type",
        json!({"wall_ids": [front], "walltype_id": ty}),
    );
    let mut all: Vec<Value> = t.outer.iter().map(|w| json!(w)).collect();
    all.push(front.clone());
    t.run(
        "phase.set",
        json!({"object_ids": all, "created": "existing"}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());
    let bottom = t.outer[0].clone();
    t.run(
        "lining.create",
        json!({"wall_id": bottom, "side": "right", "mode": "glued", "insulation": 10, "board": 13}),
    );
    let f = t.findings();
    let on = |id: &Value| f.iter().filter(|x| x["object_id"] == *id).count();
    assert_eq!(on(&front), 1, "{f:?}");
}

/// REQ-05 : fenêtre neuve Uw 2,1 > 1,9 → écart ; Uw 1,6 conforme ; fenêtre existante ignorée ;
/// Sw d'une fenêtre à volet : 0,4 > 0,15 ; 0,15 tout juste conforme ; sans Sw, à l'examen.
#[test]
fn req05_menuiseries() {
    let mut t = T::new();
    let south = t.window(0, json!({}));
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [south], "uw": 2.1, "sw": 0.4}),
    );
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "window_uw");
    assert_eq!(f[0]["found"], 2.1);
    assert_eq!(f[0]["required"], 1.9);
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [south], "uw": 1.6}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());
    t.run(
        "phase.set",
        json!({"object_ids": [south], "created": "existing"}),
    );
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [south], "uw": 3.0}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());

    let shutter = json!({"shutter": {"kind": "roller", "box": "outside", "box_height": 200}});
    let south2 = t.window(
        0,
        json!({"offset": 3200, "width": 1000, "shutter": shutter["shutter"]}),
    );
    let north = t.window(2, json!({"shutter": shutter["shutter"]}));
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [south2], "uw": 1.4, "sw": 0.4}),
    );
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [north], "uw": 1.4, "sw": 0.15}),
    );
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "window_sw");
    assert_eq!(f[0]["object_id"], json!(south2));
    assert_eq!(f[0]["required"], 0.15);
    // Menuiserie sans Uw : signalée comme donnée manquante.
    let w3 = t.window(1, json!({"offset": 1500}));
    let out = t.check();
    assert_eq!(out["data_missing"], json!([w3]));
}

/// REQ-06 : sans adresse, ou code postal hors métropole → `climate_zone_unknown`.
#[test]
fn req06_zone_inconnue() {
    let mut t = T::at(None);
    let e = t.exec("thermal.check", json!({})).unwrap_err();
    assert_eq!(e.code, "climate_zone_unknown");
    // Code postal donné à l'appel : pas besoin d'adresse.
    let out = t.run("thermal.check", json!({"postal_code": "33000"}));
    assert_eq!(out["department"], "33");
    let mut t = T::at(Some("97400"));
    let e = t.exec("thermal.check", json!({})).unwrap_err();
    assert_eq!(e.code, "climate_zone_unknown");
    assert_eq!(e.params["department"], "97");
    // Berlin a aussi des codes à cinq chiffres.
    let mut t = T::at(None);
    t.run(
        "project.set_info",
        json!({"site_address": {"postal_code": "10115", "city": "Ville", "country": "DE"}}),
    );
    let e = t.exec("thermal.check", json!({})).unwrap_err();
    assert_eq!(e.code, "climate_zone_unknown");
    assert_eq!(e.params["country"], "DE");
    // Avant novembre 2007, aucune règle : le code postal n'y est pour rien.
    let mut t = T::new();
    t.run(
        "project.regulatory.set",
        json!({"reference_date": "2006-01-01"}),
    );
    let e = t.exec("thermal.check", json!({})).unwrap_err();
    assert_eq!(e.code, "rule_missing_for_country");
    assert_eq!(e.params["id"], "fr.thermal.climate_zone");
}

/// REQ-05 : fenêtre de moins de 0,5 m² (la règle vise Ug) et fenêtre de 0,5 m² tout juste laissées à
/// l'examen ; une porte-fenêtre n'a pas de seuil de surface.
#[test]
fn req05_petites_fenetres() {
    let mut t = T::new();
    let small = t.window(0, json!({"width": 600, "height": 700}));
    let edge = t.window(1, json!({"width": 1000, "height": 500}));
    let french = t.window(
        2,
        json!({"width": 600, "height": 700, "sill": 0, "kind": "french_door"}),
    );
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [small, edge, french], "uw": 3.0}),
    );
    let out = t.check();
    let left = out["not_checked"].as_array().unwrap();
    assert!(left.contains(&json!({"object_id": small, "reason": "small_window"})));
    assert!(left.contains(&json!({"object_id": edge, "reason": "area_at_threshold"})));
    let f = out["findings"].as_array().unwrap();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["object_id"], json!(french));
}

/// REQ-04, planchers : combles perdus isolés à R 4 sous le minimum de 5,2 ; dalle basse laissée à
/// l'examen ; plancher existant non contrôlé.
#[test]
fn req04_planchers() {
    let mut t = T::new();
    let up = t.run(
        "level.create",
        json!({"name": "Combles", "kind": "attic", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.run(
        "wall.create",
        json!({"level_id": up, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
    );
    let room = t.run("room.list", json!({"level_id": up}))["rooms"][0]["room_id"].clone();
    t.run("room.update", json!({"room_id": room, "usage": "attic"}));
    let ty = t.run(
        "floortype.create",
        json!({"name": "Combles", "layers": [
            {"material_id": "mineral_wool", "thickness": 140, "function": "insulation", "load_bearing": true}
        ]}),
    )["floortype_id"]
        .clone();
    let slab = t.run("slab.list", json!({"level_id": up}))["slabs"][0]["slab_id"].clone();
    // Dalle sans type : couches inconnues.
    assert_eq!(t.check()["data_missing"], json!([slab]));
    t.run("slab.update", json!({"slab_id": slab, "floortype_id": ty}));
    let out = t.check();
    let f = out["findings"].as_array().unwrap();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "attic_floor_r");
    assert_eq!(f[0]["object_id"], slab);
    assert_eq!(f[0]["found"], 4.0);
    assert_eq!(f[0]["required"], 5.2);
    let left = out["not_checked"].as_array().unwrap();
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0]["reason"], "ground_floor");
    t.run(
        "phase.set",
        json!({"object_ids": [slab], "created": "existing"}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());
}

/// H3 : au-dessus de 800 m, colonne H2 ; pile à 800 m, murs laissés à l'examen.
#[test]
fn req03_altitude_en_h3() {
    let mut t = T::at(Some("20200"));
    t.wool(0.05); // R 2,68 : conforme à 2,2 (H3), sous 3,2 (H2).
    assert_eq!(t.findings(), Vec::<Value>::new());
    // Altitude inconnue : l'exigence la plus faible ne s'applique pas sans le dire.
    let unknown = |out: &Value| {
        let all = out["warnings"].as_array().unwrap();
        all.iter().any(|w| w["code"] == "thermal_altitude_unknown")
    };
    assert!(unknown(&t.check()));
    let doc = t.doc.clone();
    let mut at = |z: f64| {
        t.ws.docs.get_mut(&doc).unwrap().project.site.ground_ngf = Some(z * 1000.0);
        t.check()
    };
    let out = at(900.0);
    assert_eq!(out["column"], "h2");
    assert!(!unknown(&out));
    assert_eq!(out["findings"].as_array().unwrap().len(), 4);
    let out = at(800.0);
    assert_eq!(out["findings"], json!([]));
    let left = out["not_checked"].as_array().unwrap();
    let n = left
        .iter()
        .filter(|x| x["reason"] == "altitude_at_threshold")
        .count();
    assert_eq!(n, 4, "{left:?}");
}

fn said(code: &str, rule: &str) -> Value {
    json!({"code": code, "message_key": format!("warning-{}", code.replace('_', "-")), "params": {"rule_id": rule}})
}

/// REQ-07 : seule la règle des zones reste à vérifier ; les mêmes règles non vérifiées →
/// `rule_unverified` pour chacune. Un projet déclaré neuf est averti que la règle vise l'existant.
#[test]
fn req07_regles_non_verifiees() {
    let mut t = T::new();
    assert_eq!(
        t.check()["warnings"],
        json!([said("rule_unverified", "fr.thermal.climate_zone")])
    );
    let mut pack: Value =
        serde_json::from_str(include_str!("../../../data/rules/fr/thermal.json")).unwrap();
    for rule in pack["rules"].as_array_mut().unwrap() {
        for v in rule["versions"].as_array_mut().unwrap() {
            let o = v.as_object_mut().unwrap();
            o.insert("status".into(), "unverified".into());
            o.remove("verified_on");
            o.remove("verified_by");
        }
    }
    let text = pack.to_string();
    t.ws.set_referential(Referential::load(&[("fr/thermal.json", &text)]).unwrap());
    assert_eq!(
        t.check()["warnings"],
        json!([
            said("rule_unverified", "fr.thermal.climate_zone"),
            said("rule_unverified", "fr.thermal.opaque_min_r"),
            said("rule_unverified", "fr.thermal.glazing")
        ])
    );
    let mut n = T::new();
    n.run("project.regulatory.set", json!({"profile": "new_own"}));
    assert!(n.check()["warnings"]
        .as_array()
        .unwrap()
        .contains(&said("existing_building_only", "fr.thermal.opaque_min_r")));
}

/// Rien n'est passé sous silence : règle absente du pack, ou pièce ouverte dont les parois ne sont
/// plus dans le rapport.
#[test]
fn rien_de_controle_en_silence() {
    let mut t = T::new();
    let mut pack: Value =
        serde_json::from_str(include_str!("../../../data/rules/fr/thermal.json")).unwrap();
    let rules = pack["rules"].as_array_mut().unwrap();
    rules.retain(|r| r["id"] == "fr.thermal.climate_zone");
    let text = pack.to_string();
    t.ws.set_referential(Referential::load(&[("fr/thermal.json", &text)]).unwrap());
    let codes = |out: Value| -> Vec<(String, Value)> {
        let all = out["warnings"].as_array().unwrap().iter();
        all.map(|w| (w["code"].as_str().unwrap().to_owned(), w["params"].clone()))
            .collect()
    };
    let got = codes(t.check());
    for id in ["fr.thermal.opaque_min_r", "fr.thermal.glazing"] {
        assert!(got.contains(&("rule_missing_for_country".into(), json!({"rule_id": id}))));
    }

    let mut t = T::new();
    let wall = t.outer[0].clone();
    t.run("wall.delete", json!({"wall_ids": [wall]}));
    let got = codes(t.check());
    assert!(
        got.iter().any(|(c, _)| c.starts_with("thermal_room_")),
        "{got:?}"
    );
}

/// REQ-04 : une pièce sans usage d'un niveau de combles compte comme des combles.
#[test]
fn req04_combles_sans_usage() {
    let mut t = T::new();
    let up = t.run(
        "level.create",
        json!({"name": "Combles", "kind": "attic", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.run(
        "wall.create",
        json!({"level_id": up, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
    );
    let ty = t.run(
        "floortype.create",
        json!({"name": "Combles", "layers": [
            {"material_id": "mineral_wool", "thickness": 140, "function": "insulation", "load_bearing": true}
        ]}),
    )["floortype_id"]
        .clone();
    let slab = t.run("slab.list", json!({"level_id": up}))["slabs"][0]["slab_id"].clone();
    t.run("slab.update", json!({"slab_id": slab, "floortype_id": ty}));
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "attic_floor_r");
}

/// REQ-05 : une fenêtre de toit neuve n'est pas passée sous silence : elle est laissée à l'examen.
#[test]
fn req05_fenetre_de_toit() {
    let mut t = T::new();
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    let roof = t.run(
        "roof.generate",
        json!({"level_id": l0, "shape": "gable", "pitch_deg": 40, "ridge_direction_deg": 0}),
    )["roof_id"]
        .clone();
    let window = t.run(
        "roof_window.place",
        json!({"roof_id": roof, "plane_id": 0, "position": [1500, 1000], "width_mm": 780, "height_mm": 1180}),
    )["window_id"]
        .clone();
    let out = t.check();
    assert!(out["not_checked"]
        .as_array()
        .unwrap()
        .contains(&json!({"object_id": window, "reason": "roof_window"})));
}

impl T {
    /// Tous les murs du tour passent en existant.
    fn existing(&mut self) {
        let outer = self.outer.clone();
        self.run(
            "phase.set",
            json!({"object_ids": outer, "created": "existing"}),
        );
    }
}

/// REQ-02 : un mur neuf accolé à une façade existante, dehors ou côté pièce, ne fait contrôler la
/// paroi que s'il porte un isolant ; l'écart est sur le mur vu de la pièce.
#[test]
fn req02_mur_neuf_accole() {
    for (y, insulated) in [
        (-306.5, true),
        (-306.5, false),
        (106.5, true),
        (106.5, false),
    ] {
        let mut t = T::new();
        t.wool(0.1);
        t.existing();
        assert_eq!(t.findings(), Vec::<Value>::new());
        let l0 = t.ws.docs[&t.doc].project.levels[0].id;
        let mut layers = vec![
            json!({"material_id": "plasterboard", "thickness": 60, "function": "structure", "load_bearing": true}),
        ];
        if insulated {
            layers.push(json!({"material_id": "mineral_wool", "thickness": 20, "function": "insulation", "load_bearing": false}));
        }
        let ty = t.run(
            "walltype.create",
            json!({"name": "Accolé", "layers": layers}),
        )["walltype_id"]
            .clone();
        let new = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, y], [3000, y]], "thickness": 80}),
        )["wall_ids"][0]
            .clone();
        t.run(
            "wall.set_type",
            json!({"wall_ids": [new], "walltype_id": ty}),
        );
        let out = t.check();
        let f = out["findings"].as_array().unwrap();
        let seen = if y < 0.0 { json!(t.outer[0]) } else { new };
        assert_eq!(!f.is_empty(), insulated, "{y} {f:?}");
        assert!(f.iter().all(|x| x["object_id"] == seen), "{y} {f:?}");
        let left = out["not_checked"].as_array().unwrap();
        assert!(left.iter().all(|x| x["reason"] != "no_insulation"));
    }
}

/// REQ-04 : un mur neuf seul et sans isolant n'est pas un écart, mais il est nommé.
#[test]
fn req04_mur_neuf_sans_isolant() {
    let mut t = T::new();
    let ty = t.run(
        "walltype.create",
        json!({"name": "Parpaing nu", "layers": [
            {"material_id": "concrete_block", "thickness": 200, "function": "structure", "load_bearing": true}
        ]}),
    )["walltype_id"]
        .clone();
    let bottom = t.outer[0].clone();
    t.run(
        "wall.set_type",
        json!({"wall_ids": [bottom], "walltype_id": ty}),
    );
    let out = t.check();
    assert_eq!(out["findings"], json!([]));
    assert_eq!(reasons(&out, &bottom), ["no_insulation"]);
}

/// REQ-02 : une plaque sans isolant n'isole pas la paroi : pas de contrôle.
#[test]
fn req02_plaque_sans_isolant() {
    let mut t = T::new();
    t.wool(0.1);
    t.existing();
    let bottom = t.outer[0].clone();
    t.run(
        "lining.create",
        json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 0, "board": 13}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());
}

/// REQ-02 : isolant ajouté en changeant le type d'un mur existant : pas d'écart, mais un
/// avertissement ; le mur marqué neuf est contrôlé.
#[test]
fn req02_isolant_dans_un_mur_existant() {
    let count = |out: &Value| -> Option<Value> {
        let all = out["warnings"].as_array().unwrap().iter();
        all.filter(|w| w["code"] == "thermal_existing_insulation")
            .map(|w| w["params"]["count"].clone())
            .next()
    };
    let mut t = T::new();
    t.existing();
    // R 3,71, au-dessus du minimum : rien à dire.
    assert_eq!(count(&t.check()), None);
    let ty = t.run(
        "walltype.create",
        json!({"name": "Isolé mince", "layers": [
            {"material_id": "concrete_block", "thickness": 200, "function": "structure", "load_bearing": true},
            {"material_id": "mineral_wool", "thickness": 60, "function": "insulation", "load_bearing": false}
        ]}),
    )["walltype_id"]
        .clone();
    let bottom = t.outer[0].clone();
    t.run(
        "wall.set_type",
        json!({"wall_ids": [bottom], "walltype_id": ty}),
    );
    let out = t.check();
    assert_eq!(out["findings"], json!([]));
    assert_eq!(count(&out), Some(json!("1")));
    t.run(
        "phase.set",
        json!({"object_ids": [bottom], "created": "new"}),
    );
    let out = t.check();
    assert_eq!(out["findings"].as_array().unwrap().len(), 1, "{out}");
    assert_eq!(count(&out), None);
}

fn reasons(out: &Value, id: &str) -> Vec<String> {
    let all = out["not_checked"].as_array().unwrap().iter();
    all.filter(|x| x["object_id"] == id)
        .map(|x| x["reason"].as_str().unwrap().to_owned())
        .collect()
}

impl T {
    fn door(&mut self, wall: &str, offset: f64, ud: f64) -> String {
        let id = self.run(
            "door.place",
            json!({"wall_id": wall, "offset": offset, "width": 900, "height": 2100, "kind": "swing"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned();
        self.run(
            "opening.set_thermal",
            json!({"opening_ids": [id], "uw": ud}),
        );
        id
    }
}

/// REQ-05 : Ud 2,0 ne vise que l'entrée d'une maison individuelle, donc la porte de la pièce Entrée ;
/// une autre porte, même seule, est laissée à l'examen.
#[test]
fn req05_porte_d_entree() {
    let mut t = T::new();
    let south = t.outer[0].clone();
    let front = t.door(&south, 500.0, 2.01);
    let out = t.check();
    assert_eq!(out["findings"], json!([]));
    assert_eq!(reasons(&out, &front), ["door"]);
    let hall = t.run("thermal.report", json!({}))["windows"][0]["room_id"].clone();
    t.run("room.update", json!({"room_id": hall, "usage": "entrance"}));
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["object_id"], front);
    assert_eq!(f[0]["key"], "door_ud");
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [front], "uw": 2.0}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());
}

/// REQ-05 : menuiserie neuve vers un local non chauffé, et baie d'un local professionnel : laissées
/// à l'examen, jamais passées sous silence.
#[test]
fn req05_local_non_chauffe_et_professionnel() {
    let mut t = T::new();
    let level = &t.ws.docs[&t.doc].project.levels[0];
    let partition = level.walls[4].id.to_string();
    let rooms: Vec<String> = level.rooms.iter().map(|r| r.id.to_string()).collect();
    t.run(
        "room.set_heated",
        json!({"room_ids": [rooms[0]], "heated": false}),
    );
    let door = t.door(&partition, 500.0, 4.0);
    let out = t.check();
    assert_eq!(out["findings"], json!([]));
    assert_eq!(reasons(&out, &door), ["unheated_side"]);

    let mut t = T::new();
    let win = t.window(0, json!({}));
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [win], "uw": 1.4}),
    );
    assert_eq!(reasons(&t.check(), &win), Vec::<String>::new());
    let lot = t.run("lot.create", json!({"number": "1", "kind": "professional"}))["lot_id"].clone();
    let rooms: Vec<String> = t.ws.docs[&t.doc].project.levels[0]
        .rooms
        .iter()
        .map(|r| r.id.to_string())
        .collect();
    t.run(
        "lot.assign_rooms",
        json!({"lot_id": lot, "room_ids": rooms}),
    );
    assert_eq!(reasons(&t.check(), &win), ["professional_sw"]);
}

/// S24.20/REQ-09 : une entrée par ligne du rapport, dans son ordre. Un mur qui donne dehors et sur
/// un local non chauffé porte l'écart sur sa seule portion fautive ; une ligne comparée, une ligne
/// existante et une donnée manquante ne se confondent pas.
#[test]
fn une_entree_par_ligne_du_rapport() {
    let mut t = T::new();
    let win = t.window(0, json!({}));
    let lines = |t: &mut T| {
        let report = t.run("thermal.report", json!({}));
        let out = t.check();
        let mut want = Vec::new();
        for (list, ids) in [
            ("walls", &["wall_id"][..]),
            ("floors", &["slab_id", "roof_id", "room_id"]),
            ("windows", &["opening_id"]),
        ] {
            for x in report[list].as_array().unwrap() {
                let id = ids.iter().find_map(|k| x.get(k)).unwrap();
                want.push((id.clone(), x["room_id"].clone(), x["boundary"].clone()));
            }
        }
        let got = out["lines"].as_array().unwrap().clone();
        assert_eq!(got.len(), want.len());
        got.into_iter()
            .zip(want)
            .map(|(l, (id, room, boundary))| {
                assert_eq!((&l["object_id"], &l["room_id"]), (&id, &room));
                (l, boundary)
            })
            .collect::<Vec<_>>()
    };
    let of = |all: &[(Value, Value)], id: &str| -> Vec<(Value, Value)> {
        let mine = all.iter().filter(|(l, _)| l["object_id"] == id);
        mine.map(|(l, b)| (b.clone(), l["state"].clone())).collect()
    };
    let all = lines(&mut t);
    assert_eq!(of(&all, &win), [(json!("exterior"), json!("missing"))]);
    let south = t.outer[0].clone();
    assert!(of(&all, &south).iter().all(|(_, s)| s == "ok"), "{all:?}");
    let wall = all.iter().find(|(l, _)| l["object_id"] == south.as_str());
    assert_eq!(wall.unwrap().0["rule_id"], "fr.thermal.opaque_min_r");

    // R 2,4 + 0,28 : assez vers un local non chauffé, pas assez dehors. Un garage couvre la moitié de
    // la façade sud.
    t.wool(0.05);
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[100, -100], [100, -3000], [1900, -3000], [1900, -100]], "thickness": 100}),
    );
    let garage: Vec<String> = t.ws.docs[&t.doc].project.levels[0]
        .rooms
        .iter()
        .filter(|r| r.polygon[0].iter().all(|p| p[1] < 0.0))
        .map(|r| r.id.to_string())
        .collect();
    assert_eq!(garage.len(), 1);
    t.run(
        "room.set_heated",
        json!({"room_ids": garage, "heated": false}),
    );
    let mixed = of(&lines(&mut t), &south);
    assert!(
        mixed.contains(&(json!("exterior"), json!("gap"))),
        "{mixed:?}"
    );
    assert!(
        mixed.contains(&(json!("unheated"), json!("ok"))),
        "{mixed:?}"
    );
    assert!(
        !mixed.contains(&(json!("unheated"), json!("gap"))),
        "{mixed:?}"
    );

    t.existing();
    let all = lines(&mut t);
    let walls = all
        .iter()
        .filter(|(l, _)| t.outer.iter().any(|w| l["object_id"] == w.as_str()));
    assert!(walls.clone().count() > 0);
    assert!(
        walls.clone().all(|(l, _)| l["state"] == "existing"),
        "{all:?}"
    );
}

/// #696 : un mur mitoyen n'est pas contrôlé, un mur dit sur un voisin non chauffé prend l'exigence
/// d'un local non chauffé, un mur enterré est laissé à l'examen.
#[test]
fn contact_des_murs() {
    let mut t = T::new();
    t.wool(0.05);
    let wall = t.outer[0].clone();
    let state = |out: &Value| -> Vec<Value> {
        let lines = out["lines"].as_array().unwrap().iter();
        lines
            .filter(|l| l["object_id"] == wall.as_str())
            .map(|l| l["state"].clone())
            .collect()
    };
    let found = |out: &Value| {
        let all = out["findings"].as_array().unwrap().iter();
        all.filter(|f| f["object_id"] == wall.as_str())
            .map(|f| f["required"].as_f64().unwrap())
            .collect::<Vec<f64>>()
    };
    let out = t.check();
    let outside = found(&out)[0];
    assert!(state(&out).iter().all(|s| s == "gap"));
    let mut told = |contact: &str| {
        t.run("wall.update", json!({"wall_id": wall, "contact": contact}));
        t.check()
    };
    let out = told("heated_building");
    assert!(state(&out).iter().all(|s| s == "no_rule"), "{out}");
    assert_eq!(found(&out), Vec::<f64>::new());
    assert_eq!(reasons(&out, &wall), Vec::<String>::new());
    let out = told("ground");
    assert!(state(&out).iter().all(|s| s == "review"), "{out}");
    assert_eq!(found(&out), Vec::<f64>::new());
    assert_eq!(reasons(&out, &wall), ["buried_wall"]);
    let out = told("unheated_building");
    assert!(found(&out).iter().all(|r| *r < outside), "{out}");
}

/// #696 : un faux plafond isolé compte dans le contrôle. Sous un plancher existant, il suffit ou il
/// est laissé à l'examen : il n'a pas de phase.
#[test]
fn faux_plafond_isole_controle() {
    let mut t = T::new();
    let up = t.run(
        "level.create",
        json!({"name": "Combles", "kind": "attic", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.run(
        "wall.create",
        json!({"level_id": up, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
    );
    let ty = t.run(
        "floortype.create",
        json!({"name": "Plancher", "layers": [
            {"material_id": "plasterboard", "thickness": 25, "function": "structure", "load_bearing": true}
        ]}),
    )["floortype_id"]
        .clone();
    let slab = t.run("slab.list", json!({"level_id": up}))["slabs"][0]["slab_id"].clone();
    let slab = slab.as_str().unwrap().to_owned();
    t.run("slab.update", json!({"slab_id": slab, "floortype_id": ty}));
    let rooms = t.run("room.list", json!({}))["rooms"].clone();
    let mut ceilings = Vec::new();
    for r in rooms.as_array().unwrap() {
        if r["level_id"] == up {
            continue;
        }
        let made = t.run(
            "dropceiling.create",
            json!({"room_id": r["room_id"], "height": 2100, "insulation": 100}),
        );
        ceilings.push(made["ceiling_id"].clone());
    }
    assert_eq!(ceilings.len(), 2);
    // Plancher neuf : la paroi est travaillée. 0,1 / 0,035 + 0,1 = 2,95.
    let out = t.check();
    let f = out["findings"].as_array().unwrap();
    let f = f.iter().find(|f| f["object_id"] == slab.as_str()).unwrap();
    assert_eq!(f["key"], "attic_floor_r");
    assert_eq!(f["found"], 2.95);
    // Plancher existant.
    t.run(
        "phase.set",
        json!({"object_ids": [slab], "created": "existing"}),
    );
    let out = t.check();
    assert_eq!(reasons(&out, &slab), ["insulated_ceiling"]);
    for c in &ceilings {
        t.run(
            "dropceiling.update",
            json!({"ceiling_id": c, "insulation": 300}),
        );
    }
    let out = t.check();
    assert_eq!(reasons(&out, &slab), Vec::<String>::new());
    let lines = out["lines"].as_array().unwrap();
    let mut mine = lines.iter().filter(|l| l["object_id"] == slab.as_str());
    assert!(mine.all(|l| l["state"] == "ok"), "{lines:?}");
}

/// #696 : sous une toiture que rien ne décrit, un faux plafond isolé reste une donnée manquante, pas
/// une paroi existante isolée.
#[test]
fn faux_plafond_isole_sous_toiture() {
    let mut t = T::new();
    let rooms = t.run("room.list", json!({}))["rooms"].clone();
    let made = t.run(
        "dropceiling.create",
        json!({"room_id": rooms[0]["room_id"], "height": 2100, "insulation": 100}),
    );
    let out = t.check();
    let codes = out["warnings"].as_array().unwrap().iter();
    assert!(!codes
        .map(|w| &w["code"])
        .any(|c| c == "thermal_existing_insulation"));
    let lines = out["lines"].as_array().unwrap();
    let mine = lines.iter().find(|l| l["object_id"] == made["ceiling_id"]);
    assert_eq!(mine.unwrap()["state"], "missing", "{lines:?}");
}
