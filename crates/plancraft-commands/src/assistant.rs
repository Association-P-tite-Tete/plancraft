//! Assistant intégré (S14.13) : `assistant.ask`, `assistant.configure` ; choix du fournisseur
//! (S14.25) : `assistant.providers`, `assistant.test`.
//!
//! - `assistant.ask` confie une demande écrite à un fournisseur de modèle ([`AssistantProvider`])
//!   et rend une proposition (`proposal.create`, S13.2) ou une question, jamais une modification
//!   (REQ-07). L'assistant n'a aucune commande privée (INV-2) : il lit le projet par les
//!   commandes de lecture du registre et ne peut écrire que par `proposal.create`.
//! - `assistant.configure` choisit le fournisseur ; la clé va au trousseau du système par
//!   [`Env::secret_set`](crate::Env::secret_set), jamais dans le projet, les préférences ni un
//!   journal (REQ-11). Réservée à l'interface et à la CLI : une clé ne transite pas par un agent.
//!
//! Chaque clé est rangée sous le nom de son fournisseur, et de son adresse quand l'utilisateur l'a
//! saisie : elle ne sert qu'à cet hôte (S14.25/REQ-06, REQ-07).
//!
//! Le modèle lit des textes écrits par d'autres (noms, notes, fichiers importés) : ses commandes
//! sont limitées à ce qui reste dans le document demandé ([`offered`]), sans accès aux fichiers de
//! la machine, au réseau ni aux autres projets.

mod address;
mod anthropic;
mod catalogue;
mod compatible;
mod wire;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::command::Example;
use crate::command::Kind;
use crate::progress::Progress;
use crate::project::{Env, Workspace};
use crate::proposal::{self, ProposalSource, ProposalStep};
use crate::{CommandError, CommandInfo, Origin, Query, Registry};

pub use address::Address;
use catalogue::{catalogue, info, Info};
pub use catalogue::{is_link, ProviderKind};

/// Commandes offertes à l'interface et à la CLI, pas aux agents MCP.
pub const INTERFACE_ONLY: &[&str] = &[
    "assistant.configure",
    "assistant.providers",
    "assistant.test",
];

/// Réglage de l'assistant dans le stockage de l'application (sans la clé).
pub const CONFIG_KEY: &str = "preferences/assistant.json";
/// Modèle laissé au choix du fournisseur : le plus récent de sa gamme conseillée.
pub const AUTO_MODEL: &str = "auto";

/// Échanges au plus avec le fournisseur pour une demande.
const MAX_TURNS: usize = 24;
/// Appels d'outils exécutés par réponse du modèle.
const MAX_CALLS: usize = 32;
/// Mémoire de travail d'un modèle, en jetons, sous laquelle il ne peut pas tenir une demande :
/// consignes, schémas de commandes et lecture du projet.
const MIN_CONTEXT: u64 = 16_000;
/// Taille au plus d'un résultat de lecture envoyé au fournisseur, en octets.
const MAX_RESULT: usize = 80_000;

const SYSTEM: &str = include_str!("../../../data/assistant/system.md");
const TOOLS: &str = include_str!("../../../data/assistant/tools.json");

// --- Fournisseurs ----------------------------------------------------------------------------

/// Outil offert au modèle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// Début d'une demande : consignes, outils et texte de l'utilisateur.
#[derive(Debug, Clone, PartialEq)]
pub struct Brief {
    pub system: String,
    pub tools: Vec<ToolSpec>,
    pub text: String,
}

/// Appel d'outil demandé par le modèle.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub input: Value,
}

/// Résultat d'un appel d'outil, rendu au modèle.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    pub id: String,
    pub content: String,
    pub is_error: bool,
}

/// Jetons lus et écrits par le modèle, tels que son fournisseur les annonce (S14.25/REQ-14).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

/// Réponse du modèle : des appels d'outils, ou un texte qui termine la demande.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<ToolCall>,
    /// `None` si le fournisseur ne l'annonce pas.
    pub usage: Option<Usage>,
}

/// Fournisseur de modèle, interchangeable.
pub trait AssistantProvider: Send + Sync {
    /// Ouvre l'échange d'une demande ; rien n'est envoyé avant [`Conversation::next`].
    fn start(&self, brief: Brief) -> Box<dyn Conversation>;
}

/// Échange en cours avec un fournisseur, qui en garde l'historique à son format.
pub trait Conversation {
    /// Envoie les résultats des appels précédents (aucun au premier tour) et rend la réponse.
    fn next(&mut self, env: &dyn Env, results: Vec<ToolResult>) -> Result<Reply, CommandError>;

    /// Modèle retenu, connu après le premier échange.
    fn model(&self) -> Option<&str> {
        None
    }

    /// Mémoire de travail du modèle chargé, en jetons, si le service l'annonce.
    fn context(&self, _: &dyn Env) -> Option<u64> {
        None
    }
}

/// Erreur `assistant_failed` : `reason` est un code stable (`auth`, `network`, `rate_limited`,
/// `refused`, `too_long`, `billing`, `model`, `context`, `provider`), `detail` le message
/// d'origine, sans la clé.
pub fn failed(reason: &str, detail: impl Into<String>) -> CommandError {
    CommandError::new("assistant_failed")
        .param("reason", reason)
        .param("detail", detail.into())
}

/// Fournisseur livré.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ProviderId {
    /// Anthropic (modèles Claude), avec la clé de l'utilisateur.
    Anthropic,
    /// OpenAI, avec la clé de l'utilisateur.
    OpenAi,
    /// Mistral, avec la clé de l'utilisateur.
    Mistral,
    /// Google (modèles Gemini), avec la clé de l'utilisateur.
    Google,
    /// Ollama, ouvert sur l'ordinateur ; sans clé.
    Ollama,
    /// LM Studio, ouvert sur l'ordinateur ; sans clé.
    LmStudio,
    /// Autre service compatible, à l'adresse `base_url`.
    Custom,
}

impl ProviderId {
    pub fn name(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::OpenAi => "openai",
            Self::Mistral => "mistral",
            Self::Google => "google",
            Self::Ollama => "ollama",
            Self::LmStudio => "lmstudio",
            Self::Custom => "custom",
        }
    }
}

// --- Réglage ---------------------------------------------------------------------------------

/// Version du fichier [`CONFIG_KEY`] ; la version 1 (S14.13) n'avait qu'un fournisseur.
const CONFIG_VERSION: u32 = 2;

/// Fichier [`CONFIG_KEY`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Config {
    version: u32,
    provider: ProviderId,
    /// Adresse saisie, gardée quand un autre fournisseur est choisi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base_url: Option<String>,
    model: String,
    /// `assistant.ask` peut servir.
    configured: bool,
    /// Noms des clés rangées au trousseau (évite de l'interroger pour afficher l'état).
    #[serde(default)]
    keys: BTreeSet<String>,
}

fn config(ws: &Workspace) -> Option<Config> {
    let bytes = ws.env().data_read(CONFIG_KEY).ok()?;
    let mut c: Config = serde_json::from_slice(&bytes).ok()?;
    if c.version == 1 && c.configured {
        c.keys.insert(format!("assistant.{}", c.provider.name()));
    }
    Some(c)
}

impl Config {
    /// Service réglé ; `None` si l'adresse enregistrée n'est plus acceptée.
    fn service(&self) -> Option<Service> {
        Service::new(self.provider, self.base_url.as_deref()).ok()
    }

    fn output(&self) -> ConfigureOutput {
        ConfigureOutput {
            provider: self.provider.name().to_owned(),
            base_url: self
                .base_url
                .clone()
                .filter(|_| self.provider == ProviderId::Custom),
            model: self.model.clone(),
            configured: self.configured,
        }
    }
}

/// Service visé : fournisseur, et adresse s'il est saisi.
struct Service {
    info: &'static Info,
    address: Option<Address>,
}

impl Service {
    fn new(id: ProviderId, base_url: Option<&str>) -> Result<Self, CommandError> {
        let address =
            match (id, base_url) {
                (ProviderId::Custom, None) => return Err(invalid("base_url")),
                (ProviderId::Custom, Some(url)) => Some(Address::parse(url).ok_or_else(|| {
                    CommandError::new("assistant_address_refused").at("/base_url")
                })?),
                _ => None,
            };
        Ok(Self {
            info: info(id),
            address,
        })
    }

    /// Demandé par une commande : `base_url` n'a de sens que pour une adresse saisie, et
    /// reprend celle qui est réglée.
    fn asked(
        id: ProviderId,
        base_url: Option<&str>,
        saved: Option<&Config>,
    ) -> Result<Self, CommandError> {
        if id != ProviderId::Custom && base_url.is_some() {
            return Err(invalid("base_url"));
        }
        Self::new(
            id,
            base_url.or_else(|| saved.and_then(|c| c.base_url.as_deref())),
        )
    }

    /// Nom de la clé au trousseau : une par fournisseur, une par adresse saisie (hôte et port).
    fn secret(&self) -> String {
        let name = self.info.id.name();
        match &self.address {
            Some(a) => format!("assistant.{name}.{}", a.origin()),
            None => format!("assistant.{name}"),
        }
    }

    /// Logiciel de l'ordinateur : aucune clé, jamais.
    fn keyless(&self) -> bool {
        self.info.kind == ProviderKind::Local
    }

    /// Utilisable sans clé : logiciel de l'ordinateur, ou adresse saisie qui y mène.
    fn key_optional(&self) -> bool {
        self.keyless() || self.address.as_ref().is_some_and(Address::is_local)
    }

    fn connect(&self, key: Option<String>, model: String) -> Arc<dyn AssistantProvider> {
        let base = self
            .address
            .as_ref()
            .map_or(self.info.base_url.as_str(), Address::base);
        if self.info.id == ProviderId::Anthropic {
            let family = self.info.recommended.first().map_or("", String::as_str);
            let key = key.unwrap_or_default();
            return Arc::new(anthropic::Anthropic::new(base, family, key, model));
        }
        let key = key.filter(|_| !self.keyless());
        Arc::new(compatible::Compatible {
            info: self.info,
            wire: wire::Wire::bearer(base, key),
            model,
        })
    }
}

fn invalid(field: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("field", format!("/{field}"))
        .at(format!("/{field}"))
}

/// Clé saisie, sans les espaces d'un copier-coller. Un caractère impossible dans un en-tête est
/// refusé ici, sans recopier la clé dans l'erreur.
fn typed_key(key: &str) -> Result<&str, CommandError> {
    let key = key.trim();
    if key.chars().all(|c| c.is_ascii_graphic()) {
        Ok(key)
    } else {
        Err(invalid("api_key"))
    }
}

/// Nom à afficher du fournisseur `id` ; vide s'il est inconnu ou saisi.
pub fn provider_name(id: &str) -> &'static str {
    let mut all = catalogue().providers.iter();
    all.find(|p| p.id.name() == id)
        .map_or("", |p| p.name.as_str())
}

/// État de l'assistant, pour l'interface : `null` tant que rien n'est réglé.
pub fn status(ws: &Workspace) -> Option<ConfigureOutput> {
    if ws.assistant().is_some() {
        return Some(ConfigureOutput {
            provider: "test".to_owned(),
            base_url: None,
            model: AUTO_MODEL.to_owned(),
            configured: true,
        });
    }
    config(ws).map(|c| c.output())
}

fn keychain(e: crate::project::IoError) -> CommandError {
    CommandError::new("keychain_unavailable").param("detail", e.detail)
}

fn missing() -> CommandError {
    CommandError::new("assistant_not_configured")
}

/// Clé rangée pour `service`, et lui seul ; `None` s'il s'en passe.
fn saved_key(
    ws: &Workspace,
    service: &Service,
    saved: Option<&Config>,
) -> Result<Option<String>, CommandError> {
    let name = service.secret();
    let key = if !service.keyless() && saved.is_some_and(|c| c.keys.contains(&name)) {
        ws.env().secret_get(&name).map_err(keychain)?
    } else {
        None
    };
    if key.is_none() && !service.key_optional() {
        return Err(missing());
    }
    Ok(key)
}

/// Fournisseur de la session (tests), sinon celui réglé par l'utilisateur.
fn provider(
    ws: &Workspace,
) -> Result<(Arc<dyn AssistantProvider>, Option<&'static Info>), CommandError> {
    if let Some(p) = ws.assistant() {
        return Ok((p.clone(), None));
    }
    let c = config(ws).filter(|c| c.configured).ok_or_else(missing)?;
    let service = c.service().ok_or_else(missing)?;
    let key = saved_key(ws, &service, Some(&c))?;
    Ok((service.connect(key, c.model), Some(service.info)))
}

// --- assistant.configure ---------------------------------------------------------------------

/// Entrée de `assistant.configure`. Sans `Debug` : elle porte la clé.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfigureInput {
    /// Fournisseur du modèle.
    pub provider: ProviderId,
    /// Adresse du service, pour `custom` seulement : `https`, ou `http` sur l'ordinateur même.
    /// Absente : l'adresse déjà réglée est gardée.
    pub base_url: Option<String>,
    /// Clé de l'utilisateur, rangée au trousseau du système pour ce fournisseur et cette adresse
    /// seulement. Absente : la clé déjà rangée est gardée ; vide : elle est retirée du trousseau.
    pub api_key: Option<String>,
    /// Modèle du fournisseur ; `auto` (défaut) : celui que PlanCraft conseille.
    #[schemars(length(min = 1))]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ConfigureOutput {
    pub provider: String,
    /// Adresse du service, pour `custom`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    pub model: String,
    /// `assistant.ask` peut servir : une clé est rangée, ou le service s'en passe.
    pub configured: bool,
}

pub struct AssistantConfigure;
impl CommandInfo for AssistantConfigure {
    type Input = ConfigureInput;
    type Output = ConfigureOutput;
    const NAME: &'static str = "assistant.configure";
    const SUMMARY_KEY: &'static str = "assistant-configure-summary";
    const ERRORS: &'static [&'static str] = &[
        "assistant_address_refused",
        "keychain_unavailable",
        "storage_failed",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"provider": "mistral", "model": "auto"}"#,
        output: r#"{"provider": "mistral", "model": "auto", "configured": false}"#,
    }];
}

impl crate::Session<Workspace> for AssistantConfigure {
    fn run(
        &self,
        input: ConfigureInput,
        ws: &mut Workspace,
    ) -> Result<ConfigureOutput, CommandError> {
        let env = ws.env();
        let saved = config(ws);
        let service = Service::asked(input.provider, input.base_url.as_deref(), saved.as_ref())?;
        let secret = service.secret();
        let key = input.api_key.as_deref().map(typed_key).transpose()?;
        if service.keyless() && key.is_some_and(|k| !k.is_empty()) {
            return Err(invalid("api_key"));
        }
        let mut keys = saved.as_ref().map(|c| c.keys.clone()).unwrap_or_default();
        match key {
            Some("") if service.keyless() => {}
            Some("") => {
                env.secret_delete(&secret).map_err(keychain)?;
                keys.remove(&secret);
            }
            Some(key) => {
                env.secret_set(&secret, key).map_err(keychain)?;
                keys.insert(secret.clone());
            }
            None => {}
        }
        // Une seule adresse saisie à la fois : la clé de la précédente ne reste pas au trousseau.
        if service.address.is_some() {
            let old: Vec<String> = keys
                .iter()
                .filter(|k| k.starts_with("assistant.custom.") && **k != secret)
                .cloned()
                .collect();
            for k in old {
                if env.secret_delete(&k).is_ok() {
                    keys.remove(&k);
                }
            }
        }
        // Le modèle choisi ne vaut que pour le même service.
        let model = saved
            .as_ref()
            .filter(|c| c.service().is_some_and(|s| s.secret() == secret))
            .map(|c| c.model.clone());
        let configured = if service.keyless() {
            // « Retirer » : l'assistant n'utilise plus ce logiciel.
            key != Some("")
        } else {
            keys.contains(&secret) || (service.key_optional() && key != Some(""))
        };
        let c = Config {
            version: CONFIG_VERSION,
            provider: input.provider,
            base_url: match &service.address {
                Some(a) => Some(a.base().to_owned()),
                None => saved.and_then(|c| c.base_url),
            },
            model: input
                .model
                .or(model)
                .unwrap_or_else(|| AUTO_MODEL.to_owned()),
            configured,
            keys,
        };
        env.data_write(
            CONFIG_KEY,
            &serde_json::to_vec_pretty(&c).expect("réglage sérialisable"),
        )
        .map_err(|e| CommandError::new("storage_failed").param("path", e.path))?;
        Ok(c.output())
    }
}

// --- assistant.providers ---------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProvidersInput {}

/// Coût estimé d'une demande, en centièmes de dollar américain.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CostEstimate {
    pub min_cents: u32,
    pub max_cents: u32,
}

/// Modèle installé sur l'ordinateur.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct LocalModel {
    pub id: String,
    /// Le modèle sait appeler les outils de PlanCraft ; absent si le logiciel ne le dit pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ProviderOutput {
    /// Valeur de `provider` pour `assistant.configure`.
    pub id: ProviderId,
    /// Nom à afficher ; vide pour une adresse saisie.
    pub name: String,
    pub kind: ProviderKind,
    /// Page où créer sa clé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pricing_url: Option<String>,
    /// Page où ajouter un moyen de paiement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing_url: Option<String>,
    /// Page où télécharger le logiciel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_estimate: Option<CostEstimate>,
    /// Date de l'estimation, AAAA-MM-JJ.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_on: Option<String>,
    /// Adresse réglée, pour `custom`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// Faux pour un logiciel de l'ordinateur qui n'est pas ouvert.
    pub available: bool,
    /// Utilisable tel quel : clé déjà rangée, ou logiciel ouvert.
    pub configured: bool,
    /// Modèles installés, pour un logiciel de l'ordinateur ouvert.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<LocalModel>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ProvidersOutput {
    pub providers: Vec<ProviderOutput>,
}

pub struct AssistantProviders;
impl CommandInfo for AssistantProviders {
    type Input = ProvidersInput;
    type Output = ProvidersOutput;
    const NAME: &'static str = "assistant.providers";
    const SUMMARY_KEY: &'static str = "assistant-providers-summary";
    const ERRORS: &'static [&'static str] = &[];
    const EXAMPLES: &'static [Example] = &[Example {
        input: "{}",
        output: r#"{"providers": [{"available": true, "billing_url": "https://admin.mistral.ai/organization/billing", "configured": false, "cost_estimate": {"max_cents": 15, "min_cents": 5}, "estimated_on": "2026-12-28", "id": "mistral", "key_url": "https://console.mistral.ai/api-keys", "kind": "online", "name": "Mistral", "pricing_url": "https://docs.mistral.ai/inference/pricing"}, {"available": true, "billing_url": "https://aistudio.google.com/apikey", "configured": false, "cost_estimate": {"max_cents": 30, "min_cents": 10}, "estimated_on": "2026-12-28", "id": "google", "key_url": "https://aistudio.google.com/apikey", "kind": "online", "name": "Google (Gemini)", "pricing_url": "https://aistudio.google.com/docs/pricing"}, {"available": true, "billing_url": "https://platform.openai.com/settings/organization/billing", "configured": false, "cost_estimate": {"max_cents": 40, "min_cents": 15}, "estimated_on": "2026-12-28", "id": "openai", "key_url": "https://platform.openai.com/api-keys", "kind": "online", "name": "OpenAI (ChatGPT)", "pricing_url": "https://developers.openai.com/api/docs/pricing"}, {"available": true, "billing_url": "https://platform.claude.com/spending/billing", "configured": false, "cost_estimate": {"max_cents": 70, "min_cents": 25}, "estimated_on": "2026-12-28", "id": "anthropic", "key_url": "https://platform.claude.com/keys/api-keys", "kind": "online", "name": "Anthropic (Claude)", "pricing_url": "https://platform.claude.com/docs/en/about-claude/pricing"}, {"available": false, "configured": false, "download_url": "https://ollama.com/download", "id": "ollama", "kind": "local", "name": "Ollama"}, {"available": false, "configured": false, "download_url": "https://lmstudio.ai/download", "id": "lmstudio", "kind": "local", "name": "LM Studio"}, {"available": true, "configured": false, "id": "custom", "kind": "custom", "name": ""}]}"#,
    }];
}

impl Query<Workspace> for AssistantProviders {
    fn run(&self, _: ProvidersInput, ws: &Workspace) -> Result<ProvidersOutput, CommandError> {
        let saved = config(ws);
        let list = catalogue();
        let providers = list
            .providers
            .iter()
            .map(|p| {
                let models = (p.kind == ProviderKind::Local)
                    .then(|| compatible::local_models(ws.env(), p))
                    .flatten();
                let service = Service::asked(p.id, None, saved.as_ref()).ok();
                let ready = service.as_ref().is_some_and(|s| {
                    s.key_optional() || saved.as_ref().is_some_and(|c| c.keys.contains(&s.secret()))
                });
                let available = p.kind != ProviderKind::Local || models.is_some();
                ProviderOutput {
                    id: p.id,
                    name: p.name.clone(),
                    kind: p.kind,
                    key_url: p.key_url.clone(),
                    pricing_url: p.pricing_url.clone(),
                    billing_url: p.billing_url.clone(),
                    download_url: p.download_url.clone(),
                    cost_estimate: p.cost_cents.map(|[min_cents, max_cents]| CostEstimate {
                        min_cents,
                        max_cents,
                    }),
                    estimated_on: p.cost_cents.map(|_| list.estimated_on.clone()),
                    base_url: service.and_then(|s| s.address).map(|a| a.base().to_owned()),
                    available,
                    configured: available && ready,
                    models,
                }
            })
            .collect();
        Ok(ProvidersOutput { providers })
    }
}

// --- assistant.test --------------------------------------------------------------------------

/// Entrée de `assistant.test`. Sans `Debug` : elle porte la clé.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TestInput {
    /// Fournisseur à essayer.
    pub provider: ProviderId,
    /// Adresse du service, pour `custom` seulement.
    pub base_url: Option<String>,
    /// Clé à essayer, sans l'enregistrer. Absente : celle rangée pour ce service.
    pub api_key: Option<String>,
    /// Modèle à essayer ; `auto` (défaut) : celui que PlanCraft conseille.
    #[schemars(length(min = 1))]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TestOutput {
    pub ok: bool,
    /// Modèle qui a répondu.
    pub model: String,
    /// Le modèle a su appeler un outil de PlanCraft.
    pub tools: bool,
}

/// Texte de l'essai : fixe, sans rien du projet (S14.25/REQ-10).
pub(crate) const TEST_TEXT: &str = "Connection test. Call the tool `describe_commands` once with \
    `{\"names\": [\"wall.create\"]}`, and nothing else.";

pub struct AssistantTest;
impl CommandInfo for AssistantTest {
    type Input = TestInput;
    type Output = TestOutput;
    const NAME: &'static str = "assistant.test";
    const SUMMARY_KEY: &'static str = "assistant-test-summary";
    const ERRORS: &'static [&'static str] = &[
        "assistant_address_refused",
        "assistant_failed",
        "assistant_not_configured",
        "keychain_unavailable",
        crate::codes::CANCELLED,
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"provider": "mistral"}"#,
        output: r#"{"ok": true, "model": "auto", "tools": true}"#,
    }];
    const LONG_RUNNING: bool = true;
}

/// Un seul échange, avec les vraies consignes et les vrais outils : un modèle qui passe l'essai a
/// la place et le savoir-faire qu'une demande exige.
fn test(
    reg: &Registry<Workspace>,
    input: Value,
    ws: &mut Workspace,
) -> Result<Value, CommandError> {
    let input: TestInput = proposal::parse(AssistantTest::NAME, input)?;
    let model = input.model.unwrap_or_else(|| AUTO_MODEL.to_owned());
    let provider = match ws.assistant() {
        Some(p) => p.clone(),
        None => {
            let saved = config(ws);
            let service =
                Service::asked(input.provider, input.base_url.as_deref(), saved.as_ref())?;
            let key = match input.api_key.as_deref().map(typed_key).transpose()? {
                Some(k) if !k.is_empty() => Some(k.to_owned()),
                _ => saved_key(ws, &service, saved.as_ref())?,
            };
            service.connect(key, model.clone())
        }
    };
    ws.progress(0, "assistant-progress-testing")?;
    let mut talk = provider.start(Brief {
        system: system(reg),
        tools: tools(),
        text: TEST_TEXT.to_owned(),
    });
    let reply = talk.next(ws.env(), Vec::new());
    // Avant l'erreur ou l'absence d'appel : une mémoire trop courte en est souvent la cause.
    if let Some(n) = talk.context(ws.env()).filter(|n| *n < MIN_CONTEXT) {
        return Err(failed("context", n.to_string()));
    }
    let tools = reply?.calls.iter().any(|c| c.name == "describe_commands");
    if !tools {
        return Err(failed("model", talk.model().unwrap_or(&model)));
    }
    Ok(json!(TestOutput {
        ok: true,
        model: talk.model().unwrap_or(&model).to_owned(),
        tools,
    }))
}

// --- assistant.ask ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AskInput {
    /// Document visé.
    pub doc: String,
    /// Demande de l'utilisateur, en une phrase (« ajoute une cloison entre la cuisine et le
    /// séjour »).
    #[schemars(length(min = 1))]
    pub text: String,
    /// Langue de la réponse, BCP 47 ; par défaut celle de l'interface.
    #[schemars(regex(pattern = r"^[a-z]{2,3}(-[A-Za-z0-9]{1,8})*$"))]
    pub language: Option<String>,
}

/// Une proposition à valider, ou une question de l'assistant.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct AskOutput {
    /// Proposition créée (`proposal.preview`, `proposal.apply`, `proposal.discard`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposal_id: Option<String>,
    /// Précision demandée par l'assistant, ou raison pour laquelle il ne propose rien.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    /// Consommation de la demande, si le fournisseur l'annonce.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<AskUsage>,
}

/// Consommation d'une demande, tous échanges compris.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct AskUsage {
    /// Jetons lus par le modèle.
    pub input_tokens: u64,
    /// Jetons écrits par le modèle.
    pub output_tokens: u64,
    /// Coût estimé en centièmes de dollar américain, sans remise, si le prix du modèle est connu.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_cents: Option<f64>,
}

pub struct AssistantAsk;
impl CommandInfo for AssistantAsk {
    type Input = AskInput;
    type Output = AskOutput;
    const NAME: &'static str = "assistant.ask";
    const SUMMARY_KEY: &'static str = "assistant-ask-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "assistant_not_configured",
        "assistant_failed",
        "keychain_unavailable",
        crate::codes::CANCELLED,
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "text": "ajoute une cloison"}"#,
        output: r#"{"question": "Entre quelles pièces ?"}"#,
    }];
    const LONG_RUNNING: bool = true;
}

/// Propriétés d'entrée qui touchent la machine ou le réseau.
const HOST_FIELDS: &[&str] = &["path", "file_path", "reference_path", "url"];
/// Lectures utiles sans document : catalogues livrés avec l'application.
const CATALOGUES: &[&str] = &["library.search", "library.list", "rules.get", "rules.list"];

/// Nature d'une commande offerte à l'assistant, `None` si elle ne l'est pas : seulement lire
/// le document demandé ou les catalogues livrés, ou en proposer une modification ; ni fichier de
/// la machine, ni réseau, ni commande longue, ni suite de commandes qui en cacherait une.
pub fn offered(reg: &Registry<Workspace>, name: &str) -> Option<Kind> {
    let kind = reg.entry(name).ok()?.kind();
    let schema = reg.input_schema(name).ok()?;
    let props = schema["properties"].as_object()?;
    let local = props.contains_key("doc") || CATALOGUES.contains(&name);
    let host = props.keys().any(|k| HOST_FIELDS.contains(&k.as_str()));
    let excluded = host
        || !local
        || kind == Kind::Session
        || reg.is_long_running(name)
        || name == "command.sequence"
        || name.starts_with("cadastre.")
        || name.starts_with("test.");
    (!excluded).then_some(kind)
}

fn tools() -> Vec<ToolSpec> {
    serde_json::from_str(TOOLS).expect("data/assistant/tools.json valide")
}

/// Consignes : texte fixe et catalogue des commandes offertes (`command.list`, INV-2).
fn system(reg: &Registry<Workspace>) -> String {
    let of = |kind: Kind| {
        reg.names()
            .into_iter()
            .filter(|n| offered(reg, n) == Some(kind))
            .collect::<Vec<_>>()
            .join(", ")
    };
    SYSTEM
        .replace("{read}", &of(Kind::Read))
        .replace("{write}", &of(Kind::Write))
}

/// Demande telle qu'envoyée : langue, niveau actif et texte de l'utilisateur.
fn request(ws: &Workspace, input: &AskInput) -> Result<String, CommandError> {
    let d = ws.doc(&input.doc)?;
    let language = input
        .language
        .clone()
        .unwrap_or_else(|| crate::language::current(ws));
    let level = d
        .views
        .get(crate::view::DEFAULT_VIEW)
        .and_then(|v| v.level_id)
        .or_else(|| d.project.levels.first().map(|l| l.id));
    let context = json!({ "language": language, "active_level_id": level });
    Ok(format!("{context}\n\n{}", input.text))
}

fn error_json(e: &CommandError) -> String {
    json!({"code": e.code, "path": e.path, "params": e.params}).to_string()
}

fn field<'a>(input: &'a Value, name: &str) -> Result<&'a Value, CommandError> {
    input.get(name).ok_or_else(|| {
        CommandError::new(crate::codes::INVALID_INPUT)
            .param("field", format!("/{name}"))
            .at(format!("/{name}"))
    })
}

fn not_offered(name: &str) -> CommandError {
    CommandError::new(crate::codes::COMMAND_NOT_FOUND).param("name", name)
}

/// Exécute un appel d'outil du modèle ; `create_proposal` réussi rend l'identifiant.
fn call(
    reg: &Registry<Workspace>,
    ws: &mut Workspace,
    ask: &AskInput,
    call: &ToolCall,
) -> Result<(String, Option<String>), CommandError> {
    match call.name.as_str() {
        "describe_commands" => {
            let names = field(&call.input, "names")?;
            let out: Vec<Value> = names
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|n| match (offered(reg, n), reg.input_schema(n)) {
                    (Some(_), Ok(schema)) => json!({"name": n, "input_schema": schema}),
                    _ => json!({"name": n, "error": crate::codes::COMMAND_NOT_FOUND}),
                })
                .collect();
            Ok((Value::from(out).to_string(), None))
        }
        "read_project" => {
            let name = field(&call.input, "command")?.as_str().unwrap_or_default();
            if offered(reg, name) != Some(Kind::Read) {
                return Err(not_offered(name));
            }
            let mut input = call.input.get("input").cloned().unwrap_or(json!({}));
            if reg.input_schema(name)?["properties"].get("doc").is_some() {
                input = proposal::aimed(&input, &ask.doc);
            }
            let out = reg.execute(name, input, ws)?.output.to_string();
            if out.len() > MAX_RESULT {
                return Err(CommandError::new("result_too_large").param("max", MAX_RESULT as u64));
            }
            Ok((out, None))
        }
        "create_proposal" => {
            let steps: Vec<ProposalStep> =
                serde_json::from_value(field(&call.input, "steps")?.clone()).map_err(|e| {
                    CommandError::new(crate::codes::INVALID_INPUT)
                        .param("field", "/steps")
                        .param("detail", e.to_string())
                })?;
            if let Some(s) = steps
                .iter()
                .find(|s| offered(reg, &s.command) != Some(Kind::Write))
            {
                return Err(not_offered(&s.command));
            }
            let title = field(&call.input, "title")?;
            let out = reg.execute(
                "proposal.create",
                json!({"doc": ask.doc, "title": title, "steps": steps}),
                ws,
            )?;
            let id = out.output["proposal_id"]
                .as_str()
                .expect("proposal.create rend proposal_id")
                .to_owned();
            proposal::credit(
                ws,
                &ask.doc,
                &id,
                ProposalSource::Assistant,
                Some(ask.text.clone()),
            )?;
            Ok((out.output.to_string(), Some(id)))
        }
        other => Err(not_offered(other)),
    }
}

fn ask(reg: &Registry<Workspace>, input: Value, ws: &mut Workspace) -> Result<Value, CommandError> {
    let input: AskInput = proposal::parse(AssistantAsk::NAME, input)?;
    let text = request(ws, &input)?;
    let (provider, info) = provider(ws)?;
    let mut spent: Option<Usage> = None;
    let mut talk = provider.start(Brief {
        system: system(reg),
        tools: tools(),
        text,
    });
    let mut results = Vec::new();
    for turn in 0..MAX_TURNS {
        // Avancement et arrêt demandé, à chaque échange (S02.6).
        let percent = (turn * 100 / MAX_TURNS) as u8;
        let step = if turn == 0 {
            "assistant-progress-reading"
        } else {
            "assistant-progress-preparing"
        };
        ws.progress(percent, step)?;
        let reply = talk.next(ws.env(), std::mem::take(&mut results))?;
        if let Some(u) = reply.usage {
            let sum = spent.get_or_insert_default();
            sum.input_tokens = sum.input_tokens.saturating_add(u.input_tokens);
            sum.output_tokens = sum.output_tokens.saturating_add(u.output_tokens);
        }
        // Réponse de la commande, avec la consommation (REQ-14).
        let answer = |proposal_id: Option<String>, question: Option<&str>| {
            json!(AskOutput {
                proposal_id,
                question: question.map(str::to_owned),
                usage: spent.map(|u| AskUsage {
                    input_tokens: u.input_tokens,
                    output_tokens: u.output_tokens,
                    cost_cents: info
                        .zip(talk.model())
                        .and_then(|(i, m)| catalogue::cost(i, m, u)),
                }),
            })
        };
        if reply.calls.is_empty() {
            let question = reply.text.trim();
            if question.is_empty() {
                return Err(failed("provider", ""));
            }
            return Ok(answer(None, Some(question)));
        }
        for (i, c) in reply.calls.iter().enumerate() {
            ws.progress(percent, step)?;
            // Au-delà, l'appel n'est pas fait ; il lui faut quand même un résultat.
            let done = if i < MAX_CALLS {
                call(reg, ws, &input, c)
            } else {
                Err(failed("too_long", ""))
            };
            let (content, is_error) = match done {
                Ok((_, Some(id))) => return Ok(answer(Some(id), None)),
                Ok((out, None)) => (out, false),
                Err(e) => (error_json(&e), true),
            };
            results.push(ToolResult {
                id: c.id.clone(),
                content,
                is_error,
            });
        }
    }
    Err(failed("too_long", ""))
}

/// Exécute `assistant.ask` sans garder l'espace de travail partagé : l'échange avec le
/// fournisseur dure plusieurs secondes et tourne sur une copie, puis la proposition est ajoutée
/// au document s'il est encore ouvert. L'interface et les agents continuent pendant ce temps.
pub fn ask_shared(
    reg: &Registry<Workspace>,
    shared: &Mutex<Workspace>,
    input: Value,
    origin: Origin,
    progress: Option<Arc<dyn Progress>>,
) -> Result<Value, CommandError> {
    let lock = || shared.lock().unwrap_or_else(PoisonError::into_inner);
    let mut copy = lock().clone();
    copy.set_progress(progress);
    let doc = input["doc"].as_str().unwrap_or_default().to_owned();
    let project = copy.docs.get(&doc).map(|d| d.project.id);
    let out = reg
        .execute_from(AssistantAsk::NAME, input, &mut copy, origin)?
        .output;
    if let Some(id) = out["proposal_id"].as_str() {
        let p = proposal::proposal(&copy, &doc, id)?.clone();
        let mut ws = lock();
        let d = ws.doc_mut(&doc)?;
        if Some(d.project.id) == project {
            d.proposals.insert(id.to_owned(), p);
        }
    }
    Ok(out)
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_meta::<AssistantAsk>(Kind::Session, ask)?;
    reg.register_meta::<AssistantTest>(Kind::Read, test)?;
    reg.register_query(AssistantProviders)?;
    reg.register_session(AssistantConfigure)
}
