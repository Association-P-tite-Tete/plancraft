//! Témoins du format (S26.4/REQ-09) : l'historique d'opérations enregistré par une version
//! passée se rejoue après migration.

use std::path::PathBuf;
use std::sync::Arc;

use plancraft_commands::{registry, SystemEnv, Workspace};
use plancraft_model::SCHEMA_VERSION;
use serde_json::json;

fn witness(v: u32) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../tests/corpus/format/v{v:02}.plancraft"))
}

/// Rejoue l'historique d'un témoin ; rend le nombre d'opérations rejouées.
fn replay(v: u32) -> Result<usize, String> {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(SystemEnv::new()));
    let path = witness(v);
    let doc = reg
        .execute("project.open", json!({"path": path.to_string_lossy()}), &mut ws)
        .map_err(|e| format!("ouverture : {e:?}"))?
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let ops = reg
        .execute("history.list", json!({"doc": doc}), &mut ws)
        .map_err(|e| format!("history.list : {e:?}"))?
        .output["total"]
        .as_u64()
        .unwrap_or(0) as usize;
    reg.execute("history.replay", json!({"doc": doc}), &mut ws)
        .map_err(|e| format!("history.replay : {e:?}"))?;
    Ok(ops)
}

#[test]
fn req09_historique_v13_rejoue_apres_migration() {
    let ops = replay(13).unwrap();
    assert!(ops > 10, "le témoin v13 porte un historique ({ops} opérations)");
}

#[test]
fn req09_historiques_de_toutes_les_versions() {
    let failures: Vec<String> = (1..=SCHEMA_VERSION)
        .filter(|v| witness(*v).exists())
        .filter_map(|v| replay(v).err().map(|e| format!("v{v:02} : {e}")))
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}
