//! Story S14.23, REQ-08 : aucun modèle réaliste lu avant le premier rendu qui l'utilise. Seul test
//! de ce programme : le compteur est commun à tout le processus.

use std::sync::Arc;

use plancraft_commands::{library, SystemEnv, Workspace};
use serde_json::json;

#[test]
fn req08_models_are_read_on_first_use_only() {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(SystemEnv::default()));
    let doc = reg
        .execute("project.new", json!({"name": "Maison"}), &mut ws)
        .unwrap()
        .output["doc"]
        .clone();
    let level = ws.docs[doc.as_str().unwrap()].project.levels[0].id;
    reg.execute(
        "library.place",
        json!({"doc": doc, "level_id": level, "item_id": "sofa-3", "point": [0, 0]}),
        &mut ws,
    )
    .unwrap();
    reg.execute("library.list", json!({}), &mut ws).unwrap();
    assert_eq!(library::loaded_realistic(), 0);
    library::realistic_model("sofa-3").unwrap();
    library::realistic_model("sofa-3").unwrap();
    assert_eq!(library::loaded_realistic(), 1);
}
