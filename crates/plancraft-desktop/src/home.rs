//! Écran d'accueil et nouveau projet guidé (S25.1), le même pour le bureau et le navigateur.
//!
//! L'écran lit ses données par le registre (`recent.list`, `template.list`, `prefs.get`,
//! `rules.packs.list`) ; l'assistant crée le projet par `project.new` puis `project.set_locale`,
//! cette dernière dans un groupe d'historique (REQ-09). Annuler ce groupe ferme le projet : la
//! création s'annule comme un tout (INV-3) et l'écran d'accueil revient.

use serde_json::{json, Map, Value};

use crate::{Desktop, UiError};

/// Libellé du groupe d'historique de la création.
pub const CREATE_GROUP: &str = "project.new";

/// Unité de longueur d'un projet pour une préférence `units.length` (S25.2).
fn length_unit(pref: &str) -> &'static str {
    match pref {
        "mm" => "millimeter",
        "m" => "meter",
        "in" | "ft-in" => "foot_inch",
        _ => "centimeter",
    }
}

/// Unité de surface d'un projet pour une préférence `units.area` (S25.2).
fn area_unit(pref: &str) -> &'static str {
    match pref {
        "ft2" => "square_foot",
        _ => "square_meter",
    }
}

impl Desktop {
    /// Données de l'écran d'accueil : récents (REQ-02, REQ-04, REQ-06), gabarits (REQ-07), pays
    /// proposés et valeurs par défaut de l'assistant tirées des préférences (REQ-10).
    pub fn home(&mut self) -> Result<Value, UiError> {
        let recent = self.execute("recent.list", json!({}))?["items"].take();
        let templates = self.execute("template.list", json!({}))?["templates"].take();
        let prefs = self.execute(
            "prefs.get",
            json!({ "keys": ["country", "units.length", "units.area"] }),
        )?["values"]
            .take();
        let pref = |k: &str| prefs[k].as_str().unwrap_or_default().to_owned();
        let country = pref("country");
        let mut countries: Vec<String> = self.execute("rules.packs.list", json!({}))?["packs"]
            .as_array()
            .map(|p| {
                p.iter()
                    .filter_map(|p| p["jurisdiction"].as_str())
                    .filter(|j| j.len() == 2)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        if !countries.contains(&country) {
            countries.push(country.clone());
        }
        countries.sort();
        countries.dedup();
        Ok(json!({
            "open": self.doc.is_some(),
            "recent": recent,
            "templates": templates,
            "countries": countries,
            "defaults": {
                "country": country,
                "units": {
                    "length": length_unit(&pref("units.length")),
                    "area": area_unit(&pref("units.area")),
                },
                "levels": { "count": 1, "basement": false },
            },
        }))
    }

    /// Crée le projet de l'assistant (REQ-09) : `project.new` avec nom, pays, gabarit, unités et
    /// niveaux, puis `project.set_locale` du pays dans un groupe d'historique. Le projet ouvert
    /// avant est fermé. Un nom vide est refusé (REQ-12).
    pub fn create_project(&mut self, answers: Value) -> Result<String, UiError> {
        let mut input = Map::new();
        let name = answers["name"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_owned();
        input.insert("name".into(), name.into());
        for key in ["country", "template_id", "units", "levels"] {
            match &answers[key] {
                Value::Null => {}
                Value::String(s) if s.is_empty() => {}
                v => {
                    input.insert(key.into(), v.clone());
                }
            }
        }
        let out = self.execute("project.new", Value::Object(input))?;
        let doc = out["doc"].as_str().unwrap_or_default().to_owned();
        // Profil pays de la juridiction quand un pack de règles la couvre, dans un groupe
        // d'historique ; sans pack, le profil intégré du pays posé par `project.new` reste.
        let locale = self.execute("project.get_locale", json!({ "doc": doc }))?;
        let jurisdiction = locale["locale"]["jurisdiction"].clone();
        let packs = self.execute("rules.packs.list", json!({}))?;
        let covered = packs["packs"]
            .as_array()
            .is_some_and(|p| p.iter().any(|p| p["jurisdiction"] == jurisdiction));
        let mut op = None;
        if covered {
            self.execute(
                "history.begin_group",
                json!({ "doc": doc, "label": CREATE_GROUP }),
            )?;
            let set = self.execute(
                "project.set_locale",
                json!({ "doc": doc, "jurisdiction": jurisdiction }),
            );
            self.execute("history.end_group", json!({ "doc": doc }))?;
            set?;
            let ops = self.execute("history.list", json!({ "doc": doc }))?;
            op = ops["ops"]
                .as_array()
                .and_then(|o| o.last())
                .and_then(|o| o["op_id"].as_str())
                .map(str::to_owned);
        }
        self.show(&doc)?;
        self.created = Some((doc.clone(), op));
        Ok(doc)
    }

    /// Retire un récent (REQ-05).
    pub fn forget_recent(&mut self, path: &str) -> Result<Value, UiError> {
        self.execute("recent.forget", json!({ "path": path }))
    }

    /// Annulation sur le projet de l'assistant : rien d'autre à annuler que sa création, il est
    /// fermé (REQ-09). Rend `true` quand le projet a été fermé.
    pub(crate) fn undo_creation_first(&mut self, doc: &str) -> Result<bool, UiError> {
        let fresh = self
            .created
            .as_ref()
            .is_some_and(|(d, op)| d == doc && op.is_none());
        if fresh && self.applied_ops(doc)? == 0 {
            self.created = None;
            self.close()?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Après `history.undo` : si l'opération de création de l'assistant vient d'être annulée,
    /// le projet est fermé (REQ-09).
    pub(crate) fn undo_creation(&mut self, doc: &str, undone: &Value) -> Result<(), UiError> {
        let Some((created, Some(op))) = self.created.clone() else {
            return Ok(());
        };
        let hit = created == doc
            && undone["undone"]
                .as_array()
                .is_some_and(|u| u.iter().any(|o| o.as_str() == Some(op.as_str())));
        if hit {
            self.created = None;
            self.close()?;
        }
        Ok(())
    }

    fn applied_ops(&mut self, doc: &str) -> Result<usize, UiError> {
        let ops = self.execute("history.list", json!({ "doc": doc }))?;
        Ok(ops["ops"]
            .as_array()
            .map_or(0, |o| o.iter().filter(|o| o["undone"] == false).count()))
    }
}
