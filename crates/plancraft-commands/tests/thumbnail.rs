//! Tests de la story S14.21 : vignettes en volume de la bibliothèque (`library.thumbnail`).

use std::sync::Arc;

use base64::Engine;
use plancraft_commands::{registry, Env, Workspace};
use serde_json::{json, Value};

struct TestEnv;
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_500_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        [7; 10]
    }
}

fn run(name: &str, input: Value) -> Result<Value, (String, String)> {
    let mut ws = Workspace::new(Arc::new(TestEnv));
    registry()
        .execute(name, input, &mut ws)
        .map(|r| r.output)
        .map_err(|e| (e.code, e.path))
}

/// PNG décodé : côté et pixels RGBA.
fn decode(b64: &str) -> (u32, Vec<u8>) {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .unwrap();
    let mut r = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut buf = vec![0; r.output_buffer_size().unwrap()];
    let info = r.next_frame(&mut buf).unwrap();
    assert_eq!(info.width, info.height);
    buf.truncate(info.buffer_size());
    (info.width, buf)
}

fn opaque(px: &[u8]) -> impl Iterator<Item = [u8; 3]> + '_ {
    px.chunks_exact(4)
        .filter(|p| p[3] == 255)
        .map(|p| [p[0], p[1], p[2]])
}

#[test]
fn req01_aucune_entree_sans_vignette() {
    let out = run("library.list", json!({})).unwrap();
    for i in out["items"].as_array().unwrap() {
        assert!(
            !i["thumbnail"].as_str().unwrap().is_empty(),
            "{}",
            i["item_id"]
        );
    }
}

#[test]
fn req02_depuis_le_modele_trois_tons() {
    // Lave-linge : modèle, pas d'icône dessinée ; métier Eau.
    let out = run("library.thumbnail", json!({"item_id": "washing-machine"})).unwrap();
    assert_eq!(out["source"], "model");
    let (side, px) = decode(out["png_base64"].as_str().unwrap());
    assert_eq!(side, 128);
    // Trois tons du style Volume, à la teinte du métier.
    // Couleur pleine, 37,5 % et 72 % de blanc.
    let mix = |w: f64| {
        [0x0Bu8, 0x6B, 0xCB].map(|v| (f64::from(v) + (255.0 - f64::from(v)) * w).round() as u8)
    };
    let tones = [mix(0.0), mix(0.375), mix(0.72)];
    for t in tones {
        assert!(opaque(&px).any(|p| p == t), "ton {t:02X?} absent");
    }
}

#[test]
fn req03_icone_dessinee_preferee() {
    let out = run("library.thumbnail", json!({"item_id": "washbasin"})).unwrap();
    assert_eq!(out["source"], "drawn");
    let (_, px) = decode(out["png_base64"].as_str().unwrap());
    // Couleurs du dessin (#0F766E, face droite du lavabo).
    assert!(opaque(&px).any(|p| p == [0x0F, 0x76, 0x6E]));
}

#[test]
fn req04_vignette_generique_sans_modele_ni_dessin() {
    let mut ws = Workspace::new(Arc::new(TestEnv));
    let doc = registry()
        .execute("project.new", json!({"name": "Essai"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut p = ws.doc(&doc).unwrap().project.clone();
    p.imported_items.push(
        serde_json::from_value(json!({
            "id": "imported-00000000-0000-4000-8000-000000000001",
            "name": "Banc importé",
            "category": "bathroom",
            "size": [1200.0, 400.0, 450.0],
            "asset_id": "a1",
            "triangles": 12,
            "outline": [[-600.0, -200.0], [600.0, -200.0], [600.0, 200.0], [-600.0, 200.0]],
            "license": {"spdx": "CC0-1.0", "author": "Essai"}
        }))
        .unwrap(),
    );
    plancraft_commands::imported::register(&p);
    let id = "imported-00000000-0000-4000-8000-000000000001";
    let out = run("library.thumbnail", json!({"item_id": id, "size_px": 64})).unwrap();
    assert_eq!(out["source"], "generic");
    let (side, px) = decode(out["png_base64"].as_str().unwrap());
    assert_eq!(side, 64);
    assert!(opaque(&px).any(|p| p == [0x0B, 0x6B, 0xCB]), "teinte Eau");
}

#[test]
fn req05_taille_demandee() {
    for size in [64, 128, 256] {
        let out = run(
            "library.thumbnail",
            json!({"item_id": "sofa-2", "size_px": size}),
        )
        .unwrap();
        assert_eq!(out["item_id"], "sofa-2");
        assert_eq!(decode(out["png_base64"].as_str().unwrap()).0, size);
    }
    let err = run(
        "library.thumbnail",
        json!({"item_id": "sofa-2", "size_px": 100}),
    )
    .unwrap_err();
    assert_eq!(err, ("invalid_input".to_owned(), "/size_px".to_owned()));
}

#[test]
fn req07_objet_inconnu() {
    let err = run("library.thumbnail", json!({"item_id": "inconnu"})).unwrap_err();
    assert_eq!(err, ("item_not_found".to_owned(), "/item_id".to_owned()));
}

#[test]
fn req08_teinte_du_metier_dominante() {
    let out = run("library.thumbnail", json!({"item_id": "water-heater"})).unwrap();
    assert_eq!(out["source"], "model");
    let (_, px) = decode(out["png_base64"].as_str().unwrap());
    let ink = [0x15, 0x20, 0x2B];
    let faces: Vec<[u8; 3]> = opaque(&px).filter(|p| *p != ink).collect();
    let blue = faces.iter().filter(|p| p[2] > p[0] && p[2] > p[1]).count();
    assert!(blue * 10 > faces.len() * 8, "{blue} / {}", faces.len());
}

#[test]
fn dessins_attribues_a_des_objets_du_catalogue() {
    let icons = plancraft_commands::icon::icons();
    for (item, icon, _) in plancraft_commands::thumbnail::DRAWN {
        assert!(plancraft_commands::library::item(item).is_some(), "{item}");
        let i = icons.iter().find(|i| i.id == *icon).expect(icon);
        assert_eq!(
            i.style,
            plancraft_commands::icon::IconStyle::Volume,
            "{icon}"
        );
    }
}
