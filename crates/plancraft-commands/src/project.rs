//! Espace de travail (documents ouverts) et commandes du projet (S01.1).

use std::collections::BTreeMap;
use std::sync::Arc;

use plancraft_model::{format_utc_millis, project_schema, Project, Timestamp, SCHEMA_VERSION};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{CommandError, CommandInfo, Query, Registry, Session};

/// Horloge et source d'aléa fournies par l'hôte (application, CLI, navigateur, tests).
///
/// Les commandes ne lisent jamais l'horloge système elles-mêmes : elles restent déterministes
/// en test et compilent pour wasm32, où l'hôte JavaScript fournit l'instant et l'aléa.
pub trait Env: Send + Sync {
    /// Instant courant, en millisecondes depuis l'époque Unix.
    fn now_millis(&self) -> i64;
    /// 10 octets aléatoires pour un identifiant UUID v7.
    fn random_bytes(&self) -> [u8; 10];
}

/// Environnement du système hôte (hors wasm32) : horloge système, aléa de la bibliothèque
/// standard (non cryptographique, suffisant pour des identifiants).
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Default)]
pub struct SystemEnv;

#[cfg(not(target_arch = "wasm32"))]
impl Env for SystemEnv {
    fn now_millis(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn random_bytes(&self) -> [u8; 10] {
        use std::hash::{BuildHasher, Hasher};
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let mut out = [0u8; 10];
        for chunk in out.chunks_mut(8) {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
            chunk.copy_from_slice(&h.finish().to_le_bytes()[..chunk.len()]);
        }
        out
    }
}

/// Document ouvert : un projet en mémoire.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub project: Project,
}

/// Espace de travail : les documents ouverts, désignés par leur identifiant `doc`.
#[derive(Clone)]
pub struct Workspace {
    pub docs: BTreeMap<String, Document>,
    next_doc: u64,
    env: Arc<dyn Env>,
}

impl Workspace {
    pub fn new(env: Arc<dyn Env>) -> Self {
        Self {
            docs: BTreeMap::new(),
            next_doc: 1,
            env,
        }
    }

    /// Nouvel identifiant UUID v7 (ordonné dans le temps).
    pub fn new_id(&self) -> Uuid {
        let ms = self.env.now_millis().max(0) as u64;
        uuid::Builder::from_unix_timestamp_millis(ms, &self.env.random_bytes()).into_uuid()
    }

    /// Instant courant en UTC.
    pub fn now(&self) -> Timestamp {
        Timestamp(format_utc_millis(self.env.now_millis()))
    }

    /// Ajoute un document et renvoie son identifiant (`doc-1`, `doc-2`…).
    pub fn insert(&mut self, project: Project) -> String {
        let doc = format!("doc-{}", self.next_doc);
        self.next_doc += 1;
        self.docs.insert(doc.clone(), Document { project });
        doc
    }
}

// --- project.new -----------------------------------------------------------------------------

/// Entrée de `project.new`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewInput {
    /// Nom du projet.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Pays, code ISO 3166-1 alpha-2 (défaut `FR`).
    #[schemars(regex(pattern = r"^[A-Z]{2}$"))]
    pub country: Option<String>,
    /// Langue des documents, BCP 47 (défaut : celle du pays).
    #[schemars(regex(pattern = r"^[a-z]{2,3}(-[A-Za-z0-9]{1,8})*$"))]
    pub language: Option<String>,
    /// Gabarit de départ (S01.6).
    pub template_id: Option<String>,
}

/// Sortie de `project.new`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct NewOutput {
    /// Identifiant du document ouvert, à redonner à chaque commande sur ce projet.
    pub doc: String,
    /// Identifiant stable du projet.
    pub project_id: Uuid,
}

pub struct ProjectNew;
impl CommandInfo for ProjectNew {
    type Input = NewInput;
    type Output = NewOutput;
    const NAME: &'static str = "project.new";
    const SUMMARY_KEY: &'static str = "project-new-summary";
    const ERRORS: &'static [&'static str] = &["template_not_found"];
}
impl Session<Workspace> for ProjectNew {
    fn run(&self, input: NewInput, ws: &mut Workspace) -> Result<NewOutput, CommandError> {
        if let Some(t) = input.template_id {
            // Les gabarits arrivent avec S01.6 : aucun n'existe encore.
            return Err(CommandError::new("template_not_found")
                .param("template_id", t)
                .at("/template_id"));
        }
        let country = input.country.as_deref().unwrap_or("FR");
        let project = Project::new(
            ws.new_id(),
            ws.new_id(),
            input.name,
            country,
            input.language.as_deref(),
            ws.now(),
        );
        let project_id = project.id;
        let doc = ws.insert(project);
        Ok(NewOutput { doc, project_id })
    }
}

// --- project.describe_schema -----------------------------------------------------------------

/// Entrée de `project.describe_schema` : aucun paramètre.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DescribeSchemaInput {}

/// Sortie de `project.describe_schema`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DescribeSchemaOutput {
    /// Version courante du schéma de `project.json`.
    pub schema_version: u32,
    /// Schéma JSON Schema 2020-12 de `project.json`.
    pub schema: Value,
}

pub struct ProjectDescribeSchema;
impl CommandInfo for ProjectDescribeSchema {
    type Input = DescribeSchemaInput;
    type Output = DescribeSchemaOutput;
    const NAME: &'static str = "project.describe_schema";
    const SUMMARY_KEY: &'static str = "project-describe-schema-summary";
}
impl Query<Workspace> for ProjectDescribeSchema {
    fn run(
        &self,
        _: DescribeSchemaInput,
        _: &Workspace,
    ) -> Result<DescribeSchemaOutput, CommandError> {
        Ok(DescribeSchemaOutput {
            schema_version: SCHEMA_VERSION,
            schema: project_schema(),
        })
    }
}

/// Enregistre les commandes du projet.
pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(ProjectNew)?;
    reg.register_query(ProjectDescribeSchema)
}

/// Registre complet de PlanCraft : commandes intégrées et commandes métier.
/// L'interface, la CLI et le serveur MCP l'utilisent tous (INV-2).
pub fn registry() -> Registry<Workspace> {
    let mut reg = Registry::new();
    register(&mut reg).expect("commandes du projet valides");
    reg
}

/// Conversion d'une erreur de lecture du format en erreur de commande.
pub fn format_error(e: plancraft_model::FormatError) -> CommandError {
    let field = if e.path.is_empty() {
        "/".to_owned()
    } else {
        e.path.clone()
    };
    let mut err = CommandError::new(e.code)
        .at(e.path)
        .param("field", field)
        .param("detail", e.detail);
    if let Some(v) = e.found_version {
        err = err.param("found", v).param("supported", SCHEMA_VERSION);
    }
    err
}
