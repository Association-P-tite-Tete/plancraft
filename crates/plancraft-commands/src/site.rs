//! Terrain (S20.1) : contour de la parcelle (dessiné ou saisi par cotes), nord, altitudes NGF.
//!
//! Le projet a au plus une parcelle (REQ-07) : `site.parcel.set` la remplace. Toutes les
//! commandes `site.*` s'annulent par `site.restore`, qui remet le terrain complet d'avant.
//! Altitudes saisies et rendues en mètres NGF, stockées en millimètres (INV-8) arrondis au
//! millimètre.

use plancraft_geom::site::{self as geom, Leg, CLOSURE_TOLERANCE};
use plancraft_geom::slabs::is_simple;
use plancraft_model::{Parcel, Project, ProjectId, Site};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::Example;
use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Altitudes NGF acceptées, en mètres (de la mer Morte au sommet le plus haut, avec marge).
const NGF_RANGE_M: [f64; 2] = [-500.0, 9000.0];

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

fn invalid_polygon(path: &str) -> CommandError {
    CommandError::new("invalid_polygon").at(path.to_owned())
}

fn parcel_not_found() -> CommandError {
    CommandError::new("parcel_not_found").at("/doc")
}

/// Arrondi à 0,1 près (écarts, surfaces et longueurs affichés).
fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Arrondi à 0,01 près (m² et m affichés).
fn hundredth(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Mètres NGF → mm arrondis au millimètre.
fn m_to_mm(v: f64) -> f64 {
    (v * 1000.0).round()
}

fn mm_to_m(v: f64) -> f64 {
    v / 1000.0
}

/// Contour valide d'une parcelle : nettoyé, au moins trois sommets, sans recoupement (REQ-08).
fn valid_ring(points: &[[f64; 2]], path: &str) -> Result<Vec<[f64; 2]>, CommandError> {
    let ring = geom::clean_ring(points);
    if !is_simple(&ring) {
        return Err(invalid_polygon(path));
    }
    Ok(ring)
}

// --- site.restore (inverse commun) ---------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Terrain à remettre.
    pub site: Site,
}

/// `site.restore` : remet le terrain complet (annulation des commandes `site.*`).
pub struct SiteRestore;
impl CommandInfo for SiteRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "site.restore";
    const SUMMARY_KEY: &'static str = "site-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for SiteRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.site, input.site);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

pub(crate) fn restore(doc: &str, site: Site) -> Inverse {
    Inverse::new(
        SiteRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            site,
        },
    )
}

// --- site.parcel.set -----------------------------------------------------------------------

/// Côté d'une saisie par cotes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LegInput {
    /// Longueur du côté en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub length_mm: f64,
    /// Déviation à gauche en degrés par rapport au côté précédent (au cap +X du plan pour le
    /// premier côté) ; négative : vers la droite. Un rectangle parcouru dans le sens
    /// trigonométrique : 0, 90, 90, 90.
    #[schemars(range(min = -360.0, max = 360.0))]
    pub angle_deg: f64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParcelSetInput {
    /// Document visé.
    pub doc: String,
    /// Contour dessiné `[[x, y]…]` en mm, fermé implicitement (le premier point n'est pas à
    /// répéter) ; exclusif de `legs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 2]>>,
    /// Saisie par cotes : longueurs et déviations successives, tous les côtés compris ; le
    /// contour doit se refermer à 10 mm près. Exclusif de `points`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legs: Option<Vec<LegInput>>,
    /// Point de départ de la saisie par cotes, en mm (`[0, 0]` par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<[f64; 2]>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parcel_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ParcelSetOutput {
    pub parcel_id: ProjectId,
    /// Surface en mm².
    pub area_mm2: f64,
    /// Périmètre en mm.
    pub perimeter_mm: f64,
}

pub struct ParcelSet;
impl CommandInfo for ParcelSet {
    type Input = ParcelSetInput;
    type Output = ParcelSetOutput;
    const NAME: &'static str = "site.parcel.set";
    const SUMMARY_KEY: &'static str = "site-parcel-set-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "parcel_not_closed",
        "invalid_polygon",
        "invalid_input",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "legs": [{"length_mm": 20000, "angle_deg": 0}, {"length_mm": 30000, "angle_deg": 90}, {"length_mm": 20000, "angle_deg": 90}, {"length_mm": 30000, "angle_deg": 90}]}"#,
        output: r#"{"parcel_id": "01a24f84-4c00-7000-8000-000000000003", "area_mm2": 600000000.0, "perimeter_mm": 100000.0}"#,
    }];
}

impl Mutation<Workspace> for ParcelSet {
    fn run(
        &self,
        input: ParcelSetInput,
        ws: &mut Workspace,
    ) -> Result<Done<ParcelSetOutput>, CommandError> {
        ws.doc(&input.doc)?;
        let ring = match (&input.points, &input.legs) {
            (Some(points), None) => {
                if input.origin.is_some() {
                    return Err(invalid(
                        Self::NAME,
                        "/origin",
                        "origine réservée à la saisie par cotes",
                    ));
                }
                valid_ring(points, "/points")?
            }
            (None, Some(legs)) => {
                let legs: Vec<Leg> = legs
                    .iter()
                    .map(|l| Leg {
                        length: l.length_mm,
                        angle_deg: l.angle_deg,
                    })
                    .collect();
                let (points, gap) = geom::walk(input.origin.unwrap_or([0.0, 0.0]), &legs);
                if gap > CLOSURE_TOLERANCE {
                    return Err(CommandError::new("parcel_not_closed")
                        .param("gap_mm", tenth(gap))
                        .param("tolerance_mm", CLOSURE_TOLERANCE)
                        .at("/legs"));
                }
                valid_ring(&points, "/legs")?
            }
            _ => {
                return Err(invalid(
                    Self::NAME,
                    "/points",
                    "donner soit points, soit legs",
                ))
            }
        };
        let id = match input.parcel_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let output = ParcelSetOutput {
            parcel_id: id,
            area_mm2: tenth(geom::area(&ring)),
            perimeter_mm: tenth(geom::perimeter(&ring)),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.site.clone();
        p.site.parcel = Some(Parcel {
            id,
            polygon: ring,
            source: None,
        });
        Ok(Done {
            output,
            inverse: restore(&input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &ParcelSetOutput) -> Value {
        let mut v = input.clone();
        v["parcel_id"] = output.parcel_id.to_string().into();
        v
    }
}

// --- site.parcel.update --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParcelUpdateInput {
    /// Document visé.
    pub doc: String,
    /// Sommet déplacé, à partir de 0.
    pub vertex_index: usize,
    /// Nouvelle position du sommet, en mm.
    pub point: [f64; 2],
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ParcelUpdateOutput {
    /// Nouvelle surface en mm².
    pub area_mm2: f64,
}

pub struct ParcelUpdate;
impl CommandInfo for ParcelUpdate {
    type Input = ParcelUpdateInput;
    type Output = ParcelUpdateOutput;
    const NAME: &'static str = "site.parcel.update";
    const SUMMARY_KEY: &'static str = "site-parcel-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "parcel_not_found",
        "invalid_polygon",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for ParcelUpdate {
    fn run(
        &self,
        input: ParcelUpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ParcelUpdateOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.site.clone();
        let parcel = p.site.parcel.as_mut().ok_or_else(parcel_not_found)?;
        let n = parcel.polygon.len();
        if input.vertex_index >= n {
            return Err(invalid(
                Self::NAME,
                "/vertex_index",
                &format!("sommet de 0 à {}", n - 1),
            ));
        }
        let mut ring = parcel.polygon.clone();
        ring[input.vertex_index] = input.point;
        // Sommet posé sur un voisin : le contour perd un sommet, ce n'est plus le même dessin.
        if geom::clean_ring(&ring).len() != n || !is_simple(&ring) {
            return Err(invalid_polygon("/point"));
        }
        let area = tenth(geom::area(&ring));
        parcel.polygon = ring;
        Ok(Done {
            output: ParcelUpdateOutput { area_mm2: area },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- site.set_north ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NorthInput {
    /// Document visé.
    pub doc: String,
    /// Direction du nord en plan, en degrés dans le sens horaire depuis le haut de la feuille
    /// (axe +Y) : 0 = nord en haut, 90 = nord à droite ; de -360 à 360, ramené dans `[0, 360)`.
    pub angle_deg: f64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct NorthOutput {
    /// Angle enregistré, dans `[0, 360)`.
    pub angle_deg: f64,
}

pub struct SetNorth;
impl CommandInfo for SetNorth {
    type Input = NorthInput;
    type Output = NorthOutput;
    const NAME: &'static str = "site.set_north";
    const SUMMARY_KEY: &'static str = "site-set-north-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "angle_deg": -15}"#,
        output: r#"{"angle_deg": 345.0}"#,
    }];
}

impl Mutation<Workspace> for SetNorth {
    fn run(
        &self,
        input: NorthInput,
        ws: &mut Workspace,
    ) -> Result<Done<NorthOutput>, CommandError> {
        if !input.angle_deg.is_finite() || input.angle_deg.abs() > 360.0 {
            return Err(invalid(
                Self::NAME,
                "/angle_deg",
                "angle de -360 à 360 degrés attendu",
            ));
        }
        // Arrondi au millième de degré, puis ramené dans [0, 360).
        let a = ((input.angle_deg * 1000.0).round() / 1000.0).rem_euclid(360.0);
        let a = if a >= 360.0 { 0.0 } else { a };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.site.clone();
        p.site.north_deg = Some(a);
        Ok(Done {
            output: NorthOutput { angle_deg: a },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- site.set_altitude ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AltitudeInput {
    /// Document visé.
    pub doc: String,
    /// Altitude du terrain naturel en mètres NGF ; `null` l'efface, absente : inchangée.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>")]
    pub ground_ngf_m: Option<Option<f64>>,
    /// Altitude NGF du niveau 0 de la maison, en mètres ; `null` l'efface, absente : inchangée.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>")]
    pub level0_ngf_m: Option<Option<f64>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct AltitudeOutput {
    /// Altitude du terrain naturel en mètres NGF, ou `null`.
    pub ground_ngf_m: Option<f64>,
    /// Altitude NGF du niveau 0, en mètres, ou `null`.
    pub level0_ngf_m: Option<f64>,
}

impl AltitudeOutput {
    fn of(site: &Site) -> Self {
        Self {
            ground_ngf_m: site.ground_ngf.map(mm_to_m),
            level0_ngf_m: site.level0_ngf.map(mm_to_m),
        }
    }
}

pub struct SetAltitude;
impl CommandInfo for SetAltitude {
    type Input = AltitudeInput;
    type Output = AltitudeOutput;
    const NAME: &'static str = "site.set_altitude";
    const SUMMARY_KEY: &'static str = "site-set-altitude-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "ground_ngf_m": 245.3, "level0_ngf_m": 245.5}"#,
        output: r#"{"ground_ngf_m": 245.3, "level0_ngf_m": 245.5}"#,
    }];
}

impl Mutation<Workspace> for SetAltitude {
    fn run(
        &self,
        input: AltitudeInput,
        ws: &mut Workspace,
    ) -> Result<Done<AltitudeOutput>, CommandError> {
        if input.ground_ngf_m.is_none() && input.level0_ngf_m.is_none() {
            return Err(invalid(
                Self::NAME,
                "/ground_ngf_m",
                "donner ground_ngf_m ou level0_ngf_m",
            ));
        }
        for (v, path) in [
            (input.ground_ngf_m, "/ground_ngf_m"),
            (input.level0_ngf_m, "/level0_ngf_m"),
        ] {
            if let Some(Some(m)) = v {
                if !(NGF_RANGE_M[0]..=NGF_RANGE_M[1]).contains(&m) {
                    return Err(invalid(
                        Self::NAME,
                        path,
                        "altitude NGF de -500 à 9000 m attendue",
                    ));
                }
            }
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.site.clone();
        if let Some(v) = input.ground_ngf_m {
            p.site.ground_ngf = v.map(m_to_mm);
        }
        if let Some(v) = input.level0_ngf_m {
            p.site.level0_ngf = v.map(m_to_mm);
        }
        Ok(Done {
            output: AltitudeOutput::of(&p.site),
            inverse: restore(&input.doc, before),
        })
    }
}

// --- site.get ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ParcelOutput {
    pub id: ProjectId,
    /// Contour `[[x, y]…]` en mm.
    pub polygon: Vec<[f64; 2]>,
    /// Surface en mm².
    pub area_mm2: f64,
    /// Périmètre en mm.
    pub perimeter_mm: f64,
    /// Surface en m², à 0,01 près (affichage).
    pub area_m2: f64,
    /// Périmètre en m, à 0,01 près (affichage).
    pub perimeter_m: f64,
    /// Provenance d'une parcelle importée (référence cadastrale, millésime, contenance),
    /// absente pour un contour saisi à la main (S24.15/REQ-04).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<plancraft_model::ParcelSource>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct GetOutput {
    /// Parcelle, ou `null`.
    pub parcel: Option<ParcelOutput>,
    /// Direction du nord en degrés (sens horaire depuis le haut de la feuille), ou `null`.
    pub north_deg: Option<f64>,
    /// Altitude du terrain naturel en mètres NGF, ou `null`.
    pub ground_ngf_m: Option<f64>,
    /// Altitude NGF du niveau 0, en mètres, ou `null`.
    pub level0_ngf_m: Option<f64>,
    /// Éléments du terrain (S20.3).
    pub features: Vec<plancraft_model::SiteFeature>,
    /// Vues de plan de masse (S20.3).
    pub plans: Vec<plancraft_model::SitePlan>,
    /// Position géographique (S06.8).
    pub location: Option<plancraft_model::Location>,
    /// Fuseau horaire choisi à la main : il diffère de celui déduit du lieu. À redonner à
    /// `site.set_location` pour le garder.
    pub timezone_manual: bool,
    /// Instant d'ensoleillement montré en 3D (S06.8).
    pub sun: Option<plancraft_model::SunSetting>,
}

/// Terrain du projet, mesures de la parcelle comprises (REQ-04).
pub fn describe(p: &Project) -> GetOutput {
    let alt = AltitudeOutput::of(&p.site);
    GetOutput {
        parcel: p.site.parcel.as_ref().map(|parcel| {
            let area = geom::area(&parcel.polygon);
            let perimeter = geom::perimeter(&parcel.polygon);
            ParcelOutput {
                id: parcel.id,
                polygon: parcel.polygon.clone(),
                area_mm2: tenth(area),
                perimeter_mm: tenth(perimeter),
                area_m2: hundredth(area / 1e6),
                perimeter_m: hundredth(perimeter / 1e3),
                source: parcel.source.clone(),
            }
        }),
        north_deg: p.site.north_deg,
        ground_ngf_m: alt.ground_ngf_m,
        level0_ngf_m: alt.level0_ngf_m,
        features: p.site.features.clone(),
        plans: p.site.plans.clone(),
        location: p.site.location.clone(),
        timezone_manual: p
            .site
            .location
            .as_ref()
            .is_some_and(|l| l.timezone != crate::sun::default_timezone(l.lat, l.lon)),
        sun: p.site.sun.clone(),
    }
}

pub struct SiteGet;
impl CommandInfo for SiteGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "site.get";
    const SUMMARY_KEY: &'static str = "site-get-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for SiteGet {
    fn run(&self, input: GetInput, ws: &Workspace) -> Result<GetOutput, CommandError> {
        Ok(describe(&ws.doc(&input.doc)?.project))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ParcelSet)?;
    reg.register_mutation(ParcelUpdate)?;
    reg.register_mutation(SetNorth)?;
    reg.register_mutation(SetAltitude)?;
    reg.register_mutation(SiteRestore)?;
    reg.register_query(SiteGet)
}
