//! Fournisseurs livrés (S14.25/REQ-01), décrits par `data/assistant/providers.json` : adresse,
//! format d'échange, liens, modèle conseillé et coût estimé.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{ProviderId, Usage};

const DATA: &str = include_str!("../../../../data/assistant/providers.json");

/// Où tourne le modèle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    /// Service en ligne, avec la clé de l'utilisateur.
    Online,
    /// Logiciel de l'ordinateur, sans clé.
    Local,
    /// Adresse saisie par l'utilisateur.
    Custom,
}

/// Format d'échange du service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// Messages d'Anthropic.
    Messages,
    /// `POST /responses`.
    Responses,
    /// `POST /chat/completions`.
    Chat,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Info {
    pub id: ProviderId,
    pub name: String,
    pub kind: ProviderKind,
    pub format: Format,
    /// Absente pour une adresse saisie.
    #[serde(default)]
    pub base_url: String,
    pub key_url: Option<String>,
    pub pricing_url: Option<String>,
    pub billing_url: Option<String>,
    pub download_url: Option<String>,
    /// Coût d'une demande, en centièmes de dollar américain : de, à. Calculé, pas mesuré.
    pub cost_cents: Option<[u32; 2]>,
    /// Modèles conseillés, dans l'ordre (famille pour Anthropic).
    #[serde(default)]
    pub recommended: Vec<String>,
    /// Début du nom des modèles de conversation, quand le service en annonce d'autres.
    #[serde(default)]
    pub family: String,
    /// Prix par million de jetons lus et écrits, en dollars américains.
    #[serde(default)]
    pub prices: BTreeMap<String, [f64; 2]>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalogue {
    pub estimated_on: String,
    pub providers: Vec<Info>,
}

pub fn catalogue() -> &'static Catalogue {
    static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();
    CATALOGUE
        .get_or_init(|| serde_json::from_str(DATA).expect("data/assistant/providers.json valide"))
}

pub fn info(id: ProviderId) -> &'static Info {
    catalogue()
        .providers
        .iter()
        .find(|p| p.id == id)
        .expect("chaque fournisseur est au catalogue")
}

/// Coût estimé d'une demande, en centièmes de dollar américain, si le prix du modèle est connu.
pub fn cost(info: &Info, model: &str, usage: Usage) -> Option<f64> {
    let [read, written] = info.prices.get(model)?;
    let cents =
        (usage.input_tokens as f64 * read + usage.output_tokens as f64 * written) / 10_000.0;
    Some((cents * 10.0).ceil() / 10.0)
}

/// Pages que l'interface peut ouvrir dans le navigateur : celles du catalogue, à l'identique.
pub fn is_link(url: &str) -> bool {
    catalogue().providers.iter().any(|p| {
        [&p.key_url, &p.pricing_url, &p.billing_url, &p.download_url]
            .into_iter()
            .flatten()
            .any(|u| u == url)
    })
}
