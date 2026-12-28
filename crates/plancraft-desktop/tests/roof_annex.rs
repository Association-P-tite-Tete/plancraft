//! S15.15 : toit d'annexe posé d'un clic dans la pièce, sens de l'eau réglé dans l'inspecteur.

use std::sync::Arc;

use plancraft_commands::SystemEnv;
use plancraft_desktop::{Desktop, Pointer, UiError};
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

fn click(d: &mut Desktop, world: [f64; 2]) -> Result<(), UiError> {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px))?;
    d.pointer(Pointer::Click(px))
}

fn field(d: &mut Desktop, name: &str) -> Option<Value> {
    let form = d.inspector().unwrap().expect("formulaire du toit");
    let f = form.fields.into_iter().find(|f| f.name == name)?;
    Some(f.value)
}

#[test]
fn toit_d_annexe() {
    let dir = std::env::temp_dir().join(format!("plancraft-annexe-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let env = Arc::new(SystemEnv::with_data_dir(dir.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Annexe").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    // Maison 10 × 8 m et garage accolé de 4 × 5 m.
    for (points, closed) in [
        (
            json!([[100, 100], [9900, 100], [9900, 7900], [100, 7900]]),
            true,
        ),
        (
            json!([[9900, 1100], [13900, 1100], [13900, 5900], [9900, 5900]]),
            false,
        ),
    ] {
        d.execute("wall.create", json!({ "doc": doc, "level_id": level, "points": points, "closed": closed, "thickness": 200, "height": 2500 })).unwrap();
    }
    d.execute("view.fit", json!({ "doc": doc })).ok();
    if let Err(e) = d.frame() {
        let skipped = std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none();
        assert!(e.code == "render_unavailable" && skipped, "rendu : {e:?}");
        return;
    }
    let roofs = |d: &mut Desktop| {
        let out = d.execute("roof.list", json!({ "doc": doc })).unwrap();
        out["roofs"].as_array().unwrap().clone()
    };

    d.set_tool("roof-annex").unwrap();
    let bar = d.command_bar().unwrap();
    assert_eq!(bar.tool, "roof-annex");
    let names: Vec<&str> = bar.fields.iter().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"fall") && !names.contains(&"high_side"));
    // La pièce sous le pointeur s'entoure ; hors des pièces, rien, et le clic explique.
    let px = d.to_screen([12_000.0, 3000.0]).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    assert_eq!(d.roof_strokes().unwrap().0.len(), 1);
    let e = click(&mut d, [12_000.0, 7000.0]).unwrap_err();
    assert_eq!(e.code, "gesture_room_missing");
    assert!(d.roof_strokes().is_none());
    assert!(roofs(&mut d).is_empty());

    click(&mut d, [12_000.0, 3000.0]).unwrap();
    let list = roofs(&mut d);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["roof"]["shape"], "shed");
    assert_eq!(list[0]["roof"]["rooms"].as_array().unwrap().len(), 1);

    // Toit choisi : forme, pente et sens de l'eau dans l'inspecteur, sans ses identifiants.
    d.execute(
        "selection.set",
        json!({ "doc": doc, "object_ids": [list[0]["roof_id"]] }),
    )
    .unwrap();
    assert_eq!(field(&mut d, "shape"), Some(json!("shed")));
    assert_eq!(field(&mut d, "fall"), Some(json!("outward")));
    for hidden in ["high_side", "room_ids", "wall_ids", "ridge_direction_deg"] {
        assert_eq!(field(&mut d, hidden), None, "{hidden}");
    }
    let notice = |d: &mut Desktop| d.levels().unwrap()["roof"]["notices"][0].clone();
    assert_eq!(notice(&mut d)["advice"], false, "la maison attend son toit");
    d.set_property("fall", json!("inward")).unwrap();
    assert_eq!(field(&mut d, "fall"), Some(json!("inward")));
    let codes = notice(&mut d)["warnings"].clone();
    let codes = codes.as_array().unwrap();
    assert!(codes.contains(&json!("roof_drains_to_house")), "{codes:?}");
    d.set_property("shape", json!("gable")).unwrap();
    assert_eq!(field(&mut d, "fall"), None);
    let _ = std::fs::remove_dir_all(&dir);
}
