//! Outils partagés des tests de conformité MCP (S02.3/REQ-14).
#![allow(dead_code)]

use std::path::PathBuf;

use serde_json::{json, Value};

/// Version servie, la seule acceptée.
pub const PROTOCOL: &str = "2026-07-28";

/// `_meta` complet d'une requête 2026-07-28 : version, capacités et identité du client (REQ-03).
pub fn meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": PROTOCOL,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { "name": "essai-conformite", "version": "0" }
    })
}

/// Paramètres avec `_meta` ajouté.
pub fn with_meta(params: Value) -> Value {
    let mut p = params;
    p.as_object_mut()
        .expect("paramètres objet")
        .insert("_meta".into(), meta());
    p
}

/// Requête JSON-RPC.
pub fn request(id: i64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

/// Dossier temporaire propre au test, retiré à la fin.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("plancraft-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Lignes d'un fichier de requêtes de `tests/mcp/`.
pub fn fixture(name: &str) -> Vec<String> {
    let path = format!("{}/tests/mcp/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path)
        .expect("fichier de requêtes")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect()
}
