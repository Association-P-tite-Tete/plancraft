//! Fiche d'un objet 3D déposé dans la vue (glTF, OBJ) : `import.model` exige une licence libre et
//! un auteur, que le fichier ne donne pas. Le dépôt ouvre une fiche au-dessus de la barre de
//! commande ; validée, elle importe l'objet par `file.open_any` et le met sous le pointeur.

use plancraft_commands::open_any;
use serde::Serialize;
use serde_json::{json, Value};

use crate::{i18n, Desktop, UiError};

/// Licences proposées, de la plus libre à la plus exigeante (toutes admises par `import.model`).
pub const LICENSES: &[&str] = &["CC0-1.0", "CC-BY-4.0", "CC-BY-SA-4.0"];

/// Catégorie de la bibliothèque et son nom dans la langue de l'interface.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Category {
    pub id: String,
    pub name: String,
}

/// Fiche affichée : le premier fichier en attente.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelForm {
    pub path: String,
    /// Nom du fichier, sans dossier.
    pub file: String,
    /// Nom proposé pour l'objet.
    pub name: String,
    pub categories: Vec<Category>,
    pub licenses: &'static [&'static str],
    /// Fichiers qui attendent après celui-ci.
    pub waiting: usize,
}

impl Desktop {
    /// Le fichier attend sa licence : une fiche la demande. `false` : pas un objet 3D.
    pub(crate) fn queue_model(&mut self, path: &str) -> bool {
        let format = open_any::detect_path(&self.ws(), path);
        if !format.is_ok_and(|f| open_any::command_for(f) == Some("import.model")) {
            return false;
        }
        if !self.models.iter().any(|p| p == path) {
            self.models.push_back(path.to_owned());
        }
        true
    }

    /// Fiche à remplir, s'il y a un objet 3D en attente.
    pub fn model_form(&self) -> Option<ModelForm> {
        let path = self.models.front()?;
        let name = |c: &str| {
            i18n::translate(
                &self.lang,
                &format!("library-category-{c}"),
                &Default::default(),
            )
        };
        Some(ModelForm {
            path: path.clone(),
            file: open_any::file_name(path).to_owned(),
            name: open_any::stem(path),
            categories: plancraft_commands::imported::categories()
                .into_iter()
                .map(|id| Category {
                    name: name(&id),
                    id,
                })
                .collect(),
            licenses: LICENSES,
            waiting: self.models.len() - 1,
        })
    }

    /// Importe l'objet 3D de la fiche avec les réponses `answers` (`name`, `category`,
    /// `license`), puis le met sous le pointeur, prêt à poser ; `null` renonce à ce fichier.
    /// Refusé, la fiche reste ouverte.
    pub fn import_model(&mut self, answers: Value) -> Result<Value, UiError> {
        let Some(path) = self.models.front().cloned() else {
            return Ok(Value::Null);
        };
        if answers.is_null() {
            self.models.pop_front();
            return Ok(Value::Null);
        }
        let mut input = json!({ "path": path });
        for k in ["name", "category", "license"] {
            if let Some(v) = answers.get(k) {
                input[k] = v.clone();
            }
        }
        let out = self.open_file(input)?;
        self.models.pop_front();
        if let Some(id) = out["result"]["library_item_id"].as_str() {
            self.set_tool(&format!("place:{id}"))?;
        }
        Ok(out)
    }
}
