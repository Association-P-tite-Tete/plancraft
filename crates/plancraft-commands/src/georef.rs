//! Géoréférence (S12.13) : système de coordonnées projeté, point de base et nord du système.
//!
//! Les systèmes pris en charge sont ceux de `data/georef/crs.json` (codes et noms du registre
//! EPSG public), chacun éventuellement système par défaut d'un ou plusieurs pays : un projet sans
//! géoréférence se voit proposer celui de son pays (REQ-02). La géométrie reste en mm locaux
//! autour de l'origine du plan (INV-8) ; l'export IFC écrit `IfcMapConversion` et
//! `IfcProjectedCRS` (REQ-03), l'export DXF peut écrire les coordonnées projetées (REQ-04).
//! `site.georef.set` s'annule par `site.restore`, comme toutes les commandes `site.*` (REQ-07).

use std::sync::OnceLock;

use plancraft_model::{jurisdiction_country, Georef, GeorefPoint, Project};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::Example;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query};

/// Système de coordonnées pris en charge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Crs {
    /// `EPSG:<code>`.
    pub code: String,
    /// Nom du registre EPSG.
    pub name: String,
    /// Référentiel géodésique.
    pub datum: String,
    /// Pays (ISO 3166-1) dont c'est le système par défaut.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub default_for: Vec<String>,
}

#[derive(Deserialize)]
struct Table {
    crs: Vec<Crs>,
}

/// Systèmes pris en charge.
pub fn supported() -> &'static [Crs] {
    static T: OnceLock<Vec<Crs>> = OnceLock::new();
    T.get_or_init(|| {
        serde_json::from_str::<Table>(include_str!("../../../data/georef/crs.json"))
            .expect("data/georef/crs.json valide")
            .crs
    })
}

/// Système de code `EPSG:n` (casse et espaces ignorés).
pub fn find(code: &str) -> Option<&'static Crs> {
    let code = code.trim().to_ascii_uppercase();
    supported().iter().find(|c| c.code == code)
}

/// Système par défaut du pays du projet (REQ-02).
pub fn default_for(p: &Project) -> Option<&'static Crs> {
    let country = jurisdiction_country(&p.locale.jurisdiction).to_ascii_uppercase();
    supported()
        .iter()
        .find(|c| c.default_for.iter().any(|d| *d == country))
}

// --- site.georef.set -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GeorefSetInput {
    /// Document visé.
    pub doc: String,
    /// Système projeté `EPSG:<code>` (voir `site.georef.get`, champ `supported`).
    pub crs: String,
    /// Coordonnées projetées de l'origine du plan, en mètres (`h` : altitude orthogonale).
    pub base_point: GeorefPoint,
    /// Direction du nord du système en plan, en degrés dans le sens horaire depuis le haut de la
    /// feuille (axe +Y) ; de -360 à 360, ramené dans `[0, 360)`. Règle aussi le nord du terrain.
    pub true_north_deg: f64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GeorefOutput {
    /// Géoréférence enregistrée.
    pub georef: Georef,
}

pub struct GeorefSet;
impl CommandInfo for GeorefSet {
    type Input = GeorefSetInput;
    type Output = GeorefOutput;
    const NAME: &'static str = "site.georef.set";
    const SUMMARY_KEY: &'static str = "site-georef-set-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "unknown_crs", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "crs": "EPSG:2154", "base_point": {"e": 651200.5, "n": 6862300.25, "h": 35.2}, "true_north_deg": 12}"#,
        output: r#"{"georef": {"crs": "EPSG:2154", "base_point": {"e": 651200.5, "n": 6862300.25, "h": 35.2}, "true_north_deg": 12.0}}"#,
    }];
}

fn invalid(path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", GeorefSet::NAME)
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

impl Mutation<Workspace> for GeorefSet {
    fn run(
        &self,
        input: GeorefSetInput,
        ws: &mut Workspace,
    ) -> Result<Done<GeorefOutput>, CommandError> {
        ws.doc(&input.doc)?;
        let Some(crs) = find(&input.crs) else {
            return Err(CommandError::new("unknown_crs")
                .param("crs", input.crs.clone())
                .at("/crs"));
        };
        let b = input.base_point;
        for (v, path) in [
            (b.e, "/base_point/e"),
            (b.n, "/base_point/n"),
            (b.h, "/base_point/h"),
        ] {
            if !v.is_finite() || v.abs() > 1e8 {
                return Err(invalid(path, "coordinate"));
            }
        }
        if !input.true_north_deg.is_finite() || input.true_north_deg.abs() > 360.0 {
            return Err(invalid("/true_north_deg", "angle"));
        }
        let a = ((input.true_north_deg * 1000.0).round() / 1000.0).rem_euclid(360.0);
        let a = if a >= 360.0 { 0.0 } else { a };
        let georef = Georef {
            crs: crs.code.clone(),
            base_point: b,
            true_north_deg: a,
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.site.clone();
        p.site.georef = Some(georef.clone());
        p.site.north_deg = Some(a);
        Ok(Done {
            output: GeorefOutput { georef },
            inverse: Inverse::new(
                crate::site::SiteRestore::NAME,
                crate::site::RestoreInput {
                    doc: input.doc,
                    site: before,
                },
            ),
        })
    }
}

// --- site.georef.get -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GeorefGetInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GeorefGetOutput {
    /// Géoréférence du projet, absente si elle n'est pas réglée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub georef: Option<Georef>,
    /// Système proposé : celui du pays du projet, quand il n'a pas de géoréférence (REQ-02).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested: Option<Crs>,
    /// Systèmes pris en charge.
    pub supported: Vec<Crs>,
}

pub struct GeorefGet;
impl CommandInfo for GeorefGet {
    type Input = GeorefGetInput;
    type Output = GeorefGetOutput;
    const NAME: &'static str = "site.georef.get";
    const SUMMARY_KEY: &'static str = "site-georef-get-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for GeorefGet {
    fn run(&self, input: GeorefGetInput, ws: &Workspace) -> Result<GeorefGetOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let georef = p.site.georef.clone();
        Ok(GeorefGetOutput {
            suggested: if georef.is_none() {
                default_for(p).cloned()
            } else {
                None
            },
            georef,
            supported: supported().to_vec(),
        })
    }
}
