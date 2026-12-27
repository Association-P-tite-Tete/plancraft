//! Projet d'exemple et visite guidée (S25.6) : `sample.open`, `tour.status`, `tour.set`.
//!
//! Le projet d'exemple est une maison de plain-pied d'environ 90 m² dessinée par le projet
//! (sous la licence du dépôt, sans objet tiers). Il est produit par le script rejouable
//! `scripts/samples/make_sample.json` et embarqué dans le binaire : `sample.open` en ouvre une
//! copie sans chemin, si bien qu'un enregistrement demande un nouveau chemin et que l'original
//! reste intact. Un test rejoue le script et compare au fichier fourni, pour que l'exemple
//! suive le format courant.
//!
//! Un second exemple, la maison de ville (`sample: "townhouse"`), sert de projet de référence pour
//! développer : trois niveaux, existant et projet, toiture avec lucarnes, réseaux et trois
//! planches A0. Il suit le même principe, avec `scripts/samples/make_maison_de_ville.json`.
//!
//! L'état de la visite guidée est une préférence de l'utilisateur, gardée hors du projet comme
//! le thème (S14.7) ; les étapes sont déclarées dans `data/ui/tour.json`.

use std::sync::OnceLock;

use plancraft_model::read_archive;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{CommandInfo, Example, Query, Session};
use crate::{CommandError, Registry, Workspace};

/// Projet d'exemple fourni, en français.
static SAMPLE_FR: &[u8] = include_bytes!("../../../assets/samples/maison-plain-pied.plancraft");

/// Maison de ville à rénover, en français : projet de référence pour développer.
static TOWNHOUSE_FR: &[u8] = include_bytes!("../../../assets/samples/maison-de-ville.plancraft");

/// Chemin du projet d'exemple dans le dépôt, relatif à sa racine.
pub const SAMPLE_PATH: &str = "assets/samples/maison-plain-pied.plancraft";

/// Script qui produit le projet d'exemple, relatif à la racine du dépôt.
pub const SAMPLE_SCRIPT: &str = "scripts/samples/make_sample.json";

/// Chemin de la maison de ville dans le dépôt, relatif à sa racine.
pub const TOWNHOUSE_PATH: &str = "assets/samples/maison-de-ville.plancraft";

/// Script qui produit la maison de ville, relatif à la racine du dépôt.
pub const TOWNHOUSE_SCRIPT: &str = "scripts/samples/make_maison_de_ville.json";

/// Application inscrite dans l'archive du projet d'exemple : fixe, pour que le fichier ne
/// change pas à chaque version de l'application.
pub const SAMPLE_APPLICATION: &str = "PlanCraft";

/// Étapes de la visite, déclarées dans `data/ui/tour.json`.
static TOUR: &str = include_str!("../../../data/ui/tour.json");

/// Clé de l'état de la visite dans le stockage de l'application.
pub const TOUR_KEY: &str = "preferences/tour.json";

/// Exemple à ouvrir.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SampleKind {
    /// Maison de plain-pied, une feuille A3 : premier contact et visite guidée.
    #[default]
    SingleStorey,
    /// Maison de ville à rénover, trois niveaux, trois planches A0 : projet complet.
    Townhouse,
}

/// Exemples fournis, par langue ; le premier sert de repli.
fn samples(kind: SampleKind) -> [(&'static str, &'static [u8]); 1] {
    match kind {
        SampleKind::SingleStorey => [("fr", SAMPLE_FR)],
        SampleKind::Townhouse => [("fr", TOWNHOUSE_FR)],
    }
}

/// Octets de l'exemple `kind` pour `language` (repli : le premier fourni).
pub fn sample_bytes(kind: SampleKind, language: Option<&str>) -> &'static [u8] {
    let all = samples(kind);
    let wanted = language.unwrap_or("fr");
    all.iter()
        .find(|(l, _)| wanted == *l || wanted.starts_with(&format!("{l}-")))
        .unwrap_or(&all[0])
        .1
}

fn unavailable(detail: &str) -> CommandError {
    CommandError::new("sample_unavailable").param("detail", detail.to_owned())
}

// --- sample.open -----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenInput {
    /// Langue de l'exemple (BCP 47) ; sans exemple dans cette langue, l'exemple français.
    #[schemars(regex(pattern = r"^[a-z]{2,3}(-[A-Za-z0-9]{1,8})*$"))]
    pub language: Option<String>,
    /// Exemple à ouvrir ; par défaut la maison de plain-pied.
    #[serde(default)]
    pub sample: SampleKind,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct OpenOutput {
    /// Identifiant du document ouvert.
    pub doc: String,
    /// Identifiant de la copie, propre à chaque ouverture.
    pub project_id: Uuid,
}

/// `sample.open` (REQ-01, REQ-02) : ouvre une copie du projet d'exemple, sans chemin de
/// fichier ; `project.save` demande alors un chemin (`path_required`).
pub struct SampleOpen;
impl CommandInfo for SampleOpen {
    type Input = OpenInput;
    type Output = OpenOutput;
    const NAME: &'static str = "sample.open";
    const SUMMARY_KEY: &'static str = "sample-open-summary";
    const ERRORS: &'static [&'static str] = &["sample_unavailable"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{}"#,
        output: r#"{"doc": "doc-1", "project_id": "01a24f84-4c00-7000-8000-000000000001"}"#,
    }];
}

impl Session<Workspace> for SampleOpen {
    fn run(&self, input: OpenInput, ws: &mut Workspace) -> Result<OpenOutput, CommandError> {
        let bytes = sample_bytes(input.sample, input.language.as_deref());
        let opened = read_archive(bytes).map_err(|_| unavailable("unreadable"))?;
        let mut project = opened.project;
        // Copie : identifiant et dates propres, pour ne pas croiser les sauvegardes
        // automatiques de deux exemples ouverts.
        project.id = ws.new_id();
        project.created_at = ws.now();
        project.modified_at = project.created_at.clone();
        let project_id = project.id;
        let doc = ws.insert(crate::template::document(project, opened.assets));
        Ok(OpenOutput { doc, project_id })
    }
}

// --- Visite guidée ---------------------------------------------------------------------------

/// Étape de la visite : élément visé de l'interface et clés de ses textes.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TourStep {
    /// Identifiant stable de l'étape.
    pub id: String,
    /// Élément visé : `panel:<id>` ou `tool:<id>` ou zone de l'interface (`area:<id>`).
    pub target: String,
    /// Clé du titre (`tour-<id>-title`).
    pub title_key: String,
    /// Clé du texte (`tour-<id>-body`).
    pub body_key: String,
}

#[derive(Debug, Deserialize)]
struct TourFile {
    version: u32,
    steps: Vec<TourStep>,
}

/// Étapes de la visite, dans l'ordre.
pub fn tour_steps() -> &'static [TourStep] {
    static STEPS: OnceLock<Vec<TourStep>> = OnceLock::new();
    STEPS.get_or_init(|| {
        let f: TourFile = serde_json::from_str(TOUR).expect("data/ui/tour.json valide");
        assert_eq!(f.version, 1, "data/ui/tour.json : version 1 attendue");
        f.steps
    })
}

/// État de la visite.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TourState {
    /// Jamais terminée ni passée : proposée au démarrage.
    #[default]
    New,
    /// Terminée.
    Done,
    /// Passée (Échap ou Passer).
    Skipped,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TourRecord {
    pub state: TourState,
    /// Dernière étape affichée (à partir de 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<u32>,
}

/// État gardé de la visite (défaut : `new`).
pub fn tour_record(ws: &Workspace) -> TourRecord {
    ws.env()
        .data_read(TOUR_KEY)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StatusInput {}

#[derive(Debug, Serialize, JsonSchema)]
pub struct StatusOutput {
    /// `new` (à proposer au démarrage), `done` ou `skipped`.
    pub state: TourState,
    /// Dernière étape affichée (à partir de 1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<u32>,
    /// Vrai si l'écran d'accueil doit proposer la visite et l'exemple (REQ-05, REQ-08).
    pub offer: bool,
    /// Étapes de la visite, dans l'ordre (REQ-06).
    pub steps: Vec<TourStep>,
}

/// `tour.status` : état de la visite et ses étapes.
pub struct TourStatus;
impl CommandInfo for TourStatus {
    type Input = StatusInput;
    type Output = StatusOutput;
    const NAME: &'static str = "tour.status";
    const SUMMARY_KEY: &'static str = "tour-status-summary";
}

impl Query<Workspace> for TourStatus {
    fn run(&self, _: StatusInput, ws: &Workspace) -> Result<StatusOutput, CommandError> {
        let r = tour_record(ws);
        Ok(StatusOutput {
            state: r.state,
            step: r.step,
            offer: r.state == TourState::New,
            steps: tour_steps().to_vec(),
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// `new` (la visite sera reproposée), `done` ou `skipped`.
    pub state: TourState,
    /// Dernière étape affichée, de 1 au nombre d'étapes.
    #[schemars(range(min = 1))]
    pub step: Option<u32>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetOutput {
    pub state: TourState,
}

/// `tour.set` (REQ-07, REQ-08) : préférence de l'utilisateur, hors historique et hors projet.
pub struct TourSet;
impl CommandInfo for TourSet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "tour.set";
    const SUMMARY_KEY: &'static str = "tour-set-summary";
    const ERRORS: &'static [&'static str] = &["invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"state": "skipped", "step": 2}"#,
        output: r#"{"state": "skipped"}"#,
    }];
}

impl Session<Workspace> for TourSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<SetOutput, CommandError> {
        let count = tour_steps().len() as u32;
        if input.step.is_some_and(|s| s == 0 || s > count) {
            return Err(CommandError::new("invalid_input")
                .param("detail", "step_out_of_range")
                .at("/step"));
        }
        let record = TourRecord {
            state: input.state,
            step: input.step,
        };
        let bytes = serde_json::to_vec(&record).expect("préférence sérialisable");
        // Hôte sans stockage : l'état n'est pas gardé, la visite sera reproposée.
        let _ = ws.env().data_write(TOUR_KEY, &bytes);
        Ok(SetOutput { state: input.state })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(SampleOpen)?;
    reg.register_query(TourStatus)?;
    reg.register_session(TourSet)
}
