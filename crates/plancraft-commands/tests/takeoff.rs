//! S17.1 : moteur de métrés.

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
        Self {
            reg,
            ws,
            doc,
            level,
        }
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

    fn walls(&mut self, name: &str, points: Value, closed: bool) -> Vec<String> {
        let level = self.level.clone();
        let mut input = json!({"level_id": level, "points": points, "closed": closed,
                               "height": 2500});
        if name == "wall.create" {
            input["thickness"] = json!(200);
        }
        self.ok(name, input)["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }

    /// Pièce intérieure de 4 × 5 m : axes 4,2 × 5,2 m, murs de 20 cm.
    fn room(&mut self) -> (Vec<String>, String) {
        let w = self.walls(
            "wall.create",
            json!([[0, 0], [4200, 0], [4200, 5200], [0, 5200]]),
            true,
        );
        let room = self.ws.docs[&self.doc].project.levels[0].rooms[0]
            .id
            .to_string();
        (w, room)
    }

    fn compute(&mut self, input: Value) -> Value {
        self.ok("takeoff.compute", input)
    }

    fn lines(&mut self, input: Value) -> Vec<Value> {
        self.compute(input)["lines"].as_array().unwrap().clone()
    }

    fn sum(lines: &[Value], category: &str) -> f64 {
        lines
            .iter()
            .filter(|l| l["category"] == category)
            .map(|l| l["quantity"].as_f64().unwrap())
            .sum()
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.005
}

#[test]
fn req01_req02_lignes_d_une_piece_simple() {
    let mut t = T::new();
    t.room();
    let lines = t.lines(json!({}));
    for (cat, unit) in [
        ("floor_covering", "m2"),
        ("ceiling", "m2"),
        ("wall_layer", "m2"),
        ("skirting", "ml"),
    ] {
        let l = lines
            .iter()
            .find(|l| l["category"] == cat)
            .unwrap_or_else(|| panic!("{cat} absente"));
        assert_eq!(l["unit"], unit, "{cat}");
        assert_eq!(
            l["description_key"],
            format!("takeoff-category-{}", cat.replace('_', "-"))
        );
        assert!(l["trade"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(l["level_id"].is_string());
        assert!(plancraft_commands::i18n::has_key(
            "fr",
            l["description_key"].as_str().unwrap()
        ));
    }
    // Toutes les unités sont des unités de métré.
    assert!(lines
        .iter()
        .all(|l| ["m2", "ml", "m3", "u"].contains(&l["unit"].as_str().unwrap())));
    // Plancher du niveau en m³.
    assert!(lines
        .iter()
        .any(|l| l["category"] == "slab" && l["unit"] == "m3"));
}

#[test]
fn req03_req08_couche_de_mur_et_seuil_de_deduction() {
    let mut t = T::new();
    let w = t.walls("wall.create", json!([[0, 0], [5000, 0]]), false)[0].clone();
    t.ok(
        "window.place",
        json!({"wall_id": w, "offset": 1000, "width": 1200, "height": 1250, "sill": 950,
               "kind": "double"}),
    );
    let lines = t.lines(json!({"categories": ["wall_layer"]}));
    assert_eq!(lines.len(), 1);
    assert!(
        close(lines[0]["quantity"].as_f64().unwrap(), 11.0),
        "{}",
        lines[0]
    );
    // Seuil passé à 2 m² : la fenêtre de 1,5 m² n'est plus déduite.
    let lines = t.lines(json!({"categories": ["wall_layer"],
        "rules": [{"category": "wall_layer", "deduct_openings_over_m2": 2.0}]}));
    assert!(close(lines[0]["quantity"].as_f64().unwrap(), 12.5));
    // Mur multicouche : une ligne par couche, avec son matériau.
    let ty = t.ok(
        "walltype.create",
        json!({"name": "Parpaing doublé", "layers": [
            {"material_id": "concrete_block", "thickness": 200, "function": "structure", "load_bearing": true},
            {"material_id": "mineral_wool", "thickness": 100, "function": "insulation", "load_bearing": false},
            {"material_id": "plasterboard", "thickness": 13, "function": "finish", "load_bearing": false}
        ]}),
    )["walltype_id"]
        .clone();
    t.ok("wall.set_type", json!({"wall_ids": [w], "walltype_id": ty}));
    let lines = t.lines(json!({"categories": ["wall_layer"]}));
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|l| l["material_id"].is_string()));
    assert!(lines
        .iter()
        .all(|l| close(l["quantity"].as_f64().unwrap(), 11.0)));
    // Règles en vigueur : seuil par défaut 0,5 m².
    let rules = t.ok("takeoff.rules", json!({}))["rules"].clone();
    let r = rules
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["category"] == "wall_layer")
        .unwrap()
        .clone();
    assert_eq!(r["deduct_openings_over_m2"], 0.5);
    assert_eq!(r["unit"], "m2");
    let e = t
        .run(
            "takeoff.compute",
            json!({"rules": [{"category": "wall_layer", "unit": "km"}]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req04_sol_et_plinthes() {
    let mut t = T::new();
    let (w, room) = t.room();
    t.ok(
        "door.place",
        json!({"wall_id": w[0], "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
    );
    let lines = t.lines(json!({}));
    let floor = lines
        .iter()
        .find(|l| l["category"] == "floor_covering")
        .unwrap();
    assert!(close(floor["quantity"].as_f64().unwrap(), 20.0), "{floor}");
    assert_eq!(floor["room_id"], room.as_str());
    let skirting = lines.iter().find(|l| l["category"] == "skirting").unwrap();
    assert!(
        close(skirting["quantity"].as_f64().unwrap(), 17.17),
        "{skirting}"
    );
    assert!(close(T::sum(&lines, "ceiling"), 20.0));
}

#[test]
fn req05_ouvertures_et_appareils_comptes() {
    let mut t = T::new();
    let (w, _) = t.room();
    for (i, wall) in [&w[0], &w[2]].iter().enumerate() {
        t.ok(
            "door.place",
            json!({"wall_id": wall, "offset": 1000 + 500 * i, "width": 830, "height": 2040,
                   "kind": "swing"}),
        );
    }
    let level = t.level.clone();
    for i in 0..6 {
        t.ok(
            "elec.place",
            json!({"level_id": level, "kind": "socket", "point": [500 + 500 * i, 2000]}),
        );
    }
    let totals = t.compute(json!({}))["totals"].as_array().unwrap().clone();
    let find = |cat: &str, kind: &str| {
        totals
            .iter()
            .find(|x| x["category"] == cat && x["kind"] == kind)
            .unwrap_or_else(|| panic!("{cat}/{kind}"))
            .clone()
    };
    let sockets = find("electrical", "socket");
    assert_eq!(sockets["quantity"], 6.0);
    assert_eq!(sockets["unit"], "u");
    assert_eq!(sockets["object_ids"].as_array().unwrap().len(), 6);
    let doors = find("door", "swing");
    assert_eq!(doors["quantity"], 2.0);
}

#[test]
fn req06_surfaces_de_finition() {
    let mut t = T::new();
    let w = t.walls("wall.create", json!([[0, 0], [2400, 0]]), false)[0].clone();
    t.ok(
        "material.apply",
        json!({"material_id": "wall_tile_white",
               "target": {"kind": "face", "id": w, "face": "left"}}),
    );
    let lines = t.lines(json!({"categories": ["finish"]}));
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["material_id"], "wall_tile_white");
    assert!(close(lines[0]["quantity"].as_f64().unwrap(), 6.0));
    assert_eq!(lines[0]["object_ids"], json!([w]));
}

#[test]
fn req07_regroupements_par_piece_et_lot() {
    let mut t = T::new();
    t.room();
    // Cloison au milieu : deux pièces de 2 × 5 m (environ).
    let part = t.walls(
        "partition.create",
        json!([[2100, 100], [2100, 5100]]),
        false,
    );
    assert_eq!(part.len(), 1);
    let rooms: Vec<String> = t.ws.docs[&t.doc].project.levels[0]
        .rooms
        .iter()
        .map(|r| r.id.to_string())
        .collect();
    assert_eq!(rooms.len(), 2);
    let out = t.compute(json!({"group_by": ["room"], "categories": ["floor_covering"]}));
    let totals = out["totals"].as_array().unwrap();
    assert_eq!(totals.len(), 2);
    let total: f64 = totals.iter().map(|x| x["quantity"].as_f64().unwrap()).sum();
    assert!(close(
        total,
        T::sum(out["lines"].as_array().unwrap(), "floor_covering")
    ));
    for x in totals {
        assert!(rooms.contains(&x["group"]["room_id"].as_str().unwrap().to_owned()));
    }
    // Par lot : la pièce rattachée porte son lot.
    let lot = t.ok("lot.create", json!({"number": "1", "kind": "dwelling"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "lot.assign_rooms",
        json!({"lot_id": lot, "room_ids": [rooms[0]]}),
    );
    let totals = t.compute(json!({"group_by": ["lot"], "categories": ["floor_covering"]}))
        ["totals"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(totals.len(), 2);
    assert!(totals.iter().any(|x| x["group"]["lot_id"] == lot.as_str()));
    assert!(totals.iter().any(|x| x["group"].get("lot_id").is_none()));
    // Par lot de travaux et par niveau.
    let totals = t.compute(json!({"group_by": ["trade", "level"]}))["totals"]
        .as_array()
        .unwrap()
        .clone();
    assert!(totals
        .iter()
        .all(|x| x["group"]["trade"].is_string() && x["group"]["level_id"].is_string()));
}

#[test]
fn req09_req10_tracabilite_et_recalcul_partiel() {
    let mut t = T::new();
    t.room();
    let part = t.walls(
        "partition.create",
        json!([[2100, 100], [2100, 5100]]),
        false,
    )[0]
    .clone();
    let out = t.compute(json!({"categories": ["partition"]}));
    let lines = out["lines"].as_array().unwrap();
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|l| l["object_ids"] == json!([part])));
    let first = out["recomputed"].as_u64().unwrap();
    assert!(first >= 6, "{first}");
    // Rien de changé : tout vient du cache.
    assert_eq!(t.compute(json!({}))["recomputed"], 0);
    // La cloison seule modifiée : seules ses lignes sont recalculées.
    t.ok("wall.update", json!({"wall_id": part, "height": 2400}));
    let out = t.compute(json!({"categories": ["partition"]}));
    assert_eq!(out["recomputed"], 1);
    let q = out["lines"][0]["quantity"].as_f64().unwrap();
    assert!(close(q, 5.0 * 2.4), "{q}");
}

#[test]
fn req11_performance() {
    let mut t = T::new();
    // Deux niveaux de 12 pièces de 3 × 4 m, portes, prises et finitions.
    let level2 = t.ok(
        "level.create",
        json!({"name": "Étage", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    for level in [t.level.clone(), level2] {
        t.level = level;
        for i in 0..4 {
            for j in 0..3 {
                let (x, y) = (f64::from(i) * 3000.0, f64::from(j) * 4000.0);
                t.walls(
                    "wall.create",
                    json!([
                        [x, y],
                        [x + 3000.0, y],
                        [x + 3000.0, y + 4000.0],
                        [x, y + 4000.0]
                    ]),
                    true,
                );
            }
        }
        let level = t.level.clone();
        for i in 0..20 {
            t.ok(
                "elec.place",
                json!({"level_id": level, "kind": "socket", "point": [500 + 500 * i, 1000]}),
            );
        }
    }
    t.ok(
        "material.apply",
        json!({"material_id": "paint_white", "target": {"kind": "project"}}),
    );
    let start = std::time::Instant::now();
    let out = t.compute(json!({"group_by": ["room"]}));
    let ms = start.elapsed().as_millis();
    assert!(out["lines"].as_array().unwrap().len() > 200);
    assert!(ms < 500, "{ms} ms");
}

/// Stockage de l'application qui porte des règles de l'utilisateur.
struct RulesEnv;
impl Env for RulesEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        [7; 10]
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, plancraft_commands::IoError> {
        assert_eq!(key, plancraft_commands::takeoff::USER_RULES_KEY);
        Ok(
            br#"{"rules": [{"category": "wall_layer", "deduct_openings_over_m2": 2.0},
                         {"category": "skirting", "trade": "carpentry"}]}"#
                .to_vec(),
        )
    }
}

#[test]
fn req08_fichier_de_regles_de_l_utilisateur() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(RulesEnv));
    let doc = reg
        .execute("project.new", json!({"name": "M"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let rules = reg
        .execute("takeoff.rules", json!({"doc": doc}), &mut ws)
        .unwrap()
        .output["rules"]
        .clone();
    let find = |c: &str| {
        rules
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["category"] == c)
            .unwrap()
            .clone()
    };
    assert_eq!(find("wall_layer")["deduct_openings_over_m2"], 2.0);
    assert_eq!(find("skirting")["trade"], "carpentry");
    assert_eq!(find("skirting")["unit"], "ml");
}
