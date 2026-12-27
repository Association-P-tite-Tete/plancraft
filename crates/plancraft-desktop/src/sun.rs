//! Réglage du soleil dans la bande de la vue 3D (S24.24/REQ-06, REQ-07) : tant que le geste dure,
//! la vue montre l'instant sans l'écrire (`view.3d.mode`, `sun_preview`) ; `sun_preview: null` le
//! termine et l'écrit une fois (`sun.set`, annulable). Toute action qui dépend du projet
//! (annuler, enregistrer, exporter, ouvrir, dessiner), d'ici ou d'un assistant, l'écrit d'abord,
//! dans son projet : l'ordre de l'historique est celui des gestes.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::{CommandError, Origin, Registry, Workspace};
use serde_json::{json, Value};

use crate::log::{CommandLog, LogOrigin};
use crate::{Desktop, UiError};

/// Instant montré et pas encore écrit.
struct Gesture {
    doc: String,
    view_id: Value,
    /// `AAAA-MM-JJTHH:MM`.
    instant: String,
}

/// Geste en cours, partagé avec le pont de l'assistant. Verrou toujours pris après celui de
/// l'espace de travail.
#[derive(Clone, Default)]
pub(crate) struct Pending(Arc<Mutex<Option<Gesture>>>);

/// Longueur de `AAAA-MM-JJTHH:MM` : les secondes ne se règlent pas.
const TO_MINUTE: usize = 16;

fn minute(instant: &str) -> &str {
    instant.get(..TO_MINUTE).unwrap_or(instant)
}

impl Gesture {
    /// L'instant montré n'est pas celui du projet.
    fn differs(&self, ws: &Workspace) -> bool {
        ws.doc(&self.doc).is_ok_and(|d| {
            let saved = d.project.site.sun.as_ref();
            saved.is_none_or(|s| minute(&s.datetime) != minute(&self.instant))
        })
    }
}

impl Pending {
    fn get(&self) -> MutexGuard<'_, Option<Gesture>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Écrit l'instant en attente, s'il diffère de celui du projet, puis quitte l'aperçu.
    fn settle(
        &self,
        reg: &Registry<Workspace>,
        ws: &mut Workspace,
        log: &Mutex<CommandLog>,
    ) -> Result<(), CommandError> {
        let Some(g) = self.get().take() else {
            return Ok(());
        };
        let mut written = Ok(());
        if g.differs(ws) {
            let input = json!({ "doc": g.doc, "datetime": g.instant });
            written = reg
                .execute_from("sun.set", input, ws, Origin::Ui)
                .map(|_| ());
            log.lock().unwrap_or_else(|e| e.into_inner()).push(
                "sun.set",
                LogOrigin::Ui,
                written.as_ref().err().map(|e| e.code.clone()),
            );
        }
        let mut clear = json!({ "doc": g.doc, "sun_preview": null });
        if !g.view_id.is_null() {
            clear["view_id"] = g.view_id;
        }
        let cleared = reg.execute_from("view.3d.mode", clear, ws, Origin::Ui);
        written.and(cleared.map(|_| ()))
    }
}

/// La commande `name` lit ou change le projet entier : le soleil en attente s'écrit avant.
/// Regarder la vue, la tourner ou relire l'état ne termine pas le geste ; un nom inconnu non plus.
fn settles(kinds: &BTreeMap<String, String>, name: &str) -> bool {
    let starts = |prefixes: &[&str]| prefixes.iter().any(|p| name.starts_with(p));
    let Some(kind) = kinds.get(name) else {
        return false;
    };
    if kind == "read" {
        // Aperçu : rien n'est exporté.
        return name != "export.anonymize_preview"
            && starts(&["export.", "render.", "dossier.", "view.export"]);
    }
    !starts(&["view.", "ui."])
}

impl Desktop {
    /// Pas du curseur, ou fin du geste (`null`), demandés par la bande du soleil.
    pub(crate) fn sun_gesture(&mut self, input: Value) -> Result<Value, UiError> {
        // Fin de geste arrivée après un changement de projet : déjà écrit dans le sien.
        if input["doc"].as_str() != self.doc.as_deref() {
            return Ok(Value::Null);
        }
        let instant = input["sun_preview"].as_str().map(str::to_owned);
        if instant.is_none() {
            self.settle_sun()?;
        }
        let gesture = instant.map(|instant| Gesture {
            doc: self.doc.clone().unwrap_or_default(),
            view_id: input["view_id"].clone(),
            instant,
        });
        let out = self.execute("view.3d.mode", input)?;
        *self.sun.get() = gesture;
        Ok(out)
    }

    /// Termine le geste en cours, s'il y en a un.
    pub(crate) fn settle_sun(&mut self) -> Result<(), UiError> {
        let settled = {
            let mut ws = self.ws();
            self.sun.settle(&self.registry, &mut ws, &self.log)
        };
        settled.map_err(|e| self.error(&e))
    }

    /// Le soleil en attente changera le projet : il compte comme une modification.
    pub(crate) fn sun_unwritten(&self) -> bool {
        let ws = self.ws();
        let pending = self.sun.get();
        pending.as_ref().is_some_and(|g| g.differs(&ws))
    }

    pub(crate) fn settles_sun(&self, name: &str) -> bool {
        settles(&self.kinds, name)
    }

    /// Même règle pour les commandes d'un assistant connecté.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn settle_before(&self) -> plancraft_mcp::Before {
        let (sun, reg, log) = (self.sun.clone(), self.registry.clone(), self.log.clone());
        let kinds = self.kinds.clone();
        Arc::new(move |name, ws| {
            if settles(&kinds, name) {
                let _ = sun.settle(&reg, ws, &log);
            }
        })
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use plancraft_commands::SystemEnv;
    use plancraft_mcp::PlanCraftServer;

    /// Un assistant annule ou enregistre pendant le geste : le soleil s'écrit d'abord, comme pour
    /// l'interface ; regarder le projet ne termine rien.
    #[test]
    fn commandes_d_un_assistant_pendant_le_geste() {
        let dir = std::env::temp_dir().join(format!("plancraft-soleil-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let env = Arc::new(SystemEnv::with_data_dir(dir.join("donnees")));
        let mut d = Desktop::with_adapter(env, "fr", plancraft_render::gpu::Adapter::Software);
        d.new_project("Soleil").unwrap();
        let doc = d.doc().unwrap().to_owned();
        d.ui_call("site.set_location", json!({ "lat": 47.0, "lon": 3.0 }))
            .unwrap();
        d.ui_call("sun.set", json!({ "datetime": "2026-06-21T08:00" }))
            .unwrap();
        let server =
            PlanCraftServer::with_shared(d.workspace.clone(), "fr").with_before(d.settle_before());
        let step = |d: &mut Desktop, t: Value| {
            d.ui_call("view.3d.mode", json!({ "view_id": "3d", "sun_preview": t }))
                .unwrap();
        };
        let sun = |d: &Desktop| {
            let ws = d.ws();
            let sun = ws.doc(&doc).unwrap().project.site.sun.clone();
            minute(&sun.unwrap().datetime)[11..].to_owned()
        };
        step(&mut d, json!("2026-06-21T09:00"));
        server
            .execute("project.describe", json!({ "doc": doc }))
            .unwrap();
        assert_eq!(sun(&d), "08:00");
        // Ni un aperçu d'export, ni une commande inconnue n'écrivent le soleil.
        let doc_only = json!({ "doc": doc });
        server
            .execute("export.anonymize_preview", doc_only.clone())
            .unwrap();
        assert!(server.execute("projet.inconnu", doc_only).is_err());
        assert_eq!(sun(&d), "08:00");
        server
            .execute("history.undo", json!({ "doc": doc }))
            .unwrap();
        assert_eq!(sun(&d), "08:00");
        // La fin du geste arrive ensuite : rien à écrire, « Rétablir » reste possible.
        step(&mut d, Value::Null);
        d.redo().unwrap();
        assert_eq!(sun(&d), "09:00");
        step(&mut d, json!("2026-06-21T10:00"));
        let path = dir.join("soleil.plancraft");
        server
            .execute("project.save", json!({ "doc": doc, "path": path }))
            .unwrap();
        assert_eq!(sun(&d), "10:00");
        assert!(!d.modified());
        // Une question à l'assistant aussi, même quand aucun fournisseur n'est réglé.
        step(&mut d, json!("2026-06-21T11:00"));
        let ask = json!({ "doc": doc, "text": "porte" });
        let e = server.execute("assistant.ask", ask).unwrap_err();
        assert_eq!(e.code, "assistant_not_configured");
        assert_eq!(sun(&d), "11:00");
        step(&mut d, json!("2026-06-21T12:00"));
        d.ask("porte").unwrap();
        assert_eq!(sun(&d), "12:00");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
