//! Tests de la story S05.1 : détection des pièces (tableau « Vérification »).
//! REQ-12 (ouvertures libres) attend S03.6.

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
    fn ids(v: &Value) -> Vec<String> {
        v["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }
}

fn area(poly: &Value) -> f64 {
    let p: Vec<[f64; 2]> = serde_json::from_value(poly.clone()).unwrap();
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

fn bbox(outline: &Value) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for ring in outline.as_array().unwrap() {
        for q in ring.as_array().unwrap() {
            let (x, y) = (q[0].as_f64().unwrap(), q[1].as_f64().unwrap());
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
    }
    b
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

impl T {
    /// Pièce intérieure 5000 × 4000 : murs de 200 axés autour du rectangle intérieur.
    fn rect(&mut self) -> Vec<String> {
        let l0 = self.l0.clone();
        T::ids(&self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        ))
    }
    fn rooms(&mut self) -> Vec<Value> {
        self.run("room.list", json!({}))["rooms"]
            .as_array()
            .unwrap()
            .clone()
    }
}

fn region_area(r: &Value) -> f64 {
    let rings = r.as_array().unwrap();
    area(&rings[0]) - rings[1..].iter().map(area).sum::<f64>()
}

#[test]
fn req01_req08_req10_detection() {
    let mut t = T::new();
    t.rect();
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    let r = &rooms[0];
    assert_eq!(r["name"], json!("Pièce 1"));
    assert_eq!(r["state"], json!("closed"));
    assert_eq!(r["level_id"], json!(t.l0));
    assert_eq!(bbox(&json!([r["polygon"][0]])), [0.0, 0.0, 5000.0, 4000.0]);
    assert!(close(region_area(&r["polygon"]), 20_000_000.0));
}

#[test]
fn req02_mur_deplace_meme_identifiant() {
    let mut t = T::new();
    let w = t.rect();
    let id = t.rooms()[0]["room_id"].clone();
    // Le mur droit (x = 5100) et ses voisins suivent : on déplace le mur de 500 vers l'extérieur.
    t.run("wall.update", json!({"wall_id": w[0], "end": [5600, -100]}));
    t.run(
        "wall.update",
        json!({"wall_id": w[1], "start": [5600, -100], "end": [5600, 4100]}),
    );
    t.run(
        "wall.update",
        json!({"wall_id": w[2], "start": [5600, 4100]}),
    );
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0]["room_id"], id);
    assert_eq!(
        bbox(&json!([rooms[0]["polygon"][0]])),
        [0.0, 0.0, 5500.0, 4000.0]
    );
}

#[test]
fn req03_req04_division_fusion_et_annulation() {
    let mut t = T::new();
    t.rect();
    let id = t.rooms()[0]["room_id"].clone();
    t.run(
        "room.update",
        json!({"room_id": id, "name": "Séjour", "usage": "living"}),
    );
    // Cloison de 72/48 axée à x = 2036,5 : 2000 à gauche, 2927 à droite.
    let l0 = t.l0.clone();
    let p = T::ids(&t.run(
        "partition.create",
        json!({"level_id": l0, "points": [[2036.5, 0], [2036.5, 4000]]}),
    ));
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 2);
    let big = rooms.iter().find(|r| r["room_id"] == id).unwrap();
    assert_eq!(big["name"], json!("Séjour"));
    assert_eq!(
        bbox(&json!([big["polygon"][0]])),
        [2073.0, 0.0, 5000.0, 4000.0]
    );
    let small = rooms.iter().find(|r| r["room_id"] != id).unwrap();
    assert_eq!(small["name"], json!("Pièce 2"));
    assert!(close(region_area(&small["polygon"]), 2000.0 * 4000.0));
    // Annulation : une seule pièce, identifiant et nom d'origine.
    t.run("history.undo", json!({}));
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    assert_eq!(
        (rooms[0]["room_id"].clone(), rooms[0]["name"].clone()),
        (id.clone(), json!("Séjour"))
    );
    // Rétablir : mêmes pièces, mêmes identifiants.
    t.run("history.redo", json!({}));
    let again = t.rooms();
    assert_eq!(again.len(), 2);
    assert_eq!(again[1]["room_id"], small["room_id"]);
    // Fusion : la cloison supprimée, la plus grande garde son identifiant.
    t.run("wall.delete", json!({"wall_id": p[0]}));
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0]["room_id"], id);
    assert!(close(region_area(&rooms[0]["polygon"]), 20_000_000.0));
}

#[test]
fn req05_piece_non_fermee() {
    let mut t = T::new();
    let w = t.rect();
    let id = t.rooms()[0]["room_id"].clone();
    t.run("wall.delete", json!({"wall_id": w[1]}));
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0]["room_id"], id);
    assert_eq!(rooms[0]["state"], json!("not_closed"));
    // Mur remis : la pièce se referme avec son identifiant.
    t.run("history.undo", json!({}));
    assert_eq!(t.rooms()[0]["state"], json!("closed"));
}

/// WC fermé dessiné dans une pièce dont le tracé a un jeu : il devient une pièce à part, et la
/// grande garde son nom, son usage et le reste de son contour. Le jeu refermé, tout se ferme.
#[test]
fn req05_local_ferme_dans_une_piece_ouverte() {
    let mut t = T::new();
    let w = t.rect();
    let id = t.rooms()[0]["room_id"].clone();
    t.run(
        "room.update",
        json!({"room_id": id, "name": "Séjour", "usage": "living"}),
    );
    let l0 = t.l0.clone();
    t.run("wall.delete", json!({"wall_id": w[1]}));
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[5100, 500], [5100, 4100]], "thickness": 200}),
    );
    assert_eq!(t.rooms()[0]["state"], json!("not_closed"));
    // WC de 1000 × 1000 dans l'angle haut gauche, cloison de 100.
    let wc = T::ids(&t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[1050, 4100], [1050, 2950], [-100, 2950]], "thickness": 100}),
    ));
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 2);
    assert_eq!(rooms[0]["room_id"], id);
    assert_eq!(rooms[0]["name"], json!("Séjour"));
    assert_eq!(rooms[0]["usage"], json!("living"));
    assert_eq!(rooms[0]["state"], json!("not_closed"));
    assert!(close(region_area(&rooms[0]["polygon"]), 19_000_000.0));
    assert_eq!(rooms[1]["state"], json!("closed"));
    assert!(close(region_area(&rooms[1]["polygon"]), 1_000_000.0));
    // Le jeu refermé, les deux pièces sont fermées, sans l'emprise des cloisons.
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[5100, -100], [5100, 500]], "thickness": 200}),
    );
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 2);
    assert_eq!(rooms[0]["room_id"], id);
    assert_eq!(rooms[0]["state"], json!("closed"));
    assert!(close(region_area(&rooms[0]["polygon"]), 18_790_000.0));
    // WC effacé : une seule pièce, d'origine.
    t.run("edit.delete", json!({"ids": wc}));
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0]["room_id"], id);
    assert!(close(region_area(&rooms[0]["polygon"]), 20_000_000.0));
}

/// Extension effacée puis redessinée plus petite : elle reprend la pièce restée ouverte.
#[test]
fn req05_extension_redessinee_plus_petite() {
    let mut t = T::new();
    t.rect();
    let l0 = t.l0.clone();
    let ext = |t: &mut T, x: i32, y: i32| {
        T::ids(&t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[5100, -100], [x, -100], [x, y], [5100, y]], "thickness": 200}),
        ))
    };
    let first = ext(&mut t, 9000, 4100);
    let id = t.rooms()[1]["room_id"].clone();
    t.run("edit.delete", json!({"ids": first}));
    ext(&mut t, 6500, 2000);
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 2);
    assert_eq!(rooms[1]["room_id"], id);
    assert_eq!(rooms[1]["state"], json!("closed"));
}

/// Ticket #714 : pièce redessinée par étapes à moins de la moitié (mur droit effacé, nouveau mur, puis
/// murs du haut et du bas raccourcis) : le local fermé reprend le nom et l'usage, sans reste ouvert.
#[test]
fn req05_piece_redessinee_a_moins_de_la_moitie() {
    for named in [false, true] {
        let mut t = T::new();
        let w = t.rect();
        let l0 = t.l0.clone();
        let id = t.rooms()[0]["room_id"].clone();
        t.run(
            "room.update",
            json!({"room_id": id, "name": "Séjour", "usage": "living"}),
        );
        t.run("wall.delete", json!({"wall_id": w[1]}));
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[1900, -100], [1900, 4100]], "thickness": 200}),
        );
        let rooms = t.rooms();
        assert_eq!(rooms.len(), 2);
        assert_eq!(rooms[0]["state"], "not_closed");
        if named {
            // Un local que l'utilisateur a nommé reste lui-même.
            let other = rooms[1]["room_id"].clone();
            t.run("room.update", json!({"room_id": other, "name": "Bureau"}));
        }
        t.run("wall.update", json!({"wall_id": w[0], "end": [1900, -100]}));
        t.run(
            "wall.update",
            json!({"wall_id": w[2], "start": [1900, 4100]}),
        );
        let after = t.rooms();
        if named {
            assert_eq!(after.len(), 2);
            assert_eq!(after[1]["name"], "Bureau");
            continue;
        }
        assert_eq!(after.len(), 1, "{after:?}");
        assert_eq!(after[0]["room_id"], id);
        assert_eq!(after[0]["name"], "Séjour");
        assert_eq!(after[0]["usage"], "living");
        assert_eq!(after[0]["state"], "closed");
        assert!(close(region_area(&after[0]["polygon"]), 7_200_000.0));
        t.run("history.undo", json!({}));
        t.run("history.undo", json!({}));
        assert_eq!(t.rooms(), rooms);
    }
}

/// Séjour (ou garage…) dont le mur de droite est effacé puis refait à 1900 mm, puis les murs du haut
/// et du bas raccourcis. `saisie` s'applique au local avant ce dernier pas. Renvoie la pièce
/// d'origine et le local.
fn redessine(t: &mut T, piece: Value, saisie: &[(&str, Value)]) -> (String, String) {
    let w = t.rect();
    let l0 = t.l0.clone();
    let id = t.rooms()[0]["room_id"].as_str().unwrap().to_owned();
    let set = |t: &mut T, name: &str, mut input: Value, id: &str| {
        for (k, v) in input.as_object_mut().unwrap() {
            if k == "room_id" {
                *v = json!(id);
            } else if k == "room_ids" {
                *v = json!([id]);
            } else if k == "target" {
                v["id"] = json!(id);
            }
        }
        t.run(name, input);
    };
    for (k, v) in piece.as_object().unwrap() {
        if k == "heated" {
            set(
                t,
                "room.set_heated",
                json!({"room_ids": [], "heated": v}),
                &id,
            );
        } else {
            t.run("room.update", json!({"room_id": id, k: v}));
        }
    }
    t.run("wall.delete", json!({"wall_id": w[1]}));
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[1900, -100], [1900, 4100]], "thickness": 200}),
    );
    let other = t.rooms()[1]["room_id"].as_str().unwrap().to_owned();
    for (name, input) in saisie {
        set(t, name, input.clone(), &other);
    }
    t.run("wall.update", json!({"wall_id": w[0], "end": [1900, -100]}));
    t.run(
        "wall.update",
        json!({"wall_id": w[2], "start": [1900, 4100]}),
    );
    (id, other)
}

/// Une donnée du projet, où qu'elle soit, cite `id`.
fn cite(t: &T, id: &str) -> bool {
    let p = &t.ws.docs[&t.doc].project;
    serde_json::to_string(p).unwrap().contains(id)
}

/// Ticket #714 : un local où quelque chose est saisi garde son identité ; sinon il reprend celle de
/// la pièce et son identifiant ne reste nulle part.
#[test]
fn req05_piece_redessinee_sans_rien_perdre() {
    let cases: [(&str, Value); 5] = [
        (
            "material.apply",
            json!({"target": {"kind": "room"}, "material_id": "tile"}),
        ),
        ("dropceiling.create", json!({"room_id": "", "height": 2400})),
        (
            "floor.layout.set",
            json!({"room_id": "", "material_id": "tile", "tile": {"w": 600, "h": 600}, "joint": 0, "origin": [0, 0]}),
        ),
        ("room.set_heated", json!({"room_ids": [], "heated": false})),
        ("room.update", json!({"room_id": "", "usage": "office"})),
    ];
    for case in cases {
        let mut t = T::new();
        let (id, other) = redessine(
            &mut t,
            json!({"usage": "living"}),
            std::slice::from_ref(&case),
        );
        let rooms = t.rooms();
        assert_eq!(rooms.len(), 2, "{case:?}");
        assert_eq!(rooms[0]["room_id"], id);
        assert_eq!(rooms[1]["room_id"], other);
    }
    // Garage, cave, combles, véranda, ou pièce déclarée non chauffée : le local en a déjà l'usage ou
    // l'état, il reprend la pièce.
    for piece in [
        json!({"usage": "garage"}),
        json!({"usage": "cellar"}),
        json!({"usage": "attic"}),
        json!({"usage": "veranda"}),
        json!({"usage": "living", "heated": false}),
        json!({"usage": "garage", "heated": true}),
    ] {
        let mut t = T::new();
        let (id, other) = redessine(&mut t, piece.clone(), &[]);
        let rooms = t.rooms();
        assert_eq!(rooms.len(), 1, "{piece} {rooms:?}");
        assert_eq!(rooms[0]["room_id"], id);
        assert_eq!(rooms[0]["usage"], piece["usage"]);
        assert!(!cite(&t, &other), "{piece}");
        t.run("history.undo", json!({}));
        t.run("history.undo", json!({}));
        assert_eq!(t.rooms().len(), 2);
        assert!(cite(&t, &other));
        let heated = &t.ws.docs[&t.doc].project.thermal.heated_rooms;
        let of = |id: &str| heated.get(&id.parse().unwrap()).copied();
        // L'annulation rend au local l'état non chauffé qu'il tenait de sa pièce.
        assert_eq!(of(&other), of(&id).filter(|h| !h), "{piece}");
    }
}

#[test]
fn req06_req07_nom_usage_couleur() {
    let mut t = T::new();
    t.rect();
    let id = t.rooms()[0]["room_id"].clone();
    t.run(
        "room.update",
        json!({"room_id": id, "name": "Séjour", "usage": "living", "color": "#f0e0c0"}),
    );
    let r = &t.rooms()[0];
    assert_eq!(
        (r["name"].clone(), r["usage"].clone(), r["color"].clone()),
        (json!("Séjour"), json!("living"), json!("#f0e0c0"))
    );
    let e = t
        .exec("room.update", json!({"room_id": id, "usage": "ballroom"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec("room.update", json!({"room_id": id, "color": "rouge"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec("room.update", json!({"room_id": t.l0.clone(), "name": "X"}))
        .unwrap_err();
    assert_eq!(e.code, "room_not_found");
    // Liste des usages dans le schéma de la commande.
    let d = t
        .reg
        .execute(
            "command.describe",
            json!({"name": "room.update"}),
            &mut t.ws,
        )
        .unwrap()
        .output;
    let s = d["input_schema"].to_string();
    for u in [
        "living",
        "bedroom",
        "kitchen",
        "shower_room",
        "wc",
        "hallway",
        "storage",
        "garage",
        "cellar",
        "attic",
    ] {
        assert!(s.contains(u), "{u}");
    }
    t.run("history.undo", json!({}));
    assert_eq!(t.rooms()[0]["name"], json!("Pièce 1"));
}

#[test]
fn req08_nom_par_defaut_en_anglais() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute(
            "project.new",
            json!({"name": "House", "country": "GB", "language": "en"}),
            &mut ws,
        )
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let l0 = ws.docs[&doc].project.levels[0].id.to_string();
    reg.execute(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]], "closed": true}),
        &mut ws,
    )
    .unwrap();
    let out = reg
        .execute("room.list", json!({"doc": doc}), &mut ws)
        .unwrap()
        .output;
    assert_eq!(out["rooms"][0]["name"], json!("Room 1"));
}

#[test]
fn req09_poteau_au_centre() {
    let mut t = T::new();
    t.rect();
    let l0 = t.l0.clone();
    // Poteau 300 × 300 : un mur court de 300 d'épaisseur 300.
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[2350, 2000], [2650, 2000]], "thickness": 300}),
    );
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    let poly = rooms[0]["polygon"].as_array().unwrap();
    assert_eq!(poly.len(), 2);
    assert!(close(area(&poly[1]), 90_000.0));
    assert!(close(
        region_area(&rooms[0]["polygon"]),
        20_000_000.0 - 90_000.0
    ));
}

#[test]
fn req11_detection_forcee_garde_les_noms() {
    let mut t = T::new();
    t.rect();
    let id = t.rooms()[0]["room_id"].clone();
    t.run("room.update", json!({"room_id": id, "name": "Séjour"}));
    let l0 = t.l0.clone();
    let out = t.run("room.detect", json!({"level_id": l0}));
    assert_eq!(out["updated"], json!([id]));
    assert_eq!(out["created"], json!([]));
    assert_eq!(t.rooms()[0]["name"], json!("Séjour"));
    let e = t.exec("room.detect", json!({"level_id": id})).unwrap_err();
    assert_eq!(e.code, "level_not_found");
}

#[test]
fn doublage_et_porte() {
    let mut t = T::new();
    let w = t.rect();
    // Doublage collé de 92,5 sur la face intérieure du mur bas (tracé vers +x : intérieur à gauche).
    t.run(
        "lining.create",
        json!({"wall_id": w[0], "side": "left", "mode": "glued", "insulation": 80, "board": 12.5}),
    );
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    assert!(close(region_area(&rooms[0]["polygon"]), 5000.0 * 3907.5));
    // Une porte ne relie pas deux pièces : la pièce reste fermée et entière.
    t.run(
        "door.place",
        json!({"wall_id": w[0], "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
    );
    let rooms = t.rooms();
    assert_eq!(rooms[0]["state"], json!("closed"));
    assert!(close(region_area(&rooms[0]["polygon"]), 5000.0 * 3907.5));
}

#[test]
fn rejeu_identique() {
    let mut t = T::new();
    t.rect();
    let l0 = t.l0.clone();
    t.run(
        "partition.create",
        json!({"level_id": l0, "points": [[2036.5, 0], [2036.5, 4000]]}),
    );
    let before = t.rooms();
    let out = t.run("history.replay", json!({}));
    let copy = out["doc"].as_str().unwrap().to_owned();
    let replayed = t
        .reg
        .execute("room.list", json!({"doc": copy}), &mut t.ws)
        .unwrap()
        .output["rooms"]
        .clone();
    assert_eq!(&json!(before), &replayed);
}

/// Propriété : murs fermés et cloisons tirés au hasard → somme des pièces = surface intérieure
/// moins l'emprise des cloisons.
#[test]
fn propriete_somme_des_pieces() {
    let mut seed: u64 = 0x5eed;
    let mut next = |m: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % m
    };
    for _ in 0..8 {
        let mut t = T::new();
        let (w, h) = (3000 + 100 * next(40) as i64, 2500 + 100 * next(30) as i64);
        let l0 = t.l0.clone();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [w + 100, -100], [w + 100, h + 100], [-100, h + 100]], "closed": true, "thickness": 200}),
        );
        // Cloisons verticales espacées d'au moins 300 mm.
        let n = 1 + next(3) as i64;
        let step = w / (n + 1);
        for k in 1..=n {
            let x = k * step + next(200) as i64 - 100;
            t.run(
                "partition.create",
                json!({"level_id": l0, "points": [[x, 0], [x, h]]}),
            );
        }
        let rooms = t.rooms();
        assert_eq!(rooms.len() as i64, n + 1);
        let sum: f64 = rooms.iter().map(|r| region_area(&r["polygon"])).sum();
        let expected = (w * h) as f64 - (n as f64) * 73.0 * h as f64;
        assert!((sum - expected).abs() < 1e-3, "{sum} ≠ {expected}");
    }
}

/// Murs tracés à la souris : coordonnées non rondes (bruit de conversion pixel → mm, un
/// dix-millième de mm) et murs très légèrement de biais. Ni pièce fantôme autour de la maison,
/// ni cloison qui laisse passer une pièce d'un côté à l'autre (trouvé par l'essai S26.3).
#[test]
fn coordonnees_tracees_a_la_souris() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "closed": true, "points": [
            [-0.00015154601215, -0.00015154601215],
            [9999.999848453988, -0.00015154601215],
            [10000.000606184036, 7999.999848453952],
            [0.00060618403586, 7999.999962113489]]}),
    );
    let rooms = t.run("room.list", json!({}))["rooms"].clone();
    assert_eq!(rooms.as_array().unwrap().len(), 1, "{rooms}");
    assert_eq!(rooms[0]["polygon"].as_array().unwrap().len(), 1);
    assert!((region_area(&rooms[0]["polygon"]) - 9800.0 * 7800.0).abs() < 1.0);
    // Cloison accrochée aux axes des murs, comme l'outil Cloison la pose.
    t.run(
        "partition.create",
        json!({"level_id": l0, "points": [
            [5999.999696907977, -0.00015154601214817376],
            [5999.999696907977, 7999.9999621134975]]}),
    );
    let rooms = t.run("room.list", json!({}))["rooms"].clone();
    assert_eq!(rooms.as_array().unwrap().len(), 2, "{rooms}");
}
