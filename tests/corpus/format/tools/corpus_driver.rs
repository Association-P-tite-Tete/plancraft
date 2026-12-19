//! Pilote de secours de `plancraft-cli dev corpus-format` (S26.4) : joue un script de commandes
//! sur le registre d'un commit dont la CLI n'a pas encore de sous-commande `run` (format v1).
//! Copié dans `crates/plancraft-commands/examples/` d'un arbre temporaire, jamais compilé ici.

use std::sync::Arc;

use plancraft_commands::{registry, SystemEnv, Workspace};
use serde_json::{Map, Value};

fn resolve(input: &Value, outputs: &Map<String, Value>) -> Value {
    match input {
        Value::String(s) => match s.strip_prefix("$ref:") {
            Some(path) => {
                let mut parts = path.split('.');
                let mut v = outputs
                    .get(parts.next().unwrap_or_default())
                    .unwrap_or_else(|| panic!("référence inconnue : {s}"));
                for p in parts {
                    v = match p.parse::<usize>() {
                        Ok(i) => &v[i],
                        Err(_) => &v[p],
                    };
                }
                v.clone()
            }
            None => input.clone(),
        },
        Value::Array(a) => Value::Array(a.iter().map(|v| resolve(v, outputs)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, v)| (k.clone(), resolve(v, outputs)))
                .collect(),
        ),
        _ => input.clone(),
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("script attendu");
    let text = std::fs::read_to_string(&path).expect("script illisible");
    let script: Value = serde_json::from_str(&text).expect("script JSON invalide");
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(SystemEnv::new()));
    let mut outputs = Map::new();
    for step in script["steps"].as_array().expect("steps attendu") {
        let command = step["command"].as_str().expect("command attendu");
        let input = resolve(&step["input"], &outputs);
        match reg.execute(command, input, &mut ws) {
            Ok(out) => {
                if let Some(id) = step["id"].as_str() {
                    outputs.insert(id.to_owned(), out.output.clone());
                }
            }
            Err(e) => {
                eprintln!("{command} : {e:?}");
                std::process::exit(1);
            }
        }
    }
}
