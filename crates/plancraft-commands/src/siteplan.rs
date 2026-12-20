//! Plan de masse (S20.3) : vue de la parcelle avec le bâti projeté et existant, éléments du
//! terrain (accès, stationnement, clôtures, arbres, raccordements), altitudes, nord ; retraits
//! cotés à chaque limite.
//!
//! Vues et éléments sont rangés dans le terrain du projet (`site.plans`, `site.features`) :
//! toutes ces commandes s'annulent par `site.restore`. Les retraits ne sont pas enregistrés,
//! seulement leur affichage : ils sont recalculés à la lecture, d'après l'emprise au sol du
//! projet après travaux (murs et pièces fermées de tous les niveaux, projection verticale).

use plancraft_geom::siteplan::{self as geom, Setback};
use plancraft_geom::slabs::is_simple;
use plancraft_model::{Project, ProjectId, SiteFeature, SiteFeatureKind, SitePlan, ViewPhase};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Mutation, Registry};

/// Échelle par défaut d'un plan de masse.
pub const DEFAULT_SCALE: u32 = 200;
/// Échelles proposées (REQ-02) ; toute autre échelle saisie est acceptée.
pub const SCALES: [u32; 2] = [200, 500];

fn parcel_missing() -> CommandError {
    CommandError::new("parcel_missing").at("/doc")
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

/// Plan de masse d'identifiant `view`.
pub fn by_view<'a>(p: &'a Project, view: &str) -> Option<&'a SitePlan> {
    let id: ProjectId = view.parse().ok()?;
    p.site.plans.iter().find(|s| s.id == id)
}

fn plan_index(p: &Project, view: &str) -> Result<usize, CommandError> {
    let id: Option<ProjectId> = view.parse().ok();
    p.site
        .plans
        .iter()
        .position(|s| Some(s.id) == id)
        .ok_or_else(|| crate::view::view_not_found(view))
}

/// Retrait coté d'une limite.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SetbackDim {
    /// Façade la plus proche : indice de l'arête dans le contour d'emprise du bâti.
    pub facade: usize,
    /// Limite : côté de la parcelle, du sommet `boundary` au suivant.
    pub boundary: usize,
    /// Orientation de la limite vue de la parcelle (`N`, `NE`… ; nord en haut si non réglé).
    pub facing: String,
    /// Distance minimale en mm, au millimètre.
    pub distance_mm: f64,
    /// Point de la façade d'où part la cote, en mm.
    pub from: [f64; 2],
    /// Point de la limite où arrive la cote, en mm.
    pub to: [f64; 2],
}

/// Contours d'emprise du bâti projeté (après travaux).
pub fn projected_footprint(p: &Project) -> Vec<Vec<[f64; 2]>> {
    let shown = crate::phase::visible_project(p, Some(ViewPhase::Project));
    crate::planning_area::footprint(&shown)
}

/// Contours d'emprise du bâti existant avant travaux, s'il diffère du projeté (rénovation).
pub fn existing_footprint(p: &Project) -> Vec<Vec<[f64; 2]>> {
    let shown = crate::phase::visible_project(p, Some(ViewPhase::Existing));
    let existing = crate::planning_area::footprint(&shown);
    if existing == projected_footprint(p) {
        Vec::new()
    } else {
        existing
    }
}

/// Retraits du bâti projeté à chaque limite de la parcelle (REQ-03).
pub fn setbacks(p: &Project) -> Result<Vec<SetbackDim>, CommandError> {
    let parcel = p.site.parcel.as_ref().ok_or_else(parcel_missing)?;
    let facades = geom::edges(&projected_footprint(p));
    let north = p.site.north_deg.unwrap_or(0.0);
    Ok(geom::setbacks(&facades, &parcel.polygon)
        .into_iter()
        .map(|s: Setback| SetbackDim {
            facade: s.facade,
            boundary: s.boundary,
            facing: geom::facing(&parcel.polygon, s.boundary, north).to_owned(),
            distance_mm: s.distance.round(),
            from: s.from,
            to: s.to,
        })
        .collect())
}

// --- siteplan.create -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Dénominateur de l'échelle : 200 (par défaut) ou 500 proposés, toute échelle de 1 à
    /// 100 000 acceptée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 100_000))]
    pub scale: Option<u32>,
    /// Nom ; par défaut « Plan de masse », numéroté s'il est déjà pris.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Identifiant imposé (rejeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CreateOutput {
    /// Identifiant de la vue : à passer à `view.render`, `siteplan.setback_dims` ou à une
    /// fenêtre de feuille.
    pub view_id: ProjectId,
    /// Échelle retenue.
    pub scale: u32,
}

pub struct SitePlanCreate;
impl CommandInfo for SitePlanCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "siteplan.create";
    const SUMMARY_KEY: &'static str = "siteplan-create-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "parcel_missing", "invalid_input"];
}

fn free_name(p: &Project, base: &str) -> String {
    let taken = |n: &str| p.site.plans.iter().any(|s| s.name == n);
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|k| format!("{base} {k}"))
        .find(|n| !taken(n))
        .expect("nom libre")
}

impl Mutation<Workspace> for SitePlanCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let scale = input.scale.unwrap_or(DEFAULT_SCALE);
        if !(1..=100_000).contains(&scale) {
            return Err(invalid(Self::NAME, "/scale", "1..100000"));
        }
        let id = match input.view_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let lang = ws.doc(&input.doc)?.project.language.clone();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if p.site.parcel.is_none() {
            return Err(parcel_missing());
        }
        let base = match input.name.as_deref().map(str::trim) {
            Some(n) if !n.is_empty() => n.to_owned(),
            _ => crate::i18n::translate(&lang, "siteplan-default-name", &Default::default()),
        };
        let name = free_name(p, &base);
        let before = p.site.clone();
        p.site.plans.push(SitePlan {
            id,
            name,
            scale,
            setbacks: false,
        });
        Ok(Done {
            output: CreateOutput { view_id: id, scale },
            inverse: crate::site::restore(&input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["view_id"] = output.view_id.to_string().into();
        v
    }
}

// --- siteplan.delete -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewInput {
    /// Document visé.
    pub doc: String,
    /// Plan de masse visé.
    pub view_id: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DeleteOutput {}

pub struct SitePlanDelete;
impl CommandInfo for SitePlanDelete {
    type Input = ViewInput;
    type Output = DeleteOutput;
    const NAME: &'static str = "siteplan.delete";
    const SUMMARY_KEY: &'static str = "siteplan-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}

impl Mutation<Workspace> for SitePlanDelete {
    fn run(
        &self,
        input: ViewInput,
        ws: &mut Workspace,
    ) -> Result<Done<DeleteOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = plan_index(p, &input.view_id)?;
        let before = p.site.clone();
        p.site.plans.remove(i);
        Ok(Done {
            output: DeleteOutput {},
            inverse: crate::site::restore(&input.doc, before),
        })
    }
}

// --- siteplan.setback_dims -------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetbackOutput {
    /// Un retrait par limite de la parcelle ; vide si le projet n'a pas encore de bâti.
    pub dimensions: Vec<SetbackDim>,
}

pub struct SitePlanSetbacks;
impl CommandInfo for SitePlanSetbacks {
    type Input = ViewInput;
    type Output = SetbackOutput;
    const NAME: &'static str = "siteplan.setback_dims";
    const SUMMARY_KEY: &'static str = "siteplan-setback-dims-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found", "parcel_missing"];
}

impl Mutation<Workspace> for SitePlanSetbacks {
    fn run(
        &self,
        input: ViewInput,
        ws: &mut Workspace,
    ) -> Result<Done<SetbackOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = plan_index(p, &input.view_id)?;
        let dimensions = setbacks(p)?;
        let before = p.site.clone();
        p.site.plans[i].setbacks = true;
        Ok(Done {
            output: SetbackOutput { dimensions },
            inverse: crate::site::restore(&input.doc, before),
        })
    }
}

// --- site.feature.place ----------------------------------------------------------------------

/// Réglages facultatifs d'un élément.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FeatureProps {
    /// Orientation en degrés, sens trigonométrique depuis +X (accès : sens de la flèche ;
    /// stationnement posé : sens de la longueur).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Diamètre d'un arbre, en mm (4 000 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_mm: Option<f64>,
    /// Texte affiché à côté du symbole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FeaturePlaceInput {
    /// Document visé.
    pub doc: String,
    pub kind: SiteFeatureKind,
    /// Position en mm (accès, arbre, stationnement de 2,5 × 5 m, point de raccordement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 2]>,
    /// Tracé en mm : clôture, tracé de raccordement depuis le réseau (2 points ou plus),
    /// contour d'un stationnement (3 points ou plus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub props: Option<FeatureProps>,
    /// Identifiant imposé (rejeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct FeaturePlaceOutput {
    pub feature_id: ProjectId,
}

pub struct FeaturePlace;
impl CommandInfo for FeaturePlace {
    type Input = FeaturePlaceInput;
    type Output = FeaturePlaceOutput;
    const NAME: &'static str = "site.feature.place";
    const SUMMARY_KEY: &'static str = "site-feature-place-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
}

fn feature_points(input: &FeaturePlaceInput) -> Result<Vec<[f64; 2]>, CommandError> {
    let name = FeaturePlace::NAME;
    let finite = |pts: &[[f64; 2]]| pts.iter().all(|q| q[0].is_finite() && q[1].is_finite());
    use SiteFeatureKind as K;
    match (input.kind, &input.position, &input.points) {
        (_, Some(_), Some(_)) => Err(invalid(name, "/points", "position_or_points")),
        (_, None, None) => Err(invalid(name, "/position", "position_or_points")),
        (K::Access | K::Tree, None, Some(_)) => Err(invalid(name, "/points", "position_only")),
        (K::Fence, Some(_), None) => Err(invalid(name, "/position", "points_only")),
        (_, Some(q), None) => {
            if !finite(&[*q]) {
                return Err(invalid(name, "/position", "finite"));
            }
            Ok(vec![*q])
        }
        (kind, None, Some(pts)) => {
            let min = if kind == K::Parking { 3 } else { 2 };
            let mut pts = pts.clone();
            pts.dedup();
            if pts.len() < min || !finite(&pts) {
                return Err(invalid(name, "/points", "too_few_points"));
            }
            if kind == K::Parking && !is_simple(&pts) {
                return Err(invalid(name, "/points", "self_intersecting"));
            }
            Ok(pts)
        }
    }
}

impl Mutation<Workspace> for FeaturePlace {
    fn run(
        &self,
        input: FeaturePlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<FeaturePlaceOutput>, CommandError> {
        ws.doc(&input.doc)?;
        let points = feature_points(&input)?;
        let props = input.props.unwrap_or_default();
        if let Some(r) = props.rotation_deg {
            if !r.is_finite() || r.abs() > 360.0 {
                return Err(invalid(Self::NAME, "/props/rotation_deg", "-360..360"));
            }
        }
        if let Some(s) = props.size_mm {
            if !(s.is_finite() && s > 0.0 && s <= 50_000.0) {
                return Err(invalid(Self::NAME, "/props/size_mm", "0..50000"));
            }
        }
        let id = match input.feature_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.site.clone();
        p.site.features.push(SiteFeature {
            id,
            kind: input.kind,
            points,
            rotation_deg: props.rotation_deg,
            size_mm: props.size_mm,
            label: props
                .label
                .map(|l| l.trim().to_owned())
                .filter(|l| !l.is_empty()),
        });
        Ok(Done {
            output: FeaturePlaceOutput { feature_id: id },
            inverse: crate::site::restore(&input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &FeaturePlaceOutput) -> Value {
        let mut v = input.clone();
        v["feature_id"] = output.feature_id.to_string().into();
        v
    }
}

// --- site.feature.delete ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FeatureDeleteInput {
    /// Document visé.
    pub doc: String,
    pub feature_id: ProjectId,
}

pub struct FeatureDelete;
impl CommandInfo for FeatureDelete {
    type Input = FeatureDeleteInput;
    type Output = DeleteOutput;
    const NAME: &'static str = "site.feature.delete";
    const SUMMARY_KEY: &'static str = "site-feature-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "feature_not_found"];
}

impl Mutation<Workspace> for FeatureDelete {
    fn run(
        &self,
        input: FeatureDeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<DeleteOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = p
            .site
            .features
            .iter()
            .position(|f| f.id == input.feature_id)
            .ok_or_else(|| {
                CommandError::new("feature_not_found")
                    .param("feature_id", input.feature_id.to_string())
                    .at("/feature_id")
            })?;
        let before = p.site.clone();
        p.site.features.remove(i);
        Ok(Done {
            output: DeleteOutput {},
            inverse: crate::site::restore(&input.doc, before),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(SitePlanCreate)?;
    reg.register_mutation(SitePlanDelete)?;
    reg.register_mutation(SitePlanSetbacks)?;
    reg.register_mutation(FeaturePlace)?;
    reg.register_mutation(FeatureDelete)
}
