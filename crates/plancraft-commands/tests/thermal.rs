//! Tests de la story S19.3 : caractéristiques thermiques des parois et menuiseries
//! (tableau « Vérification »).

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
    /// Mur du bas (tracé de gauche à droite, face intérieure en y = 0).
    bottom: String,
    /// Cloison de 100 en x = 3000 (faces 2950 et 3050), tracée vers le haut.
    partition: String,
    /// Pièce à droite de la cloison (le garage des tests).
    kitchen: String,
    living: String,
}

impl T {
    /// Rectangle intérieur 5000 × 4000 (murs de 200), coupé en x = 3000 par une cloison :
    /// séjour à gauche, cuisine à droite.
    fn new() -> Self {
        Self::with_country("FR")
    }
    fn with_country(country: &str) -> Self {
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
        let mut t = Self {
            reg,
            ws,
            doc,
            bottom: String::new(),
            partition: String::new(),
            kitchen: String::new(),
            living: String::new(),
        };
        let walls = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
        t.bottom = walls["wall_ids"][0].as_str().unwrap().to_owned();
        let p = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[3000, -100], [3000, 4100]], "thickness": 100}),
        );
        t.partition = p["wall_ids"][0].as_str().unwrap().to_owned();
        let rooms = t.run("room.list", json!({}))["rooms"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(rooms.len(), 2);
        for r in rooms {
            let x = r["polygon"][0][0][0].as_f64().unwrap();
            let id = r["room_id"].as_str().unwrap().to_owned();
            if x > 3000.0 {
                t.kitchen = id;
            } else {
                t.living = id;
            }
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
    /// Type parpaing 200 (R fourni 0,23) + laine 120 + plaque 13, posé sur les 4 murs du tour.
    fn insulate(&mut self) -> String {
        let ty = self.run(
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
        let outer: Vec<String> = self.ws.docs[&self.doc].project.levels[0]
            .walls
            .iter()
            .filter(|w| w.id.to_string() != self.partition)
            .map(|w| w.id.to_string())
            .collect();
        self.run(
            "wall.set_type",
            json!({"wall_ids": outer, "walltype_id": ty}),
        );
        ty
    }
    fn report(&mut self) -> Value {
        self.run("thermal.report", json!({}))
    }
}

fn near(v: &Value, x: f64) -> bool {
    (v.as_f64().unwrap() - x).abs() < 1e-9
}

/// Portions déperditives du mur `wall` côté pièce `room`.
fn runs<'a>(r: &'a Value, wall: &str, room: &str) -> Vec<&'a Value> {
    r["walls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["wall_id"] == wall && w["room_id"] == room)
        .collect()
}

/// REQ-01 : laine λ 0,035 → enregistrée ; matériau inconnu ou λ nul refusés ; annulation.
#[test]
fn req01_conductivite() {
    let mut t = T::new();
    t.run(
        "material.set_thermal",
        json!({"material_id": "mineral_wool", "lambda_w_mk": 0.035}),
    );
    let m = &t.ws.docs[&t.doc].project.thermal.materials["mineral_wool"];
    assert_eq!(m.lambda_w_mk, Some(0.035));
    assert_eq!(m.r_m2k_w, None);
    let e = t
        .exec(
            "material.set_thermal",
            json!({"material_id": "unobtainium", "lambda_w_mk": 1}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec(
            "material.set_thermal",
            json!({"material_id": "brick", "lambda_w_mk": 0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    t.run("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.thermal.is_empty());
}

/// REQ-02 et REQ-03 : parpaing R 0,23 + laine 120 mm λ 0,035 + plaque 13 mm λ 0,25
/// → 3,71 ; avec Rsi 0,13 + Rse 0,04 → 3,88 ; U = 0,26.
#[test]
fn req02_req03_resistance() {
    let mut t = T::new();
    t.insulate();
    for (m, v) in [
        ("concrete_block", json!({"r_m2k_w": 0.23})),
        ("mineral_wool", json!({"lambda_w_mk": 0.035})),
        ("plasterboard", json!({"lambda_w_mk": 0.25})),
    ] {
        let mut input = v;
        input["material_id"] = json!(m);
        t.run("material.set_thermal", input);
    }
    let r = t.report();
    let (bottom, living) = (t.bottom.clone(), t.living.clone());
    let w = runs(&r, &bottom, &living);
    assert_eq!(w.len(), 1, "{r}");
    let w = w[0];
    assert_eq!(w["boundary"], "exterior");
    assert_eq!(w["side"], "left");
    assert!(near(&w["r_layers_m2k_w"], 3.71), "{w}");
    assert!(near(&w["r_m2k_w"], 3.88), "{w}");
    assert!(near(&w["u_w_m2k"], 0.26), "{w}");
    assert_eq!(w["thermal_data_missing"], false);
    // Couches de l'extérieur vers l'intérieur.
    let layers: Vec<&str> = w["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["material_id"].as_str().unwrap())
        .collect();
    assert_eq!(layers, ["concrete_block", "mineral_wool", "plasterboard"]);
    // Côté froid vers le bas du plan : sud, nord en haut.
    assert!(near(&w["orientation_deg"], 180.0), "{w}");
}

/// REQ-04 : fenêtre Uw 1,3, Sw 0,4 → enregistrés et rendus par le rapport ; surface déduite.
#[test]
fn req04_menuiseries() {
    let mut t = T::new();
    let bottom = t.bottom.clone();
    let o = t.run(
        "window.place",
        json!({"wall_id": bottom, "offset": 1000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
    )["opening_id"]
        .clone();
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [o.clone()], "uw": 1.3, "sw": 0.4}),
    );
    let r = t.report();
    let win = r["windows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["opening_id"] == o)
        .unwrap()
        .clone();
    assert!(near(&win["uw"], 1.3) && near(&win["sw"], 0.4));
    assert_eq!(win["thermal_data_missing"], false);
    assert!(near(&win["area_mm2"], 1_500_000.0));
    let living = t.living.clone();
    let w = runs(&r, &bottom, &living)[0].clone();
    let len = w["to"].as_f64().unwrap() - w["from"].as_f64().unwrap();
    let h = t.ws.docs[&t.doc].project.levels[0].walls[0].height;
    assert!((w["area_mm2"].as_f64().unwrap() - (len * h - 1_500_000.0)).abs() < 1.0);
    let e = t
        .exec(
            "opening.set_thermal",
            json!({"opening_ids": [o.clone()], "sw": 1.5}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let ghost = t.living.clone();
    let e = t
        .exec(
            "opening.set_thermal",
            json!({"opening_ids": [ghost], "uw": 1.0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_not_found");
}

/// REQ-05 et REQ-06 : garage non chauffé → la cloison séjour/garage devient déperditive vers
/// un local non chauffé (Rse = Rsi) ; un garage d'usage `garage` l'est par défaut.
#[test]
fn req05_req06_parois_vers_non_chauffe() {
    let mut t = T::new();
    let (part, living, garage) = (t.partition.clone(), t.living.clone(), t.kitchen.clone());
    // Tout chauffé : la cloison n'est pas déperditive.
    let r = t.report();
    assert!(runs(&r, &part, &living).is_empty());
    t.run(
        "room.set_heated",
        json!({"room_ids": [garage.clone()], "heated": false}),
    );
    assert!(!t.ws.docs[&t.doc].project.thermal.heated_rooms[&garage.parse().unwrap()]);
    let r = t.report();
    let w = runs(&r, &part, &living);
    assert_eq!(w.len(), 1, "{r}");
    assert_eq!(w[0]["boundary"], "unheated");
    assert_eq!(w[0]["other_room_id"], json!(garage));
    // Orientation : le garage est à droite (est).
    assert!(near(&w[0]["orientation_deg"], 90.0), "{}", w[0]);
    // Les murs du garage vers l'extérieur ne comptent pas (aucun côté chauffé).
    assert!(r["walls"]
        .as_array()
        .unwrap()
        .iter()
        .all(|w| w["room_id"] != json!(garage)));
    let heated = r["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["room_id"] == json!(garage))
        .unwrap()["heated"]
        .clone();
    assert_eq!(heated, false);
    // Usage garage : non chauffé sans rien dire.
    t.run("history.undo", json!({}));
    t.run("room.update", json!({"room_id": garage, "usage": "garage"}));
    assert_eq!(runs(&t.report(), &part, &living).len(), 1);
    let e = t
        .exec(
            "room.set_heated",
            json!({"room_ids": [part], "heated": true}),
        )
        .unwrap_err();
    assert_eq!(e.code, "room_not_found");
}

/// REQ-07 : couche sans λ ni R (ou mur sans type) → paroi marquée `thermal_data_missing`.
#[test]
fn req07_donnee_manquante() {
    let mut t = T::new();
    t.insulate();
    t.run(
        "material.set_thermal",
        json!({"material_id": "concrete_block", "r_m2k_w": 0.23}),
    );
    let r = t.report();
    let (bottom, living) = (t.bottom.clone(), t.living.clone());
    let w = runs(&r, &bottom, &living)[0].clone();
    assert_eq!(w["thermal_data_missing"], true);
    assert!(w.get("r_m2k_w").is_none());
    assert!(r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["code"] == "thermal_data_missing" && x["params"]["wall_id"] == json!(bottom)));
}

/// Une ouverture libre (S03.6) n'a pas de menuiserie : elle se déduit du mur sans figurer parmi
/// les fenêtres, et refuse un Uw.
#[test]
fn ouverture_libre_sans_menuiserie() {
    let mut t = T::new();
    let (bottom, living) = (t.bottom.clone(), t.living.clone());
    let full = runs(&t.report(), &bottom, &living)[0]["area_mm2"]
        .as_f64()
        .unwrap();
    let o = t.run(
        "opening.free.place",
        json!({"wall_id": bottom, "offset": 1000, "width": 1000, "height": 2000}),
    )["opening_id"]
        .clone();
    let r = t.report();
    assert_eq!(r["windows"], json!([]));
    let net = runs(&r, &bottom, &living)[0]["area_mm2"].as_f64().unwrap();
    assert!((full - net - 2_000_000.0).abs() < 1.0, "{full} {net}");
    let e = t
        .exec(
            "opening.set_thermal",
            json!({"opening_ids": [o], "uw": 1.3}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// Le rapport décrit l'état projeté : la cloison démolie ne sépare plus le séjour du garage.
#[test]
fn mur_demoli_absent() {
    let mut t = T::new();
    let (part, garage) = (t.partition.clone(), t.kitchen.clone());
    t.run(
        "room.set_heated",
        json!({"room_ids": [garage], "heated": false}),
    );
    let has = |r: &Value| {
        let walls = r["walls"].as_array().unwrap();
        walls.iter().any(|w| w["wall_id"] == json!(part))
    };
    assert!(has(&t.report()));
    t.run("phase.demolish", json!({"object_ids": [part]}));
    assert!(!has(&t.report()));
}

/// Un doublage partiel coupe le mur en deux portions, chacune avec ses couches.
#[test]
fn doublage_partiel() {
    let mut t = T::new();
    let (bottom, living) = (t.bottom.clone(), t.living.clone());
    let before = runs(&t.report(), &bottom, &living)[0].clone();
    t.run(
        "lining.create",
        json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 80, "board": 13,
            "from": 0, "to": 1500}),
    );
    let r = t.report();
    let parts = runs(&r, &bottom, &living);
    assert_eq!(parts.len(), 2, "{parts:?}");
    assert_ne!(parts[0]["layers"], parts[1]["layers"]);
    assert_eq!(parts[1]["layers"], before["layers"]);
    let area = |v: &Value| v["area_mm2"].as_f64().unwrap();
    let sum: f64 = parts.iter().map(|p| area(p)).sum();
    assert!((sum - area(&before)).abs() < 2.0);
}

/// REQ-06, planchers : dalle sur terre-plein et toiture sans couches ; plancher isolé sous des
/// combles, avec son U ; étage chauffé au-dessus d'un garage et en porte-à-faux.
#[test]
fn req06_planchers_et_toitures() {
    let mut t = T::new();
    let (living, kitchen) = (t.living.clone(), t.kitchen.clone());
    let kinds = |r: &Value, room: &str| -> Vec<(String, f64)> {
        r["floors"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["room_id"] == room)
            .map(|f| {
                (
                    f["kind"].as_str().unwrap().to_owned(),
                    f["area_mm2"].as_f64().unwrap() / 1e6,
                )
            })
            .collect()
    };
    let near = |got: &[(String, f64)], want: &[(&str, f64)]| {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for ((k, a), (wk, wa)) in got.iter().zip(want) {
            assert_eq!(k, wk, "{got:?}");
            assert!((a - wa).abs() < 0.02, "{got:?}");
        }
    };
    let r = t.report();
    // Séjour 2,95 × 4 m, entre la cloison de 100 et le mur extérieur.
    near(
        &kinds(&r, &living),
        &[("ground_floor", 11.8), ("roof", 11.8)],
    );
    assert!(r["floors"][0]["boundary"].is_null());

    // Étage : même contour, prolongé de 1 m au sud (porte-à-faux), sans cloison.
    let up = t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.run(
        "wall.create",
        json!({"level_id": up, "points": [[-100, -1100], [5100, -1100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
    );
    let rooms = t.run("room.list", json!({"level_id": up}));
    let bed = rooms["rooms"][0]["room_id"].as_str().unwrap().to_owned();
    t.run(
        "room.set_heated",
        json!({"room_ids": [kitchen], "heated": false}),
    );
    let r = t.report();
    near(&kinds(&r, &living), &[("ground_floor", 11.8)]);
    // Garage de 1,95 × 4 m ; porte-à-faux de 1 m sur 5 m, l'épaisseur du mur du bas exclue.
    near(
        &kinds(&r, &bed),
        &[("low_floor", 7.8), ("low_floor", 4.0), ("roof", 25.0)],
    );
    let low: Vec<&Value> = r["floors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["kind"] == "low_floor")
        .collect();
    assert_eq!(low[0]["other_room_id"], json!(kitchen));
    assert_eq!(low[0]["boundary"], "unheated");
    assert_eq!(low[1]["boundary"], "exterior");
    assert_eq!(low[0]["thermal_data_missing"], true);

    // L'étage devient des combles perdus : plancher isolé, U flux ascendant.
    t.run("room.update", json!({"room_id": bed, "usage": "attic"}));
    let ty = t.run(
        "floortype.create",
        json!({"name": "Combles perdus", "layers": [
            {"material_id": "mineral_wool", "thickness": 300, "function": "insulation", "load_bearing": false},
            {"material_id": "plasterboard", "thickness": 13, "function": "finish", "load_bearing": true}
        ]}),
    )["floortype_id"]
        .clone();
    let slab = t.run("slab.list", json!({"level_id": up}))["slabs"][0]["slab_id"].clone();
    t.run("slab.update", json!({"slab_id": slab, "floortype_id": ty}));
    for (m, l) in [("mineral_wool", 0.04), ("plasterboard", 0.25)] {
        t.run(
            "material.set_thermal",
            json!({"material_id": m, "lambda_w_mk": l}),
        );
    }
    let r = t.report();
    near(
        &kinds(&r, &living),
        &[("ground_floor", 11.8), ("upper_floor", 11.8)],
    );
    assert_eq!(kinds(&r, &bed), []);
    let f = r["floors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["kind"] == "upper_floor")
        .unwrap();
    // 0,3 / 0,04 + 0,013 / 0,25 = 7,55 ; plus 0,10 de chaque côté : 7,75.
    assert_eq!(f["r_layers_m2k_w"], 7.55);
    assert_eq!(f["r_m2k_w"], 7.75);
    assert_eq!(f["u_w_m2k"], 0.13);
    assert_eq!(f["thermal_data_missing"], false);
}

/// Avertissements d'un code donné.
fn warned<'a>(r: &'a Value, code: &str) -> Vec<&'a Value> {
    r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["code"] == code)
        .collect()
}

/// Parois vers l'extérieur portées par une cloison donnée.
fn exterior<'a>(r: &'a Value, wall: &str) -> Vec<&'a Value> {
    r["walls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["wall_id"] == wall && w["boundary"] == "exterior")
        .collect()
}

/// Jonctions en T et angle hors de la grille de 100 mm : une cloison entre pièces chauffées n'a
/// aucune portion vers l'extérieur, où que tombe la cloison qui la touche.
#[test]
fn jonctions_de_cloisons_sans_exterieur() {
    for x in 0..10 {
        let mut t = T::new();
        let l0 = t.ws.docs[&t.doc].project.levels[0].id.to_string();
        let y = 1003.0 + 11.0 * f64::from(x);
        // Cloison de 73 en T sur la cloison de 100, puis un WC d'angle dans le séjour.
        let tee = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[3000, y], [5100, y]], "thickness": 73}),
        );
        let wc = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, y], [900.0 + y / 10.0, y], [900.0 + y / 10.0, -100]], "thickness": 73}),
        );
        let r = t.report();
        let mut inner = vec![t.partition.clone()];
        for w in [&tee, &wc] {
            for id in w["wall_ids"].as_array().unwrap() {
                inner.push(id.as_str().unwrap().to_owned());
            }
        }
        for id in &inner {
            assert!(
                r["walls"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|w| w["wall_id"] != json!(id)),
                "y = {y} : {:?}",
                exterior(&r, id)
            );
        }
        // Le mur du bas reste compté en dimensions intérieures, sans l'épaisseur des cloisons.
        let bottom = t.bottom.clone();
        let length: f64 = exterior(&r, &bottom)
            .iter()
            .map(|w| w["to"].as_f64().unwrap() - w["from"].as_f64().unwrap())
            .sum();
        assert!((4600.0..=5000.0).contains(&length), "{length}");
    }
}

/// Maison d'exemple : aucune cloison (moins de 100 mm) ne donne sur l'extérieur.
#[test]
fn maison_d_exemple_sans_cloison_exterieure() {
    let mut t = T::new();
    t.doc = t
        .reg
        .execute("sample.open", json!({"sample": "townhouse"}), &mut t.ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = t.report();
    let p = &t.ws.docs[&t.doc].project;
    let thin: Vec<String> = p
        .levels
        .iter()
        .flat_map(|l| &l.walls)
        .filter(|w| plancraft_geom::WallFrame::of(w, &p.wall_types).hi * 2.0 < 100.0)
        .map(|w| w.id.to_string())
        .collect();
    assert!(!thin.is_empty());
    for id in thin {
        assert!(exterior(&r, &id).is_empty(), "{:?}", exterior(&r, &id));
    }
}

fn floor_kinds(r: &Value, room: &str) -> Vec<(String, f64)> {
    r["floors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["room_id"] == room)
        .map(|f| {
            (
                f["kind"].as_str().unwrap().to_owned(),
                (f["area_mm2"].as_f64().unwrap() / 1e4).round() / 100.0,
            )
        })
        .collect()
}

/// Sans plancher saisi, le plancher bas reste dans le rapport, avec sa donnée manquante.
#[test]
fn plancher_bas_non_saisi() {
    let mut t = T::new();
    let living = t.living.clone();
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    let slabs = t.run("slab.list", json!({"level_id": l0}))["slabs"].clone();
    for s in slabs.as_array().unwrap() {
        t.run("slab.delete", json!({"slab_id": s["slab_id"]}));
    }
    let r = t.report();
    assert_eq!(
        floor_kinds(&r, &living),
        [("ground_floor".to_owned(), 11.8), ("roof".to_owned(), 11.8)]
    );
    let f = &r["floors"][0];
    assert!(f.get("slab_id").is_none());
    assert_eq!(f["thermal_data_missing"], true);
    assert!(warned(&r, "thermal_data_missing")
        .iter()
        .any(|w| w["params"]["room_id"] == json!(living)));
}

/// Cave dont un mur a disparu : le plancher au-dessus ne compte qu'une fois.
#[test]
fn cave_ouverte_comptee_une_fois() {
    let mut t = T::new();
    let (living, kitchen) = (t.living.clone(), t.kitchen.clone());
    let cellar = t.run(
        "level.create",
        json!({"name": "Cave", "kind": "cellar", "elevation": -2500, "storey_height": 2500, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    let walls = t.run(
        "wall.create",
        json!({"level_id": cellar, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
    );
    let want = |a: f64| vec![("low_floor".to_owned(), a), ("roof".to_owned(), a)];
    // Sans usage, une pièce d'un niveau de cave n'est pas chauffée.
    let r = t.report();
    assert_eq!(floor_kinds(&r, &living), want(11.8));
    assert_eq!(floor_kinds(&r, &kitchen), want(7.8));
    t.run("edit.delete", json!({"ids": [walls["wall_ids"][0]]}));
    let r = t.report();
    assert_eq!(floor_kinds(&r, &living), want(11.8));
    assert_eq!(floor_kinds(&r, &kitchen), want(7.8));
}

/// U d'un plancher bas isolé sur cave (flux descendant, Rse = Rsi), puis toiture-terrasse isolée
/// (flux ascendant).
#[test]
fn plancher_bas_et_toiture_terrasse_isoles() {
    let mut t = T::new();
    let living = t.living.clone();
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    let cellar = t.run(
        "level.create",
        json!({"name": "Cave", "kind": "cellar", "elevation": -2500, "storey_height": 2500, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.run(
        "wall.create",
        json!({"level_id": cellar, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
    );
    let up = t.run(
        "level.create",
        json!({"name": "Terrasse", "kind": "storey", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.run(
        "slab.create",
        json!({"level_id": up, "polygon": [[0, 0], [5000, 0], [5000, 4000], [0, 4000]]}),
    );
    let ty = t.run(
        "floortype.create",
        json!({"name": "Dalle isolée", "layers": [
            {"material_id": "concrete", "thickness": 200, "function": "structure", "load_bearing": true},
            {"material_id": "eps", "thickness": 100, "function": "insulation", "load_bearing": false}
        ]}),
    )["floortype_id"]
        .clone();
    for l in [json!(l0), up] {
        let slabs = t.run("slab.list", json!({"level_id": l}))["slabs"].clone();
        for s in slabs.as_array().unwrap() {
            t.run(
                "slab.update",
                json!({"slab_id": s["slab_id"], "floortype_id": ty.clone()}),
            );
        }
    }
    for (m, l) in [("concrete", 2.0), ("eps", 0.04)] {
        t.run(
            "material.set_thermal",
            json!({"material_id": m, "lambda_w_mk": l}),
        );
    }
    let r = t.report();
    let of = |kind: &str| {
        r["floors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["kind"] == kind && f["room_id"] == json!(living))
            .unwrap_or_else(|| panic!("{kind} : {}", r["floors"]))
            .clone()
    };
    // 0,2 / 2 + 0,1 / 0,04 = 2,6 ; plus 0,17 de chaque côté : 2,94.
    let low = of("low_floor");
    assert_eq!(low["boundary"], "unheated");
    assert!(
        near(&low["r_m2k_w"], 2.94) && near(&low["u_w_m2k"], 0.34),
        "{low}"
    );
    // 2,6 + 0,10 + 0,04 = 2,74.
    let roof = of("flat_roof");
    assert_eq!(roof["boundary"], "exterior");
    assert!(
        near(&roof["r_m2k_w"], 2.74) && near(&roof["u_w_m2k"], 0.36),
        "{roof}"
    );
}

/// Vers un local non chauffé, la face opposée prend Rsi ; l'orientation suit la direction du nord.
#[test]
fn paroi_vers_non_chauffe_et_nord() {
    let mut t = T::new();
    let ty = t.insulate();
    let (part, garage, living) = (t.partition.clone(), t.kitchen.clone(), t.living.clone());
    t.run(
        "wall.set_type",
        json!({"wall_ids": [part], "walltype_id": ty}),
    );
    t.run(
        "room.set_heated",
        json!({"room_ids": [garage], "heated": false}),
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
    let doc = t.doc.clone();
    t.ws.docs.get_mut(&doc).unwrap().project.site.north_deg = Some(90.0);
    let r = t.report();
    let w = runs(&r, &part, &living);
    // 3,71 + 0,13 + 0,13.
    assert!(near(&w[0]["r_m2k_w"], 3.97), "{}", w[0]);
    assert!(near(&w[0]["u_w_m2k"], 0.25), "{}", w[0]);
    // L'est du plan est le nord.
    assert!(near(&w[0]["orientation_deg"], 0.0), "{}", w[0]);
}

/// Chaque rapport dit qu'il est indicatif et que ses résistances superficielles restent à vérifier.
#[test]
fn avertissements_du_rapport() {
    let mut t = T::new();
    let r = t.report();
    for code in ["thermal_indicative", "thermal_surface_unverified"] {
        let w = warned(&r, code);
        assert_eq!(w.len(), 1, "{code}");
        let key = w[0]["message_key"].as_str().unwrap();
        for lang in ["fr", "en"] {
            let text = plancraft_commands::i18n::translate(lang, key, &Default::default());
            assert_ne!(text, key, "{lang}");
        }
    }
}

/// Une résistance donnée pour une épaisseur ne sert qu'à elle ; sans épaisseur, un avertissement
/// signale le matériau employé en plusieurs épaisseurs.
#[test]
fn resistance_liee_a_l_epaisseur() {
    let mut t = T::new();
    t.insulate();
    let (bottom, living) = (t.bottom.clone(), t.living.clone());
    t.run(
        "lining.create",
        json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 45, "board": 13}),
    );
    for m in ["concrete_block", "plasterboard"] {
        t.run(
            "material.set_thermal",
            json!({"material_id": m, "lambda_w_mk": 0.25}),
        );
    }
    let set = |t: &mut T, v: Value| {
        let mut v = v;
        v["material_id"] = json!("mineral_wool");
        t.run("material.set_thermal", v);
        let r = t.report();
        let layers: Vec<Value> = runs(&r, &bottom, &living)[0]["layers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["material_id"] == "mineral_wool")
            .map(|l| l["r_m2k_w"].clone())
            .collect();
        (layers, warned(&r, "thermal_resistance_thickness").len())
    };
    assert_eq!(
        set(&mut t, json!({"r_m2k_w": 3.4})),
        (vec![json!(3.4), json!(3.4)], 1)
    );
    assert_eq!(
        set(&mut t, json!({"r_m2k_w": 3.4, "r_thickness_mm": 120})),
        (vec![json!(3.4), Value::Null], 0)
    );
    let (r, n) = set(
        &mut t,
        json!({"r_m2k_w": 3.4, "r_thickness_mm": 120, "lambda_w_mk": 0.036}),
    );
    assert_eq!((r[0].clone(), n), (json!(3.4), 0));
    assert!(near(&r[1], 1.25), "{r:?}");
    // Une valeur absente reste, `null` l'efface.
    let (r, _) = set(&mut t, json!({"r_m2k_w": 3.5}));
    assert_eq!(r[0], json!(3.5));
    assert!(near(&r[1], 1.25), "{r:?}");
    let (r, _) = set(&mut t, json!({"r_m2k_w": null, "r_thickness_mm": null}));
    assert!(near(&r[0], 0.12 / 0.036), "{r:?}");
    set(&mut t, json!({"lambda_w_mk": null}));
    let kept = &t.ws.docs[&t.doc].project.thermal.materials;
    assert!(!kept.contains_key("mineral_wool"));
    // Bornes : unité oubliée, valeur infime, épaisseur nulle.
    for v in [
        json!({"lambda_w_mk": 35}),
        json!({"lambda_w_mk": 1e-320}),
        json!({"r_m2k_w": 3400}),
        json!({"r_thickness_mm": 0}),
    ] {
        let mut v = v;
        v["material_id"] = json!("mineral_wool");
        let e = t.exec("material.set_thermal", v).unwrap_err();
        assert_eq!(e.code, "invalid_input");
    }
    t.run(
        "material.set_thermal",
        json!({"material_id": "metal_stud", "lambda_w_mk": 50}),
    );
}

/// Une pièce non chauffée coupée en deux le reste des deux côtés, que son état soit donné ou
/// vienne de son usage ; l'annulation remet exactement les données d'avant.
#[test]
fn piece_coupee_garde_son_etat() {
    for given in [true, false] {
        let mut t = T::new();
        let garage = t.kitchen.clone();
        let l0 = t.ws.docs[&t.doc].project.levels[0].id;
        if given {
            t.run(
                "room.set_heated",
                json!({"room_ids": [garage], "heated": false}),
            );
        } else {
            t.run("room.update", json!({"room_id": garage, "usage": "garage"}));
        }
        let before = t.ws.docs[&t.doc].project.clone();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[3000, 1500], [5100, 1500]], "thickness": 100}),
        );
        let cold = |t: &mut T| {
            let r = t.report();
            let rooms = r["rooms"].as_array().unwrap();
            assert_eq!(rooms.len(), 3);
            rooms.iter().filter(|x| x["heated"] == false).count()
        };
        assert_eq!(cold(&mut t), 2);
        t.run("history.undo", json!({}));
        assert_eq!(t.ws.docs[&t.doc].project, before);
        t.run("history.redo", json!({}));
        assert_eq!(cold(&mut t), 2);
    }
}

/// Fenêtre de toit : Uw et Sw enregistrés, listée avec sa pièce, sa toiture et l'orientation de
/// son pan ; la toiture perd sa surface en plan. Au-dessus de combles, elle ne compte plus.
#[test]
fn req04_fenetre_de_toit() {
    let mut t = T::new();
    let living = t.living.clone();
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
    let find = |r: &Value| {
        let list = r["windows"].as_array().unwrap();
        list.iter().find(|w| w["opening_id"] == window).cloned()
    };
    let r = t.report();
    let w = find(&r).expect("fenêtre de toit");
    assert_eq!(w["thermal_data_missing"], true);
    assert!(warned(&r, "thermal_data_missing")
        .iter()
        .any(|w| w["params"]["opening_id"] == window));
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [window], "uw": 1.4, "sw": 0.3}),
    );
    let r = t.report();
    let w = find(&r).unwrap();
    assert!(near(&w["uw"], 1.4) && near(&w["sw"], 0.3), "{w}");
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [window], "sw": null}),
    );
    let kept = find(&t.report()).unwrap();
    assert!(near(&kept["uw"], 1.4) && kept.get("sw").is_none(), "{kept}");
    assert_eq!(w["roof_id"], roof);
    assert_eq!(w["room_id"], json!(living));
    assert!(w.get("wall_id").is_none() && w.get("kind").is_none());
    assert!(near(&w["area_mm2"], 780.0 * 1180.0), "{w}");
    // Pan sud.
    assert!(near(&w["orientation_deg"], 180.0), "{w}");
    let plan = 780.0 * 1180.0 * 40f64.to_radians().cos() / 1e6;
    let got = floor_kinds(&r, &living)[1].1;
    assert!((got - (11.8 - plan)).abs() < 0.011, "{got}");

    // À rotation ou à projection, fermée ou ouverte, elle compte comme une fixe (S15.8).
    let fixed = t.report();
    for operation in ["pivot", "top_hung"] {
        for open_deg in [0, 45] {
            t.run(
                "roof_window.update",
                json!({"window_id": window, "operation": operation, "open_deg": open_deg}),
            );
            assert_eq!(t.report(), fixed, "{operation} {open_deg}");
        }
    }

    // Deux fenêtres côte à côte : une ligne, deux surfaces, et la toiture en perd autant (S15.9).
    t.run(
        "roof_window.update",
        json!({"window_id": window, "columns": 2, "rows": 1, "gap_mm": 100}),
    );
    let r = t.report();
    assert!(near(&find(&r).unwrap()["area_mm2"], 2.0 * 780.0 * 1180.0));
    let got = floor_kinds(&r, &living)[1].1;
    assert!((got - (11.8 - 2.0 * plan)).abs() < 0.011, "{got}");

    // Une verrière en deux travées reste un seul châssis (S15.14).
    t.run(
        "roof_window.update",
        json!({"window_id": window, "operation": "glazed_roof", "open_deg": 0}),
    );
    let r = t.report();
    assert!(near(&find(&r).unwrap()["area_mm2"], 780.0 * 1180.0));
    let got = floor_kinds(&r, &living)[1].1;
    assert!((got - (11.8 - plan)).abs() < 0.011, "{got}");

    // Un niveau de combles non chauffé s'intercale : la fenêtre n'éclaire plus le séjour.
    t.run(
        "room.set_heated",
        json!({"room_ids": [living], "heated": false}),
    );
    assert!(find(&t.report()).is_none());
}

/// S15.9 : un groupe de fenêtres de toit à cheval sur plusieurs pièces donne les mêmes surfaces que
/// ses fenêtres posées une à une ; la part au-dessus d'une pièce non chauffée ne compte pas.
#[test]
fn groupe_de_fenetres_de_toit_a_cheval() {
    // Pièces de 1 000 de large environ, puis abscisses des fenêtres et pièce non chauffée.
    let cases: [(&[f64], Option<f64>, usize); 4] = [
        (&[500.0, 1500.0, 2500.0, 3500.0, 4500.0], None, 5),
        (&[500.0, 1500.0], Some(1500.0), 1),
        (&[500.0, 1500.0], None, 2),
        (&[2500.0, 3500.0, 4500.0], Some(3500.0), 2),
    ];
    for (xs, cold, lines) in cases {
        let mut seen = Vec::new();
        for grouped in [false, true] {
            let mut t = T::new();
            let l0 = t.ws.docs[&t.doc].project.levels[0].id;
            for x in [1000, 2000, 4000] {
                t.run(
                    "wall.create",
                    json!({"level_id": l0, "points": [[x, -100], [x, 4100]], "thickness": 100}),
                );
            }
            let rooms = t.run("room.list", json!({}))["rooms"].clone();
            assert_eq!(rooms.as_array().unwrap().len(), 5);
            if let Some(cold) = cold {
                let at = |r: &&Value| {
                    let ring = r["polygon"][0].as_array().unwrap();
                    let xs = ring.iter().map(|q| q[0].as_f64().unwrap());
                    xs.clone().fold(f64::MAX, f64::min) < cold && xs.fold(f64::MIN, f64::max) > cold
                };
                let id = rooms.as_array().unwrap().iter().find(at).unwrap()["room_id"].clone();
                t.run(
                    "room.set_heated",
                    json!({"room_ids": [id], "heated": false}),
                );
            }
            let roof = t.run(
                "roof.generate",
                json!({"level_id": l0, "shape": "gable", "pitch_deg": 40, "ridge_direction_deg": 0}),
            )["roof_id"]
                .clone();
            let mut place = |x: f64, extra: Value| {
                let mut w = json!({"roof_id": roof, "plane_id": 0, "position": [x, 1000], "width_mm": 550, "height_mm": 780});
                w.as_object_mut()
                    .unwrap()
                    .extend(extra.as_object().unwrap().clone());
                t.run("roof_window.place", w)["window_id"].clone()
            };
            if grouped {
                let middle = xs.iter().sum::<f64>() / xs.len() as f64;
                place(middle, json!({"columns": xs.len(), "gap_mm": 450}));
            } else {
                xs.iter().for_each(|x| drop(place(*x, json!({}))));
            }
            let r = t.report();
            let mut areas: Vec<(String, String)> = r["windows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| (w["room_id"].to_string(), w["area_mm2"].to_string()))
                .collect();
            areas.sort();
            assert_eq!(areas.len(), lines, "{xs:?} {grouped}");
            assert!(areas.iter().all(|a| a.1 == "429000.0"), "{areas:?}");
            // Uw manquant : dit une fois par objet.
            let ids: std::collections::BTreeSet<_> = (r["windows"].as_array().unwrap().iter())
                .map(|w| w["opening_id"].to_string())
                .collect();
            let told = warned(&r, "thermal_data_missing");
            let told = told
                .iter()
                .filter(|w| w["params"].get("opening_id").is_some());
            assert_eq!(told.count(), ids.len());
            let floors: Vec<_> = (r["floors"].as_array().unwrap().iter())
                .map(|f| (f["kind"].to_string(), f["area_mm2"].to_string()))
                .collect();
            seen.push((areas.into_iter().map(|a| a.1).collect::<Vec<_>>(), floors));
        }
        assert_eq!(seen[0], seen[1], "{xs:?}");
    }
}

/// Baie à cheval sur la fin d'un doublage : déduite de chaque portion à proportion, listée une fois.
#[test]
fn baie_a_cheval_sur_deux_portions() {
    let mut t = T::new();
    let (bottom, living) = (t.bottom.clone(), t.living.clone());
    t.run(
        "window.place",
        json!({"wall_id": bottom, "offset": 1000, "width": 1000, "height": 1000, "sill": 950, "kind": "double"}),
    );
    t.run(
        "lining.create",
        json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 80, "board": 13,
            "from": 0, "to": 1400}),
    );
    let r = t.report();
    assert_eq!(r["windows"].as_array().unwrap().len(), 1);
    let h = t.ws.docs[&t.doc].project.levels[0].walls[0].height;
    for w in runs(&r, &bottom, &living) {
        let (a, b) = (w["from"].as_f64().unwrap(), w["to"].as_f64().unwrap());
        let hole = (b.min(2000.0) - a.max(1000.0)) * 1000.0;
        let net = w["area_mm2"].as_f64().unwrap();
        assert!((net - ((b - a) * h - hole)).abs() < 2.0, "{w}");
    }
}

/// Mur accolé dessiné devant la façade (contre-cloison collée, à 20 ou à 120 mm) : une seule paroi
/// de la même surface, avec les couches des deux murs, et la fenêtre de la façade comptée une fois.
#[test]
fn contre_cloison_dessinee_comme_un_mur() {
    for gap in [0.0, 20.0, 120.0] {
        for flip in [false, true] {
            let mut t = T::new();
            t.insulate();
            let (bottom, living) = (t.bottom.clone(), t.living.clone());
            let l0 = t.ws.docs[&t.doc].project.levels[0].id;
            let window = t.run(
                "window.place",
                json!({"wall_id": bottom, "offset": 1000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
            )["opening_id"]
                .clone();
            t.run(
                "opening.set_thermal",
                json!({"opening_ids": [window], "uw": 1.3}),
            );
            for (m, l) in [
                ("concrete_block", 1.0),
                ("mineral_wool", 0.035),
                ("plasterboard", 0.25),
                ("brick", 0.5),
                ("air", 0.1),
            ] {
                t.run(
                    "material.set_thermal",
                    json!({"material_id": m, "lambda_w_mk": l}),
                );
            }
            let r = t.report();
            let before = runs(&r, &bottom, &living)[0].clone();
            let area = |v: &Value| v["area_mm2"].as_f64().unwrap();
            // Face intérieure de la façade, à l'intérieur de la pièce.
            let ty = t.run(
                "walltype.create",
                json!({"name": "Brique", "layers": [
                    {"material_id": "brick", "thickness": 60, "function": "structure", "load_bearing": true},
                    {"material_id": "plasterboard", "thickness": 13, "function": "finish", "load_bearing": false}
                ]}),
            )["walltype_id"]
                .clone();
            let face = {
                let p = &t.ws.docs[&t.doc].project;
                let room = p.levels[0]
                    .rooms
                    .iter()
                    .find(|r| r.id.to_string() == living);
                let ring = &room.unwrap().polygon[0];
                ring.iter().map(|q| q[1]).fold(f64::MAX, f64::min)
            };
            let y = face + gap + 36.5;
            let mut points = [[-100.0, y], [3000.0, y]];
            if flip {
                points.reverse();
            }
            let front = t.run(
                "wall.create",
                json!({"level_id": l0, "points": points, "thickness": 73}),
            )["wall_ids"][0]
                .clone();
            t.run(
                "wall.set_type",
                json!({"wall_ids": [front], "walltype_id": ty}),
            );
            let r = t.report();
            let living = {
                let p = &t.ws.docs[&t.doc].project;
                let rooms = p.levels[0].rooms.iter();
                let big = rooms.filter(|r| r.polygon[0].iter().all(|q| q[0] < 3000.0));
                big.max_by(|a, b| {
                    let h = |r: &plancraft_model::Room| {
                        r.polygon[0].iter().map(|q| q[1]).fold(0.0, f64::max)
                    };
                    h(a).total_cmp(&h(b))
                })
                .unwrap()
                .id
                .to_string()
            };
            let w = runs(&r, front.as_str().unwrap(), &living);
            assert_eq!(w.len(), 1, "jeu {gap} : {}", r["walls"]);
            let w = w[0];
            assert_eq!(w["boundary"], "exterior");
            assert_eq!(w["behind_wall_ids"], json!([bottom]));
            assert!(runs(&r, &bottom, &living).is_empty());
            assert!(
                (area(w) - area(&before)).abs() < 0.03 * area(&before),
                "{w}"
            );
            // Couches de la face droite vers la face gauche ; le froid est au sud.
            let mut names: Vec<&str> = w["layers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| l["material_id"].as_str().unwrap())
                .collect();
            if w["side"] == "right" {
                names.reverse();
            }
            let mut want = vec!["concrete_block", "mineral_wool", "plasterboard"];
            if gap > 0.0 {
                want.push("air");
            }
            let own = if flip {
                ["plasterboard", "brick"]
            } else {
                ["brick", "plasterboard"]
            };
            want.extend(own);
            assert_eq!(names, want, "jeu {gap}, inversé {flip}");
            let sum = 0.2 + 0.12 / 0.035 + 2.0 * 0.013 / 0.25 + 0.06 / 0.5 + gap / 1000.0 / 0.1;
            assert!(
                (w["r_layers_m2k_w"].as_f64().unwrap() - sum).abs() < 0.006,
                "{w}"
            );
            assert!(near(&w["orientation_deg"], 180.0), "{w}");
            let list = r["windows"].as_array().unwrap();
            assert_eq!(list.len(), 1, "jeu {gap} : {list:?}");
            assert_eq!(list[0]["opening_id"], window);
            assert_eq!(list[0]["wall_id"], json!(bottom));
            assert_eq!(list[0]["room_id"], json!(living));
            assert!(near(&list[0]["area_mm2"], 1_500_000.0));

            // Trou dans la contre-cloison en face de la fenêtre : la surface nette ne change pas.
            let net = area(w);
            let offset = if flip { 900.0 } else { 1000.0 };
            t.run(
                "opening.free.place",
                json!({"wall_id": front, "offset": offset, "width": 1200, "height": 1250, "sill": 950}),
            );
            let r = t.report();
            let w = runs(&r, front.as_str().unwrap(), &living);
            assert!((area(w[0]) - net).abs() < 2.0, "{} {net}", w[0]);
            assert_eq!(r["windows"].as_array().unwrap().len(), 1);
        }
    }
}

/// Parois et menuiseries du côté sud, en m² : lignes de murs, puis menuiseries.
fn south(r: &Value) -> (f64, f64) {
    let sum = |key: &str| -> f64 {
        r[key]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["orientation_deg"] == 180.0)
            .map(|w| w["area_mm2"].as_f64().unwrap() / 1e6)
            .sum()
    };
    (sum("walls"), sum("windows"))
}

/// Une façade sud de 5 × 2,70 m garde ses 13,5 m², baies comprises, quel que soit le mur dessiné
/// devant : hauteur, longueur, jeu, sens, trou libre, porte ou fenêtre.
#[test]
fn surface_gardee_quel_que_soit_le_mur_de_devant() {
    for height in [600.0_f64, 1200.0, 2700.0] {
        for (x0, x1) in [(-100.0, 5100.0), (1000.0, 2000.0), (3300.0, 800.0)] {
            for gap in [0.0, 120.0] {
                for hole in ["", "opening.free.place", "door.place", "window.place"] {
                    for window in [false, true] {
                        let mut t = T::new();
                        let l0 = t.ws.docs[&t.doc].project.levels[0].id;
                        let (bottom, part) = (t.bottom.clone(), t.partition.clone());
                        t.run("edit.delete", json!({"ids": [part]}));
                        if window {
                            t.run(
                                "window.place",
                                json!({"wall_id": bottom, "offset": 1300, "width": 800, "height": 1250, "sill": 300, "kind": "double"}),
                            );
                        }
                        let y = gap + 50.0;
                        let front = t.run(
                            "wall.create",
                            json!({"level_id": l0, "points": [[x0, y], [x1, y]], "thickness": 100, "height": height}),
                        )["wall_ids"][0]
                            .clone();
                        if !hole.is_empty() {
                            let mut input = json!({"wall_id": front, "offset": 200, "width": 700, "height": height.min(2100.0) - 100.0});
                            match hole {
                                "door.place" => input["kind"] = json!("swing"),
                                "window.place" => {
                                    input["kind"] = json!("double");
                                    input["sill"] = json!(50);
                                }
                                _ => {}
                            }
                            t.run(hole, input);
                        }
                        let r = t.report();
                        let (walls, panes) = south(&r);
                        let case = format!("{height} {x0}..{x1} {gap} {hole} {window}");
                        assert!(
                            (walls + panes - 13.5).abs() < 0.02,
                            "{case} : {walls} + {panes}"
                        );
                        // La façade pleine cache la porte ou la fenêtre du mur de devant.
                        let want = if window { 1.0 } else { 0.0 };
                        assert!((panes - want).abs() < 0.001, "{case} : {panes}");
                    }
                }
            }
        }
    }
}

/// Muret devant la façade : les deux murs comptent sur sa hauteur, la façade seule au-dessus.
#[test]
fn mur_de_devant_plus_bas() {
    // (y, hauteur) : dedans à 100 mm, puis dehors à 200 mm.
    for (y, h) in [(150.0, 1200.0), (-450.0, 600.0)] {
        let mut t = T::new();
        let l0 = t.ws.docs[&t.doc].project.levels[0].id;
        let (bottom, part) = (t.bottom.clone(), t.partition.clone());
        t.run("edit.delete", json!({"ids": [part]}));
        let front = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, y], [5100, y]], "thickness": 100, "height": h}),
        )["wall_ids"][0]
            .clone();
        let r = t.report();
        let area = |both: bool| -> Vec<f64> {
            r["walls"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|w| w["orientation_deg"] == 180.0)
                .filter(|w| w["behind_wall_ids"].as_array().unwrap().is_empty() != both)
                .map(|w| {
                    let wall = if both && y > 0.0 {
                        &front
                    } else {
                        &json!(bottom)
                    };
                    assert_eq!(w["wall_id"], *wall, "{w}");
                    let n = w["layers"].as_array().unwrap().len();
                    assert_eq!(n, if both { 3 } else { 1 });
                    w["area_mm2"].as_f64().unwrap() / 1e3
                })
                .collect()
        };
        let (both, alone) = (area(true), area(false));
        assert_eq!(both.len(), 1);
        assert_eq!(alone.len(), 1);
        assert!((both[0] - 5.0 * h).abs() < 1.0, "{both:?}");
        assert!((alone[0] - 5.0 * (2700.0 - h)).abs() < 1.0, "{alone:?}");
    }
}

/// Deux vraies fenêtres face à face : une seule menuiserie, celle du côté froid ; ce qui dépasse
/// de la fenêtre de devant donne sur la façade pleine.
#[test]
fn deux_fenetres_face_a_face() {
    let mut t = T::new();
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    let (bottom, part) = (t.bottom.clone(), t.partition.clone());
    t.run("edit.delete", json!({"ids": [part]}));
    let front = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[-100, 50], [5100, 50]], "thickness": 100}),
    )["wall_ids"][0]
        .clone();
    let mut place = |wall: &Value, width: f64| {
        t.run(
            "window.place",
            json!({"wall_id": wall, "offset": 1000, "width": width, "height": 1250, "sill": 950, "kind": "double"}),
        )["opening_id"]
            .clone()
    };
    let outer = place(&json!(bottom), 1200.0);
    place(&front, 1400.0);
    let r = t.report();
    let list = r["windows"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0]["opening_id"], outer);
    assert!(near(&list[0]["area_mm2"], 1_500_000.0));
    let (walls, panes) = south(&r);
    assert!((walls + panes - 13.5).abs() < 0.01, "{walls} {panes}");
}

/// Extension attenante démolie (existante, ou neuve et donc retirée du projet), effacée du dessin, ou
/// déjà ouverte puis démolie : son mur commun redevient une façade, et le rapport le dit.
#[test]
fn extension_demolie() {
    for case in ["existing", "new", "effacée", "ouverte puis démolie"] {
        let mut t = T::new();
        let l0 = t.ws.docs[&t.doc].project.levels[0].id;
        let side = t.ws.docs[&t.doc].project.levels[0].walls[1].id.to_string();
        let room = t.kitchen.clone();
        let before = runs(&t.report(), &side, &room)[0]["area_mm2"].clone();
        let ext = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[5100, -100], [8000, -100], [8000, 4100], [5100, 4100]], "thickness": 200}),
    )["wall_ids"]
        .clone();
        let up = t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
        t.run(
        "wall.create",
        json!({"level_id": up, "points": [[-100, -100], [8000, -100], [8000, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
    );
        let r = t.report();
        assert!(runs(&r, &side, &room).is_empty());
        assert!(warned(&r, "thermal_room_open").is_empty());
        match case {
            "effacée" => {
                t.run("edit.delete", json!({"ids": ext}));
            }
            "ouverte puis démolie" => {
                t.run(
                    "phase.set",
                    json!({"object_ids": ext, "created": "existing"}),
                );
                t.run("edit.delete", json!({"ids": [ext[1]]}));
                assert_eq!(warned(&t.report(), "thermal_room_unclosed").len(), 1);
                t.run("phase.demolish", json!({"object_ids": [ext[0], ext[2]]}));
            }
            created => {
                t.run("phase.set", json!({"object_ids": ext, "created": created}));
                t.run("phase.demolish", json!({"object_ids": ext}));
            }
        }
        let r = t.report();
        let w = runs(&r, &side, &room);
        assert_eq!(w.len(), 1, "{}", r["walls"]);
        assert_eq!(w[0]["boundary"], "exterior");
        assert_eq!(w[0]["area_mm2"], before);
        assert_eq!(warned(&r, "thermal_room_open").len(), 1);
        assert_eq!(r["rooms"].as_array().unwrap().len(), 3);
        // L'étage conservé est en porte-à-faux au-dessus de l'extension.
        let bed = r["rooms"][2]["room_id"].as_str().unwrap();
        let kinds = floor_kinds(&r, bed);
        let low: f64 = kinds
            .iter()
            .filter(|(k, _)| k == "low_floor")
            .map(|(_, a)| a)
            .sum();
        assert!((low - 2.7 * 4.0).abs() < 0.3, "{kinds:?}");
        assert!(warned(&r, "thermal_room_unclosed").is_empty(), "{case}");
    }
}

/// Extension effacée dans un angle de la maison (deux murs communs) : dehors aussi.
#[test]
fn extension_effacee_dans_un_angle() {
    let mut t = T::new();
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[5100, 4100], [9000, 4100], [9000, 9000], [5100, 9000]], "closed": true, "thickness": 200}),
    );
    let before = t.report();
    let ext = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[5100, 9000], [-100, 9000], [-100, 4100]], "thickness": 200}),
    )["wall_ids"]
        .clone();
    assert_eq!(t.report()["rooms"].as_array().unwrap().len(), 4);
    t.run("edit.delete", json!({"ids": ext}));
    let r = t.report();
    assert_eq!(r["walls"], before["walls"]);
    assert_eq!(r["floors"], before["floors"]);
    assert_eq!(warned(&r, "thermal_room_open").len(), 1);
}

/// Garage effacé entre trois murs de la maison : sa pièce, non chauffée, reste comptée, et le rapport
/// le dit.
#[test]
fn garage_efface_dans_le_creux_d_un_u() {
    let mut t = T::new();
    let level = t.run(
        "level.create",
        json!({"name": "Annexe", "kind": "storey", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.run(
        "wall.create",
        json!({"level_id": level, "closed": true, "thickness": 200, "points": [
            [-100, -100], [11300, -100], [11300, 6000], [7200, 6000],
            [7200, 2000], [4000, 2000], [4000, 6000], [-100, 6000]]}),
    );
    let front = t.run(
        "wall.create",
        json!({"level_id": level, "points": [[4000, 6000], [7200, 6000]], "thickness": 200}),
    )["wall_ids"]
        .clone();
    let garage = t.run("room.list", json!({}))["rooms"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()["room_id"]
        .clone();
    t.run("room.update", json!({"room_id": garage, "usage": "garage"}));
    assert!(warned(&t.report(), "thermal_room_unclosed").is_empty());
    t.run("edit.delete", json!({"ids": front}));
    let r = t.report();
    let w = warned(&r, "thermal_room_unclosed");
    assert_eq!(w.len(), 1, "{}", r["warnings"]);
    assert_eq!(w[0]["params"]["room_id"], garage);
}

/// Jeu dans le tracé (un mur raccourci) : la pièce reste comptée. Niveau sans aucun mur (pièces
/// importées seules) : la pièce compte pour ses planchers.
#[test]
fn jeu_de_trace_et_piece_sans_murs() {
    let mut t = T::new();
    let (living, kitchen) = (t.living.clone(), t.kitchen.clone());
    let full = t.report();
    let level = &mut t.ws.docs.get_mut(&t.doc).unwrap().project.levels[0];
    level.walls[1].start[1] += 400.0;
    for r in &mut level.rooms {
        if r.id.to_string() == kitchen {
            r.state = plancraft_model::RoomState::NotClosed;
        }
    }
    let r = t.report();
    assert_eq!(warned(&r, "thermal_room_unclosed").len(), 1);
    assert!(warned(&r, "thermal_room_open").is_empty());
    assert_eq!(floor_kinds(&r, &kitchen), floor_kinds(&full, &kitchen));

    let level = &mut t.ws.docs.get_mut(&t.doc).unwrap().project.levels[0];
    level.walls.clear();
    for r in &mut level.rooms {
        r.state = plancraft_model::RoomState::NotClosed;
    }
    let r = t.report();
    assert_eq!(r["walls"], json!([]));
    assert_eq!(warned(&r, "thermal_room_unclosed").len(), 2);
    for room in [&living, &kitchen] {
        assert_eq!(floor_kinds(&r, room), floor_kinds(&full, room));
    }
}

/// Pièce chauffée déjà ouverte dans le dessin (un mur du tour manque) : elle reste dans le bilan,
/// avec un avertissement ; la même ouverture par une démolition la met dehors.
#[test]
fn piece_ouverte_dans_le_dessin() {
    let mut t = T::new();
    let (bottom, living, kitchen) = (t.bottom.clone(), t.living.clone(), t.kitchen.clone());
    let side = t.ws.docs[&t.doc].project.levels[0].walls[1].id;
    let full = t.report();
    t.run("edit.delete", json!({"ids": [side]}));
    let r = t.report();
    let area = |r: &Value, room: &str| runs(r, &bottom, room)[0]["area_mm2"].clone();
    assert_eq!(area(&r, &kitchen), area(&full, &kitchen));
    assert_eq!(area(&r, &living), area(&full, &living));
    assert_eq!(floor_kinds(&r, &kitchen), floor_kinds(&full, &kitchen));
    let w = warned(&r, "thermal_room_unclosed");
    assert_eq!(w.len(), 1, "{}", r["warnings"]);
    assert_eq!(w[0]["params"]["room_id"], json!(kitchen));
    assert!(warned(&r, "thermal_room_open").is_empty());

    t.run("history.undo", json!({}));
    t.run(
        "phase.set",
        json!({"object_ids": [side], "created": "existing"}),
    );
    t.run("phase.demolish", json!({"object_ids": [side]}));
    let r = t.report();
    assert!(runs(&r, &bottom, &kitchen).is_empty());
    assert_eq!(warned(&r, "thermal_room_open").len(), 1);
    assert!(warned(&r, "thermal_room_unclosed").is_empty());
}

/// Lucarne pendante (S15.6) : le mur prolongé jusqu'à elle compte avec sa façade, baie comprise ;
/// la porte-fenêtre qui monte au-dessus du mur garde toute sa surface.
#[test]
fn facade_prolongee_jusqu_a_une_lucarne_pendante() {
    for front in [false, true] {
        let mut t = T::new();
        let l0 = t.ws.docs[&t.doc].project.levels[0].id;
        let part = t.partition.clone();
        t.run("edit.delete", json!({"ids": [part]}));
        if front {
            t.run(
                "wall.create",
                json!({"level_id": l0, "points": [[-100, 50], [5100, 50]], "thickness": 100, "height": 1000}),
            );
        }
        let roof = t.run(
            "roof.generate",
            json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0}),
        )["roof_id"]
            .clone();
        let (walls, panes) = south(&t.report());
        t.run(
            "dormer.create",
            json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [2500, 0],
                "width_mm": 1600, "height_mm": 1200, "placement": "hanging",
                "bay": {"kind": "window", "width_mm": 900, "height_mm": 1500, "sill_mm": 2000}}),
        );
        let p = &t.ws.docs[&t.doc].project;
        let up: f64 = plancraft_geom::roof::level_rises(p, &p.levels[0])
            .iter()
            .map(|r| plancraft_geom::wall_roof::area(&r.outline) / 1e6)
            .sum();
        assert!(up > 1.0, "{up}");
        let (walls2, panes2) = south(&t.report());
        assert!((panes2 - panes - 0.9 * 1.5).abs() < 1e-3, "{panes2}");
        let got = walls2 + panes2 - walls - panes;
        assert!((got - up).abs() < 0.02, "{front} : {got} {up}");
    }
}

/// Garage non chauffé accolé avec son propre mur : la paroi de la maison donne sur le garage là où
/// il est, sur l'extérieur au-delà ; rien ne se perd.
#[test]
fn garage_accole_avec_son_mur() {
    for (gap, depth) in [
        (0.0, 4100.0),
        (20.0, 4100.0),
        (20.0, 2000.0),
        (20.0, 6000.0),
        (100.0, 4100.0),
    ] {
        let mut t = T::new();
        let l0 = t.ws.docs[&t.doc].project.levels[0].id;
        let side = t.ws.docs[&t.doc].project.levels[0].walls[1].id.to_string();
        let room = t.kitchen.clone();
        let before: f64 = runs(&t.report(), &side, &room)
            .iter()
            .map(|w| w["area_mm2"].as_f64().unwrap())
            .sum();
        let x = 5300.0 + gap;
        let own = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[x, -100], [8000, -100], [8000, depth], [x, depth]], "closed": true, "thickness": 200}),
        );
        let garage = t.ws.docs[&t.doc].project.levels[0]
            .rooms
            .iter()
            .find(|r| r.polygon[0].iter().any(|q| q[0] > 7000.0))
            .unwrap()
            .id;
        t.run("room.update", json!({"room_id": garage, "usage": "garage"}));
        let r = t.report();
        let got = runs(&r, &side, &room);
        let sum = |b: &str| -> f64 {
            got.iter()
                .filter(|w| w["boundary"] == b)
                .map(|w| w["area_mm2"].as_f64().unwrap())
                .sum()
        };
        let (cold, out) = (sum("unheated"), sum("exterior"));
        assert!(
            (cold + out - before).abs() < 10.0,
            "{gap} {depth} : {got:?}"
        );
        let height = t.ws.docs[&t.doc].project.levels[0].walls[0].height;
        if depth > 4000.0 {
            assert!(out < 0.2 * 1e3 * height + 1.0, "{gap} {depth} : {got:?}");
        } else {
            assert!((cold / height - 1900.0).abs() < 201.0, "{got:?}");
        }
        for w in got.iter().filter(|w| w["boundary"] == "unheated") {
            assert_eq!(w["other_room_id"], json!(garage));
            assert_eq!(w["thermal_data_missing"], true);
            let own = own["wall_ids"].as_array().unwrap();
            assert!(own.contains(&w["behind_wall_ids"][0]), "{w}");
        }
    }
}

/// Garage coupé en deux puis nouvelle part aménagée en chambre : elle devient chauffée, sauf si
/// l'état avait été donné à la main.
#[test]
fn garage_amenage_devient_chauffe() {
    for given in [false, true] {
        let mut t = T::new();
        let garage = t.kitchen.clone();
        let l0 = t.ws.docs[&t.doc].project.levels[0].id;
        t.run("room.update", json!({"room_id": garage, "usage": "garage"}));
        if given {
            t.run(
                "room.set_heated",
                json!({"room_ids": [garage], "heated": false}),
            );
        }
        let before = t.ws.docs[&t.doc].project.clone();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[3000, 2000], [5100, 2000]], "thickness": 100}),
        );
        let created: Vec<String> = t.ws.docs[&t.doc].project.levels[0]
            .rooms
            .iter()
            .map(|r| r.id.to_string())
            .filter(|id| {
                before.levels[0]
                    .rooms
                    .iter()
                    .all(|r| r.id.to_string() != *id)
            })
            .collect();
        assert_eq!(created.len(), 1);
        let heated = |t: &mut T, id: &str| {
            let r = t.report();
            let rooms = r["rooms"].as_array().unwrap();
            rooms.iter().find(|x| x["room_id"] == id).unwrap()["heated"].clone()
        };
        assert_eq!(heated(&mut t, &created[0]), false);
        t.run(
            "room.update",
            json!({"room_id": created[0], "usage": "bedroom"}),
        );
        assert_eq!(heated(&mut t, &created[0]), !given);
        assert_eq!(heated(&mut t, &garage), false);
        t.run("history.undo", json!({}));
        t.run("history.undo", json!({}));
        assert_eq!(t.ws.docs[&t.doc].project, before);
    }
}

/// Fenêtre de toit surtout au-dessus d'une pièce non chauffée : ni listée, ni déduite.
#[test]
fn fenetre_de_toit_a_peine_au_dessus_du_chauffe() {
    let mut t = T::new();
    let (living, kitchen) = (t.living.clone(), t.kitchen.clone());
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    let roof = t.run(
        "roof.generate",
        json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0}),
    )["roof_id"]
        .clone();
    t.run(
        "room.set_heated",
        json!({"room_ids": [kitchen], "heated": false}),
    );
    let before = floor_kinds(&t.report(), &living);
    t.run(
        "roof_window.place",
        json!({"roof_id": roof, "plane_id": 0, "position": [3100, 1000], "width_mm": 780, "height_mm": 980}),
    );
    let r = t.report();
    assert_eq!(r["windows"], json!([]));
    assert_eq!(floor_kinds(&r, &living), before);
}

/// Annulation et rétablissement des trois commandes.
#[test]
fn annuler_et_retablir() {
    let mut t = T::new();
    let (bottom, living) = (t.bottom.clone(), t.living.clone());
    let o = t.run(
        "window.place",
        json!({"wall_id": bottom, "offset": 1000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
    )["opening_id"]
        .clone();
    for (command, input) in [
        (
            "material.set_thermal",
            json!({"material_id": "eps", "r_m2k_w": 3.0, "r_thickness_mm": 100}),
        ),
        (
            "opening.set_thermal",
            json!({"opening_ids": [o], "uw": 1.3}),
        ),
        (
            "room.set_heated",
            json!({"room_ids": [living], "heated": false}),
        ),
    ] {
        let before = t.ws.docs[&t.doc].project.clone();
        t.run(command, input);
        let after = t.ws.docs[&t.doc].project.clone();
        assert_ne!(before, after, "{command}");
        t.run("history.undo", json!({}));
        assert_eq!(t.ws.docs[&t.doc].project, before, "{command}");
        t.run("history.redo", json!({}));
        assert_eq!(t.ws.docs[&t.doc].project, after, "{command}");
    }
}

/// #696 : ce que l'utilisateur dit de l'autre côté d'un mur, là où aucune pièce n'est dessinée.
#[test]
fn mur_mitoyen_ou_enterre() {
    let mut t = T::new();
    t.insulate();
    for (m, v) in [
        ("concrete_block", json!({"r_m2k_w": 0.23})),
        ("mineral_wool", json!({"lambda_w_mk": 0.035})),
        ("plasterboard", json!({"lambda_w_mk": 0.25})),
    ] {
        let mut input = v;
        input["material_id"] = json!(m);
        t.run("material.set_thermal", input);
    }
    let bottom = t.bottom.clone();
    let living = t.living.clone();
    t.run(
        "window.place",
        json!({"wall_id": bottom, "offset": 500, "width": 1200, "height": 1350, "kind": "double"}),
    );
    let mut told = |contact: &str| {
        t.run(
            "wall.update",
            json!({"wall_id": bottom, "contact": contact}),
        );
        let r = t.report();
        let line = runs(&r, &bottom, &living)[0].clone();
        assert_eq!(
            r["windows"][0]["boundary"], "exterior",
            "une fenêtre donne dehors"
        );
        assert_eq!(line["thermal_data_missing"], false);
        assert_eq!(line["r_layers_m2k_w"], 3.71);
        line
    };
    let out = told("open_air");
    assert_eq!(out["boundary"], "exterior");
    assert_eq!(out["r_m2k_w"], 3.88);
    let out = told("heated_building");
    assert_eq!(out["boundary"], "heated_building");
    assert!(out["u_w_m2k"].is_null() && out["r_m2k_w"].is_null());
    let out = told("ground");
    assert_eq!(out["boundary"], "ground");
    assert!(out["u_w_m2k"].is_null());
    let out = told("unheated_building");
    assert_eq!(out["boundary"], "unheated");
    assert!(out["other_room_id"].is_null());
    // Rse remplacée par Rsi : 3,71 + 0,13 + 0,13.
    assert_eq!(out["r_m2k_w"], 3.97);
    // Annuler remonte les choix un à un.
    for want in ["ground", "heated_building", "exterior"] {
        t.run("history.undo", json!({}));
        let r = t.report();
        assert_eq!(runs(&r, &bottom, &living)[0]["boundary"], want);
    }
}

/// #696 : une pièce dessinée derrière le mur l'emporte sur ce qui est dit ; un mur coupé garde son
/// contact des deux côtés, et deux murs qui diffèrent ne se réunissent pas.
#[test]
fn contact_piece_dessinee_et_coupe() {
    let mut t = T::new();
    let (kitchen, living) = (t.kitchen.clone(), t.living.clone());
    let (partition, bottom) = (t.partition.clone(), t.bottom.clone());
    t.run(
        "room.set_heated",
        json!({"room_ids": [kitchen], "heated": false}),
    );
    for w in [&partition, &bottom] {
        t.run(
            "wall.update",
            json!({"wall_id": w, "contact": "heated_building"}),
        );
    }
    let r = t.report();
    assert_eq!(runs(&r, &partition, &living)[0]["boundary"], "unheated");
    let other = t.run("wall.split", json!({"wall_id": bottom, "at": 1500}))["wall_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap().to_owned())
        .find(|w| *w != bottom)
        .unwrap();
    let r = t.report();
    for w in [&bottom, &other] {
        assert_eq!(runs(&r, w, &living)[0]["boundary"], "heated_building");
    }
    t.run(
        "wall.update",
        json!({"wall_id": other, "contact": "open_air"}),
    );
    let e = t
        .exec("wall.join", json!({"wall_ids": [bottom, other]}))
        .unwrap_err();
    assert_eq!(e.code, "walls_differ");
    let listed = t.run("wall.list", json!({}));
    let contacts: Vec<&Value> = listed["walls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| &w["contact"])
        .filter(|c| !c.is_null())
        .collect();
    assert!(!contacts.is_empty() && contacts.iter().all(|c| *c != "open_air"));
}

/// #696 : l'isolant d'un faux plafond compte là où il est, sous des combles comme sous un plancher
/// bas ; ailleurs le plancher garde sa ligne.
#[test]
fn faux_plafond_isole() {
    let mut t = T::new();
    let (living, kitchen) = (t.living.clone(), t.kitchen.clone());
    let l0 = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    t.run(
        "material.set_thermal",
        json!({"material_id": "mineral_wool", "lambda_w_mk": 0.04}),
    );
    // Sous une toiture que rien ne décrit : l'isolant se voit, la donnée manque encore.
    let made = t.run(
        "dropceiling.create",
        json!({"level_id": l0, "points": [[0, 0], [2950, 0], [2950, 2000], [0, 2000]], "height": 2000, "insulation": 200}),
    );
    let ceiling = made["ceiling_id"].clone();
    let lines = |r: &Value, room: &str, kind: &str| -> Vec<Value> {
        let all = r["floors"].as_array().unwrap().iter();
        all.filter(|f| f["room_id"] == room && f["kind"] == kind)
            .cloned()
            .collect()
    };
    let r = t.report();
    let roof = lines(&r, &living, "roof");
    assert_eq!(roof.len(), 2, "{roof:?}");
    assert_eq!(roof[0]["ceiling_id"], ceiling);
    assert_eq!(roof[0]["area_mm2"], 5.9e6);
    assert_eq!(roof[0]["layers"][0]["r_m2k_w"], 5.0);
    assert_eq!(roof[0]["thermal_data_missing"], true);
    assert!(roof[1]["ceiling_id"].is_null());

    // Des combles au-dessus, sans plancher dessiné : le faux plafond est toute la paroi.
    let up = t.run(
        "level.create",
        json!({"name": "Combles", "kind": "attic", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.run(
        "wall.create",
        json!({"level_id": up, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
    );
    let slab = t.run("slab.list", json!({"level_id": up}))["slabs"][0]["slab_id"].clone();
    let ty = t.run(
        "floortype.create",
        json!({"name": "Bois", "layers": [
            {"material_id": "osb", "thickness": 20, "function": "structure", "load_bearing": true}
        ]}),
    )["floortype_id"]
        .clone();
    t.run("slab.update", json!({"slab_id": slab, "floortype_id": ty}));
    t.run(
        "material.set_thermal",
        json!({"material_id": "osb", "lambda_w_mk": 0.2}),
    );
    let r = t.report();
    let high = lines(&r, &living, "upper_floor");
    assert_eq!(high.len(), 2, "{high:?}");
    assert_eq!(high[0]["r_layers_m2k_w"], 5.1);
    assert_eq!(high[1]["r_layers_m2k_w"], 0.1);
    assert_eq!(high[0]["slab_id"], slab);

    // Un second faux plafond isolé qui recouvre le premier : dit, et compté une seule fois.
    let overlap = |r: &Value| {
        let w = r["warnings"].as_array().unwrap();
        w.iter().any(|w| w["code"] == "thermal_ceilings_overlap")
    };
    assert!(!overlap(&r));
    t.run(
        "dropceiling.create",
        json!({"level_id": l0, "points": [[1000, 0], [2950, 0], [2950, 3000], [1000, 3000]], "height": 1700, "insulation": 100}),
    );
    let both = t.report();
    assert!(overlap(&both));
    let sum = |v: &[Value]| {
        v.iter()
            .map(|f| f["area_mm2"].as_f64().unwrap())
            .sum::<f64>()
    };
    assert_eq!(sum(&lines(&both, &living, "upper_floor")), sum(&high));
    t.run("history.undo", json!({}));

    // Épaisseur changée puis annulée ; un isolant qui ne tient pas est refusé.
    t.run(
        "dropceiling.update",
        json!({"ceiling_id": ceiling, "insulation": 0}),
    );
    assert_eq!(lines(&t.report(), &living, "upper_floor").len(), 1);
    t.run("history.undo", json!({}));
    let list = t.run("dropceiling.list", json!({}));
    assert_eq!(list["ceilings"][0]["insulation"], 200.0);
    let e = t
        .exec(
            "dropceiling.update",
            json!({"ceiling_id": ceiling, "insulation": 900}),
        )
        .unwrap_err();
    assert_eq!(e.code, "above_structural_ceiling");
    let e = t
        .exec(
            "dropceiling.update",
            json!({"ceiling_id": ceiling, "insulation": -1}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");

    // Plancher bas au-dessus d'une cave non chauffée : le faux plafond est celui de la cave.
    t.run(
        "room.set_heated",
        json!({"room_ids": [living, kitchen], "heated": false}),
    );
    let room = t.run("room.list", json!({"level_id": up}))["rooms"][0]["room_id"].clone();
    t.run(
        "room.set_heated",
        json!({"room_ids": [room], "heated": true}),
    );
    let r = t.report();
    let low = lines(&r, room.as_str().unwrap(), "low_floor");
    let with: Vec<&Value> = low.iter().filter(|f| f["ceiling_id"] == ceiling).collect();
    assert_eq!(with.len(), 1, "{low:?}");
    assert_eq!(with[0]["area_mm2"], 5.9e6);
    assert_eq!(with[0]["r_layers_m2k_w"], 5.1);
}
