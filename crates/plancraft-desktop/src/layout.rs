//! Panneaux déclarés et appel générique (S24.2) : `ui_call`, unique point d'entrée des
//! panneaux vers le registre, le même pour la coquille du bureau et pour le navigateur
//! (REQ-04, REQ-05), et la liste des panneaux et de leur disposition pour l'hôte de panneaux.

use serde_json::{json, Value};

use crate::{Desktop, UiError};

/// Variable d'environnement qui publie les commandes `test.*` (S02.6).
const TEST_COMMANDS: &str = "PLANCRAFT_TEST_COMMANDS";

/// Commandes de panneau qui écrivent le fichier `path` et rendent son chemin.
const WRITERS: &[&str] = &[
    "takeoff.export",
    "estimate.export",
    "shares.export",
    "dossier.generate",
];

impl Desktop {
    /// Exécute la commande `command` du registre pour un panneau et rend sa sortie JSON
    /// (REQ-04). Le document ouvert est ajouté à l'entrée quand la commande en prend un et que
    /// le panneau ne l'a pas donné. Une erreur rend `{code, message}` traduit dans la langue de
    /// l'interface (REQ-06). Les commandes `test.*` sont refusées hors des essais.
    pub fn ui_call(&mut self, command: &str, args: Value) -> Result<Value, UiError> {
        let input = self.ui_input(command, args)?;
        if command == "view.3d.mode" && input.get("sun_preview").is_some() {
            return self.sun_gesture(input);
        }
        let out = self.execute(command, input)?;
        if WRITERS.contains(&command) {
            if let Some(path) = out["path"].as_str() {
                self.note_written(path);
            }
        }
        Ok(out)
    }

    /// Entrée d'une commande demandée par un panneau, document ouvert ajouté.
    pub(crate) fn ui_input(&self, command: &str, args: Value) -> Result<Value, UiError> {
        if command.starts_with("test.") && !test_commands() {
            return Err(self.ui_error(
                "command_not_found",
                "error-command-not-found",
                json!({ "name": command }),
            ));
        }
        let mut args = if args.is_null() { json!({}) } else { args };
        if WRITERS.contains(&command) {
            if let Some(path) = args["path"].as_str() {
                args["path"] = json!(self.full_path(path));
            }
        }
        if let (Some(obj), Some(doc)) = (args.as_object_mut(), self.doc.clone()) {
            let takes_doc = self
                .registry
                .input_schema(command)
                .ok()
                .is_some_and(|s| s["properties"].get("doc").is_some());
            if takes_doc && !obj.contains_key("doc") {
                obj.insert("doc".into(), Value::String(doc));
            }
        }
        Ok(args)
    }

    /// La commande `command` change l'état : les panneaux ouverts doivent se rafraîchir
    /// (REQ-07).
    pub fn writes(&self, command: &str) -> bool {
        self.kinds.get(command).is_some_and(|k| k != "read")
    }

    /// Panneaux visibles dans le mode courant, noms dans la langue de l'interface (REQ-02).
    pub fn panels(&mut self) -> Result<Value, UiError> {
        let lang = self.lang.clone();
        Ok(self.execute("ui.panels.list", json!({ "lang": lang }))?["panels"].take())
    }

    /// Disposition des panneaux (REQ-10, REQ-11).
    pub fn layout(&mut self) -> Result<Value, UiError> {
        self.execute("ui.layout.get", json!({}))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn test_commands() -> bool {
    std::env::var_os(TEST_COMMANDS).is_some_and(|v| v == "1")
}

#[cfg(target_arch = "wasm32")]
fn test_commands() -> bool {
    let _ = TEST_COMMANDS;
    false
}
