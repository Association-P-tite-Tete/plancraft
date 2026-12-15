//! S14.4/REQ-10 : aucun modèle 3D n'est lu au démarrage ni pour parcourir, chercher ou poser un
//! objet ; un modèle est lu à sa première demande (rendu), une seule fois.
//!
//! Binaire de test à part : le compte des modèles lus est global au processus.

use std::sync::Arc;

use plancraft_commands::{library, registry, SystemEnv, Workspace};
use serde_json::json;

#[test]
fn req10_modeles_lus_a_la_demande() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(SystemEnv::default()));
    assert_eq!(library::loaded_models(), 0);
    let doc = reg
        .execute("project.new", json!({"name": "Paresse"}), &mut ws)
        .unwrap()
        .output["doc"]
        .clone();
    let level = ws.docs[doc.as_str().unwrap()].project.levels[0].id;
    let listed = reg
        .execute("library.list", json!({}), &mut ws)
        .unwrap()
        .output;
    assert!(listed["items"].as_array().unwrap().len() >= library::MIN_ITEMS);
    reg.execute("library.search", json!({"query": "canapé"}), &mut ws)
        .unwrap();
    reg.execute(
        "library.place",
        json!({"doc": doc, "level_id": level, "item_id": "sofa-3", "point": [0, 0]}),
        &mut ws,
    )
    .unwrap();
    assert_eq!(library::loaded_models(), 0);
    let m = library::model("sofa-3").unwrap();
    assert_eq!(library::loaded_models(), 1);
    assert!(Arc::ptr_eq(&m, &library::model("sofa-3").unwrap()));
    assert_eq!(library::loaded_models(), 1);
}
