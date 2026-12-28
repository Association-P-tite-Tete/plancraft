//! S06.7 : matériaux et finitions (bibliothèque, affectation par cible, pipette, surfaces).

use plancraft_io::underlay::{encode_image, Kind, Raster};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use base64::Engine;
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
    /// Murs de la pièce de 4 × 3 m (axes), tracés dans le sens trigonométrique.
    walls: Vec<String>,
    room: String,
}

impl T {
    fn with(input: Value) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg.execute("project.new", input, &mut ws).unwrap().output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            level: level.clone(),
            walls: Vec::new(),
            room: String::new(),
        };
        t.walls = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]],
                   "closed": true, "thickness": 200, "height": 2500}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        t.room = t.ws.docs[&t.doc].project.levels[0].rooms[0].id.to_string();
        t
    }

    fn new() -> Self {
        Self::with(json!({"name": "Maison"}))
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

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        match self.run(name, input) {
            Ok(v) => panic!("{name} aurait dû échouer : {v}"),
            Err(e) => e,
        }
    }

    fn apply(&mut self, material: &str, target: Value) -> u64 {
        self.ok(
            "material.apply",
            json!({"material_id": material, "target": target}),
        )["faces_changed"]
            .as_u64()
            .unwrap()
    }

    fn pick(&mut self, object: &str, face: Option<&str>) -> (Value, String) {
        let mut input = json!({"object_id": object});
        if let Some(f) = face {
            input["face"] = json!(f);
        }
        let out = self.ok("material.pick", input);
        (
            out["material_id"].clone(),
            out["source"].as_str().unwrap().to_owned(),
        )
    }

    /// Face des murs tournée vers la pièce : à gauche du tracé (sens trigonométrique).
    fn inner(&self) -> &'static str {
        "left"
    }
}

#[test]
fn req01_req02_bibliotheque_par_famille_avec_licences() {
    let mut t = T::new();
    let out = t.ok("material.list", json!({}));
    let mats = out["materials"].as_array().unwrap();
    assert!(mats.len() >= 20, "{}", mats.len());
    for m in mats {
        for k in [
            "material_id",
            "name",
            "family",
            "color",
            "roughness",
            "license",
            "origin",
        ] {
            assert!(m.get(k).is_some(), "{k} manque : {m}");
        }
        assert!(m["color"].as_str().unwrap().starts_with('#'));
        let spdx = m["license"]["spdx"].as_str().unwrap();
        assert!(
            plancraft_commands::material::license_allowed(spdx),
            "{spdx}"
        );
        assert_eq!(m["origin"], "builtin");
        assert!(!m["family"].as_str().unwrap().is_empty());
    }
    let families: Vec<&str> = out["families"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["family"].as_str().unwrap())
        .collect();
    for f in ["paint", "tile", "flooring", "masonry", "wood"] {
        assert!(families.contains(&f), "{f} : {families:?}");
    }
    // Nom traduit ; filtre par famille.
    let paints = t.ok("material.list", json!({"family": "paint"}))["materials"]
        .as_array()
        .unwrap()
        .clone();
    assert!(paints.iter().all(|m| m["family"] == "paint"));
    let white = paints
        .iter()
        .find(|m| m["material_id"] == "paint_white")
        .unwrap();
    assert_eq!(white["name"], "Peinture blanche");
    assert_eq!(white["name_key"], "material-builtin-paint-white");
    let mut en = T::with(json!({"name": "House", "country": "US", "language": "en-US"}));
    let w = en.ok("material.list", json!({"family": "paint"}))["materials"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["material_id"] == "paint_white")
        .unwrap()
        .clone();
    assert_eq!(w["name"], "White paint");
}

#[test]
fn req03_carrelage_sur_la_piece() {
    let mut t = T::new();
    let room = t.room.clone();
    // Sol, plafond et la face intérieure des 4 murs.
    assert_eq!(t.apply("tile", json!({"kind": "room", "id": room})), 6);
    assert_eq!(t.pick(&room, Some("floor")), (json!("tile"), "room".into()));
    assert_eq!(
        t.pick(&room, Some("ceiling")),
        (json!("tile"), "room".into())
    );
    let w0 = t.walls[0].clone();
    let inner = t.inner();
    assert_eq!(t.pick(&w0, Some(inner)), (json!("tile"), "room".into()));
    // Face extérieure : pas dans la pièce.
    let (m, src) = t.pick(&w0, Some("right"));
    assert_eq!(src, "construction");
    assert_ne!(m, json!("tile"));
    // Niveau puis projet : toutes les faces de finition restantes.
    let level = t.level.clone();
    assert_eq!(t.apply("render", json!({"kind": "level", "id": level})), 4);
    assert_eq!(
        t.pick(&w0, Some("right")),
        (json!("render"), "level".into())
    );
    assert_eq!(t.apply("paint_white", json!({"kind": "project"})), 0);
    // Objet : les deux faces du mur.
    assert_eq!(t.apply("brick", json!({"kind": "object", "id": w0})), 2);
    assert_eq!(t.pick(&w0, None), (json!("brick"), "object".into()));
}

#[test]
fn req04_req05_la_face_la_plus_precise_l_emporte() {
    let mut t = T::new();
    let room = t.room.clone();
    let w1 = t.walls[1].clone();
    let inner = t.inner();
    t.apply("paint_white", json!({"kind": "room", "id": room}));
    assert_eq!(
        t.apply(
            "wall_tile_white",
            json!({"kind": "face", "id": w1, "face": inner})
        ),
        1
    );
    // La pièce repeinte : la face garde la faïence.
    t.apply("paint_sage", json!({"kind": "room", "id": room}));
    assert_eq!(
        t.pick(&w1, Some(inner)),
        (json!("wall_tile_white"), "face".into())
    );
    let w2 = t.walls[2].clone();
    assert_eq!(
        t.pick(&w2, Some(inner)),
        (json!("paint_sage"), "room".into())
    );
    // L'objet passe avant la pièce, la face avant l'objet.
    t.apply("brick", json!({"kind": "object", "id": w1}));
    assert_eq!(
        t.pick(&w1, Some(inner)),
        (json!("wall_tile_white"), "face".into())
    );
    assert_eq!(
        t.pick(&w1, Some("right")),
        (json!("brick"), "object".into())
    );
    // Retirer l'affectation de la face : l'objet reprend.
    t.ok(
        "material.apply",
        json!({"material_id": null, "target": {"kind": "face", "id": w1, "face": inner}}),
    );
    assert_eq!(t.pick(&w1, Some(inner)), (json!("brick"), "object".into()));
}

#[test]
fn req07_req08_materiau_du_projet_et_licence() {
    let mut t = T::new();
    let png = base64::engine::general_purpose::STANDARD.encode(encode_image(
        &Raster {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
        },
        Kind::Png,
    ));
    let asset = t.ok(
        "asset.add",
        json!({"media_type": "image/png", "base64": png, "name": "brique.png"}),
    )["asset_id"]
        .as_str()
        .unwrap()
        .to_owned();
    // Sans licence : refusé.
    let e = t.err(
        "material.create",
        json!({"name": "Brique ancienne", "family": "masonry", "color": "#9E4B33",
               "texture_asset": asset}),
    );
    assert_eq!(e.code, "license_required");
    assert!(plancraft_commands::i18n::has_key("fr", &e.message_key));
    assert!(plancraft_commands::i18n::has_key("en", &e.message_key));
    // Licence non libre : refusée aussi.
    let e = t.err(
        "material.create",
        json!({"name": "B", "family": "masonry", "color": "#9e4b33", "texture_asset": asset,
               "license": {"spdx": "CC-BY-NC-4.0", "author": "X"}}),
    );
    assert_eq!(e.code, "license_required");
    let e = t.err(
        "material.create",
        json!({"name": "B", "family": "masonry", "color": "#9e4b33", "texture_asset": "00",
               "license": {"spdx": "CC0-1.0", "author": "X"}}),
    );
    assert_eq!(e.code, "asset_not_found");
    let e = t.err(
        "material.create",
        json!({"name": "B", "family": "masonry", "color": "rouge"}),
    );
    assert_eq!(e.code, "invalid_input");
    // Avec une licence CC0 : créé, texture en ressource.
    let id = t.ok(
        "material.create",
        json!({"name": "Brique ancienne", "family": "masonry", "color": "#9E4B33",
               "texture_asset": asset, "texture_scale_mm": 800, "roughness": 0.95,
               "hatch": "masonry",
               "license": {"spdx": "CC0-1.0", "author": "Atelier", "source_url": "https://example.org"}}),
    )["material_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let m = t.ok("material.list", json!({"family": "masonry"}))["materials"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["material_id"] == id.as_str())
        .unwrap()
        .clone();
    assert_eq!(m["origin"], "project");
    assert_eq!(m["texture"]["texture_id"], asset.as_str());
    assert_eq!(m["texture"]["source"], "asset");
    assert_eq!(m["color"], "#9e4b33");
    assert_eq!(m["texture"]["side_mm"], 800.0);
    assert_eq!(m["license"]["author"], "Atelier");
    // La texture est utilisée : la ressource ne peut plus être retirée.
    let e = t.err("asset.remove", json!({"asset_id": asset}));
    assert_eq!(e.code, "asset_in_use");
    // Applicable comme les autres ; annulation : supprimé.
    let room = t.room.clone();
    t.apply(&id, json!({"kind": "room", "id": room}));
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.materials.is_empty());
    // Sans texture, pas de licence exigée.
    t.ok(
        "material.create",
        json!({"name": "Rouge basque", "family": "paint", "color": "#8b1e1e"}),
    );
}

#[test]
fn req09_surfaces_par_materiau() {
    let mut t = T::new();
    let room = t.room.clone();
    let level = t.level.clone();
    t.apply(
        "oak_parquet",
        json!({"kind": "face", "id": room, "face": "floor"}),
    );
    t.apply("paint_white", json!({"kind": "room", "id": room}));
    let out = t.ok("material.areas", json!({}));
    let areas: Vec<(String, f64, u64)> = out["materials"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["material_id"].as_str().unwrap().to_owned(),
                m["area_m2"].as_f64().unwrap(),
                m["faces"].as_u64().unwrap(),
            )
        })
        .collect();
    // Pièce intérieure : 3,8 × 2,8 m = 10,64 m² ; murs : 4 faces intérieures (longueur des
    // tracés × 2,5 m) + plafond.
    assert_eq!(areas[0].0, "oak_parquet");
    assert!((areas[0].1 - 10.64).abs() < 0.01, "{areas:?}");
    assert_eq!(areas[0].2, 1);
    assert_eq!(areas[1].0, "paint_white");
    assert_eq!(areas[1].2, 5);
    assert!(
        (areas[1].1 - (10.64 + 14.0 * 2.5)).abs() < 0.01,
        "{areas:?}"
    );
    // Une porte déduit sa surface.
    let w0 = t.walls[0].clone();
    t.ok(
        "door.place",
        json!({"wall_id": w0, "offset": 1000, "width": 900, "height": 2100, "kind": "swing"}),
    );
    let a = t.ok("material.areas", json!({"level_id": level}))["materials"][1]["area_m2"]
        .as_f64()
        .unwrap();
    assert!((a - (10.64 + 35.0 - 0.9 * 2.1)).abs() < 0.01, "{a}");
}

#[test]
fn req10_annulation_retablit_toutes_les_faces() {
    let mut t = T::new();
    let room = t.room.clone();
    let w0 = t.walls[0].clone();
    let inner = t.inner();
    t.apply("brick", json!({"kind": "face", "id": w0, "face": inner}));
    t.apply("paint_white", json!({"kind": "project"}));
    let before: Vec<_> = (0..4)
        .map(|i| {
            let w = t.walls[i].clone();
            t.pick(&w, Some("left"))
        })
        .collect();
    assert_eq!(t.apply("tile", json!({"kind": "room", "id": room})), 5);
    t.ok("history.undo", json!({}));
    let after: Vec<_> = (0..4)
        .map(|i| {
            let w = t.walls[i].clone();
            t.pick(&w, Some("left"))
        })
        .collect();
    assert_eq!(before, after);
    assert_eq!(
        t.pick(&room, Some("floor")),
        (json!("paint_white"), "project".into())
    );
}

#[test]
fn erreurs() {
    let mut t = T::new();
    let ghost = "00000000-0000-0000-0000-00000000dead";
    let e = t.err(
        "material.apply",
        json!({"material_id": "inconnu", "target": {"kind": "project"}}),
    );
    assert_eq!(e.code, "material_not_found");
    let e = t.err(
        "material.apply",
        json!({"material_id": "brick", "target": {"kind": "room", "id": ghost}}),
    );
    assert_eq!(e.code, "target_not_found");
    assert!(plancraft_commands::i18n::has_key("en", &e.message_key));
    let w0 = t.walls[0].clone();
    let e = t.err(
        "material.apply",
        json!({"material_id": "brick", "target": {"kind": "face", "id": w0, "face": "floor"}}),
    );
    assert_eq!(e.code, "target_not_found");
    let e = t.err("material.pick", json!({"object_id": ghost}));
    assert_eq!(e.code, "object_not_found");
    let e = t.err("material.pick", json!({"object_id": w0, "face": "top"}));
    assert_eq!(e.code, "invalid_input");
}
