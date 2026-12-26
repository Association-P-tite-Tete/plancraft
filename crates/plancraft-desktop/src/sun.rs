//! Réglage du soleil dans la bande de la vue 3D (S24.24/REQ-06, REQ-07) : tant que le geste dure,
//! la vue montre l'instant sans l'écrire (`view.3d.mode`, `sun_preview`) ; `sun_preview: null` le
//! termine et l'écrit une fois (`sun.set`, annulable). Toute action qui dépend du projet
//! (annuler, enregistrer, exporter, ouvrir, dessiner) l'écrit d'abord, dans son projet : l'ordre
//! de l'historique est celui des gestes.

use plancraft_commands::Workspace;
use serde_json::{json, Value};

use crate::{Desktop, UiError};

/// Instant montré et pas encore écrit.
pub(crate) struct Gesture {
    doc: String,
    view_id: Value,
    /// `AAAA-MM-JJTHH:MM`.
    instant: String,
}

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
        self.sun = gesture;
        Ok(out)
    }

    /// Écrit l'instant en attente, s'il diffère de celui du projet, puis quitte l'aperçu.
    pub(crate) fn settle_sun(&mut self) -> Result<(), UiError> {
        let Some(g) = self.sun.take() else {
            return Ok(());
        };
        let written = if g.differs(&self.ws()) {
            let input = json!({ "doc": g.doc, "datetime": g.instant });
            self.execute("sun.set", input).map(|_| ())
        } else {
            Ok(())
        };
        let mut clear = json!({ "doc": g.doc, "sun_preview": null });
        if !g.view_id.is_null() {
            clear["view_id"] = g.view_id;
        }
        let cleared = self.execute("view.3d.mode", clear).map(|_| ());
        written.and(cleared)
    }

    /// Le soleil en attente changera le projet : il compte comme une modification.
    pub(crate) fn sun_unwritten(&self) -> bool {
        self.sun.as_ref().is_some_and(|g| g.differs(&self.ws()))
    }

    /// La commande `name` lit ou change le projet entier : le soleil en attente s'écrit avant.
    /// Regarder la vue, la tourner ou relire l'état ne termine pas le geste.
    pub(crate) fn settles_sun(&self, name: &str) -> bool {
        if self.kinds.get(name).is_some_and(|k| k == "read") {
            return ["export.", "render.", "dossier.", "view.export"]
                .iter()
                .any(|p| name.starts_with(p));
        }
        !["view.", "ui."].iter().any(|p| name.starts_with(p))
    }
}
