//! Jeu d'icônes (S14.8) : `icon.list`.
//!
//! Le manifeste `assets/icons/manifest.json` est embarqué à la compilation. Les noms affichés et
//! accessibles viennent des clés de traduction `icon-<id>-name`, jamais du champ `label_fr` du
//! manifeste (REQ-09) : la commande ne renvoie donc pas ce champ.

use std::sync::OnceLock;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{CommandInfo, Example, Query};
use crate::{CommandError, Registry, Workspace};

static MANIFEST: &str = include_str!("../../../assets/icons/manifest.json");

/// Style de dessin d'une icône.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IconStyle {
    /// Trait sur fond transparent (outils).
    Calque,
    /// Dessin blanc sur carré arrondi de couleur (métiers).
    Pastille,
    /// Objet en volume (bibliothèque).
    Volume,
}

/// Entrée du manifeste, telle que renvoyée.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Icon {
    pub id: String,
    pub style: IconStyle,
    /// Chemin du fichier SVG, relatif à `assets/icons`.
    pub file: String,
    pub family: String,
    /// Couleur d'accent (`#RRGGBB`), une valeur des jetons de design.
    pub accent: String,
}

#[derive(Deserialize)]
struct Manifest {
    icons: Vec<Icon>,
}

/// Entrées du manifeste embarqué, dans son ordre.
pub fn icons() -> &'static [Icon] {
    static ICONS: OnceLock<Vec<Icon>> = OnceLock::new();
    ICONS.get_or_init(|| {
        serde_json::from_str::<Manifest>(MANIFEST)
            .expect("assets/icons/manifest.json valide")
            .icons
    })
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Seulement ce style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<IconStyle>,
    /// Seulement cette famille (telle qu'écrite dans le manifeste).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListOutput {
    pub icons: Vec<Icon>,
}

pub struct IconList;
impl CommandInfo for IconList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "icon.list";
    const SUMMARY_KEY: &'static str = "icon-list-summary";
    const ERRORS: &'static [&'static str] = &[crate::codes::INVALID_INPUT];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"family": "Eau"}"#,
        output: r##"{"icons": [{"id": "drop", "style": "calque", "file": "outils/drop.svg", "family": "Eau", "accent": "#0B6BCB"}, {"id": "drain", "style": "calque", "file": "outils/drain.svg", "family": "Eau", "accent": "#0B6BCB"}]}"##,
    }];
}

impl Query<Workspace> for IconList {
    fn run(&self, input: ListInput, _: &Workspace) -> Result<ListOutput, CommandError> {
        let all = icons();
        if let Some(family) = &input.family {
            if !all.iter().any(|i| &i.family == family) {
                return Err(CommandError::new(crate::codes::INVALID_INPUT)
                    .param("command", "icon.list")
                    .param("field", "family")
                    .param("detail", family.clone())
                    .at("family"));
            }
        }
        let icons = all
            .iter()
            .filter(|i| input.style.is_none_or(|s| i.style == s))
            .filter(|i| input.family.as_ref().is_none_or(|f| &i.family == f))
            .cloned()
            .collect();
        Ok(ListOutput { icons })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(IconList)
}
