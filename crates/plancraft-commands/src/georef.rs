//! Géoréférence (S12.13) : système de coordonnées projeté, point de base et nord du système.
//!
//! Une seule position géographique par projet : `site.geo` (posée aussi par l'import cadastre,
//! S20.2), avec l'orientation du quadrillage `grid_north_deg` ; l'altitude du point de base est
//! celle du niveau 0, `site.level0_ngf`.
//!
//! Les systèmes pris en charge sont ceux de `data/georef/crs.json` (codes et noms du registre
//! EPSG public), chacun éventuellement système par défaut d'un ou plusieurs pays : un projet sans
//! géoréférence se voit proposer celui de son pays (REQ-02). La géométrie reste en mm locaux
//! autour de l'origine du plan (INV-8) ; l'export IFC écrit `IfcMapConversion` et
//! `IfcProjectedCRS` (REQ-03), l'export DXF peut écrire les coordonnées projetées (REQ-04).
//! `site.georef.set` s'annule par `site.restore`, comme toutes les commandes `site.*` (REQ-07).

use std::sync::OnceLock;

use plancraft_model::{jurisdiction_country, GeoReference, Project, Site};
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
        .find(|c| c.default_for.contains(&country))
}

/// Point de base : coordonnées projetées de l'origine du plan, en mètres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GeorefPoint {
    /// Abscisse (est), en mètres du système projeté.
    pub e: f64,
    /// Ordonnée (nord), en mètres du système projeté.
    pub n: f64,
    /// Altitude orthogonale du niveau 0, en mètres (`site.level0_ngf`) ; absente : inchangée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<f64>,
}

/// Géoréférence du projet, lue dans `site.geo` et `site.level0_ngf`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Georef {
    /// Système projeté `EPSG:<code>`.
    pub crs: String,
    /// Coordonnées projetées de l'origine du plan.
    pub base_point: GeorefPoint,
    /// Direction du nord du quadrillage en plan, en degrés dans `[0, 360)`, sens horaire depuis
    /// l'axe +Y du plan.
    pub grid_north_deg: f64,
}

/// Géoréférence du terrain, absente sans `site.geo`.
pub fn of_site(site: &Site) -> Option<Georef> {
    let g = site.geo.as_ref()?;
    Some(Georef {
        crs: g.crs.clone(),
        base_point: GeorefPoint {
            e: g.origin[0] / 1000.0,
            n: g.origin[1] / 1000.0,
            h: site.level0_ngf.map(|h| h / 1000.0),
        },
        grid_north_deg: g.grid_north_deg.unwrap_or(0.0),
    })
}

// --- site.georef.set -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GeorefSetInput {
    /// Document visé.
    pub doc: String,
    /// Système projeté `EPSG:<code>` (voir `site.georef.get`, champ `supported`).
    pub crs: String,
    /// Coordonnées projetées de l'origine du plan, en mètres (`h` : altitude du niveau 0).
    pub base_point: GeorefPoint,
    /// Direction du nord du quadrillage du système en plan, en degrés dans le sens horaire depuis
    /// le haut de la feuille (axe +Y) ; de -360 à 360, ramené dans `[0, 360)` ; absent : 0.
    #[serde(default)]
    pub grid_north_deg: f64,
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
        input: r#"{"doc": "doc-1", "crs": "EPSG:2154", "base_point": {"e": 651200.5, "n": 6862300.25, "h": 35.2}, "grid_north_deg": 12}"#,
        output: r#"{"georef": {"crs": "EPSG:2154", "base_point": {"e": 651200.5, "n": 6862300.25, "h": 35.2}, "grid_north_deg": 12.0}}"#,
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
            (b.h.unwrap_or(0.0), "/base_point/h"),
        ] {
            if !v.is_finite() || v.abs() > 1e8 {
                return Err(invalid(path, "coordinate"));
            }
        }
        if !input.grid_north_deg.is_finite() || input.grid_north_deg.abs() > 360.0 {
            return Err(invalid("/grid_north_deg", "angle"));
        }
        let a = ((input.grid_north_deg * 1000.0).round() / 1000.0).rem_euclid(360.0);
        let a = if a >= 360.0 { 0.0 } else { a };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.site.clone();
        // Coordonnées gardées au mm (INV-8).
        let mm = |m: f64| (m * 1000.0).round();
        p.site.geo = Some(GeoReference {
            crs: crs.code.clone(),
            origin: [mm(b.e), mm(b.n)],
            grid_north_deg: (a != 0.0).then_some(a),
        });
        if let Some(h) = b.h {
            p.site.level0_ngf = Some(mm(h));
        }
        let georef = of_site(&p.site).expect("géoréférence posée");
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
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"suggested": {"code": "EPSG:2154", "datum": "RGF93", "default_for": ["FR"], "name": "RGF93 v1 / Lambert-93"}, "supported": [{"code": "EPSG:2154", "datum": "RGF93", "default_for": ["FR"], "name": "RGF93 v1 / Lambert-93"}, {"code": "EPSG:3942", "datum": "RGF93", "name": "RGF93 v1 / CC42"}, {"code": "EPSG:3943", "datum": "RGF93", "name": "RGF93 v1 / CC43"}, {"code": "EPSG:3944", "datum": "RGF93", "name": "RGF93 v1 / CC44"}, {"code": "EPSG:3945", "datum": "RGF93", "name": "RGF93 v1 / CC45"}, {"code": "EPSG:3946", "datum": "RGF93", "name": "RGF93 v1 / CC46"}, {"code": "EPSG:3947", "datum": "RGF93", "name": "RGF93 v1 / CC47"}, {"code": "EPSG:3948", "datum": "RGF93", "name": "RGF93 v1 / CC48"}, {"code": "EPSG:3949", "datum": "RGF93", "name": "RGF93 v1 / CC49"}, {"code": "EPSG:3950", "datum": "RGF93", "name": "RGF93 v1 / CC50"}, {"code": "EPSG:5490", "datum": "RGAF09", "name": "RGAF09 / UTM zone 20N"}, {"code": "EPSG:2972", "datum": "RGFG95", "name": "RGFG95 / UTM zone 22N"}, {"code": "EPSG:2975", "datum": "RGR92", "name": "RGR92 / UTM zone 40S"}, {"code": "EPSG:4471", "datum": "RGM04", "name": "RGM04 / UTM zone 38S"}, {"code": "EPSG:31370", "datum": "Reseau National Belge 1972", "default_for": ["BE"], "name": "Belge 1972 / Belgian Lambert 72"}, {"code": "EPSG:3812", "datum": "ETRS89", "name": "ETRS89 / Belgian Lambert 2008"}, {"code": "EPSG:2056", "datum": "CH1903+", "default_for": ["CH"], "name": "CH1903+ / LV95"}, {"code": "EPSG:2169", "datum": "Luxembourg 1930", "default_for": ["LU"], "name": "Luxembourg 1930 / Gauss"}, {"code": "EPSG:27700", "datum": "OSGB36", "default_for": ["GB"], "name": "OSGB36 / British National Grid"}, {"code": "EPSG:25830", "datum": "ETRS89", "default_for": ["ES"], "name": "ETRS89 / UTM zone 30N"}, {"code": "EPSG:25831", "datum": "ETRS89", "name": "ETRS89 / UTM zone 31N"}, {"code": "EPSG:25832", "datum": "ETRS89", "default_for": ["DE", "DK"], "name": "ETRS89 / UTM zone 32N"}, {"code": "EPSG:25833", "datum": "ETRS89", "name": "ETRS89 / UTM zone 33N"}, {"code": "EPSG:32198", "datum": "NAD83", "default_for": ["CA"], "name": "NAD83 / Quebec Lambert"}]}"#,
    }];
}

impl Query<Workspace> for GeorefGet {
    fn run(&self, input: GeorefGetInput, ws: &Workspace) -> Result<GeorefGetOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let georef = of_site(&p.site);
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
