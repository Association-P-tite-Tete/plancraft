//! Mises à jour signées (S25.8), sans dépendance à la fenêtre.
//!
//! - [`Manifest`] : le manifeste `latest.json` publié avec chaque version (format de l'extension
//!   de mise à jour de Tauri : `version`, `notes`, `pub_date`, `platforms.<os>-<arch>.{url,
//!   signature}`).
//! - [`verify`] : signature minisign d'un paquet (texte de signature et clé publique encodés en
//!   base64, comme dans `tauri.conf.json`) ; toute autre clé donne `update_signature_invalid`.
//! - [`ManifestUpdater`] : un [`Updater`] complet au-dessus d'un [`Transport`] (requêtes) et d'un
//!   [`Installer`] (remplacement de l'application). Les tests s'en servent avec un serveur simulé ;
//!   l'application de bureau utilise l'extension de Tauri, qui suit les mêmes règles.
//!
//! Anonymat (REQ-03) : une requête porte seulement l'adresse fixe du manifeste ou du paquet et
//! l'en-tête [`user_agent`] (version, système, architecture) ; aucun identifiant, nom ni chemin.

use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use plancraft_commands::update::{Installed, Release, Updater, TIMEOUT_S};
use plancraft_commands::CommandError;
use serde::Deserialize;

/// Dépôt des versions publiées.
pub const RELEASES: &str = "https://github.com/Association-P-tite-Tete/plancraft/releases";
/// Adresse fixe du manifeste de la dernière version publiée.
pub const ENDPOINT: &str =
    "https://github.com/Association-P-tite-Tete/plancraft/releases/latest/download/latest.json";

/// Page des notes d'une version.
pub fn notes_url(version: &str) -> String {
    format!("{RELEASES}/tag/v{version}")
}

/// Seul en-tête propre à PlanCraft envoyé avec une requête de mise à jour (REQ-03).
pub fn user_agent(version: &str, os: &str, arch: &str) -> String {
    format!("PlanCraft/{version} ({os}; {arch})")
}

/// Clé de plateforme du manifeste (`linux-x86_64`, `windows-x86_64`, `darwin-aarch64`…).
pub fn platform_key(os: &str, arch: &str) -> String {
    let os = match os {
        "macos" => "darwin",
        o => o,
    };
    format!("{os}-{arch}")
}

/// Paquet d'une plateforme dans le manifeste.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Package {
    pub url: String,
    /// Signature minisign du paquet, encodée en base64.
    pub signature: String,
}

/// Manifeste `latest.json`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Manifest {
    pub version: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub pub_date: Option<String>,
    #[serde(default)]
    pub platforms: std::collections::BTreeMap<String, Package>,
}

impl Manifest {
    pub fn parse(bytes: &[u8]) -> Result<Self, CommandError> {
        serde_json::from_slice(bytes)
            .map_err(|e| unreachable_err().param("detail", format!("manifest: {e}")))
    }
}

fn unreachable_err() -> CommandError {
    CommandError::new("update_unreachable")
}

fn signature_err(detail: &str) -> CommandError {
    CommandError::new("update_signature_invalid").param("detail", detail.to_owned())
}

/// Numéro de version comparable : `x.y.z` puis pré-version (une pré-version précède la version).
fn version_key(v: &str) -> Option<(Vec<u64>, Option<String>)> {
    let v = v.trim().trim_start_matches('v');
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p.to_owned())),
        None => (v, None),
    };
    let nums: Option<Vec<u64>> = core.split('.').map(|n| n.parse().ok()).collect();
    let nums = nums.filter(|n| n.len() == 3)?;
    Some((nums, pre))
}

/// `candidate` est strictement plus récente que `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (Some((a, ap)), Some((b, bp))) = (version_key(candidate), version_key(current)) else {
        return false;
    };
    match a.cmp(&b) {
        std::cmp::Ordering::Equal => match (ap, bp) {
            (None, Some(_)) => true,
            (Some(x), Some(y)) => x > y,
            _ => false,
        },
        o => o.is_gt(),
    }
}

fn b64(text: &str) -> Result<String, CommandError> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(text.trim())
        .map_err(|_| signature_err("base64"))?;
    String::from_utf8(bytes).map_err(|_| signature_err("utf8"))
}

/// Vérifie la signature minisign `signature_b64` de `bytes` avec `pubkey_b64` (REQ-05).
pub fn verify(bytes: &[u8], signature_b64: &str, pubkey_b64: &str) -> Result<(), CommandError> {
    let key = minisign_verify::PublicKey::decode(&b64(pubkey_b64)?)
        .map_err(|_| signature_err("public_key"))?;
    let sig = minisign_verify::Signature::decode(&b64(signature_b64)?)
        .map_err(|_| signature_err("signature"))?;
    key.verify(bytes, &sig, true)
        .map_err(|_| signature_err("mismatch"))
}

/// Erreur d'une requête.
#[derive(Debug, Clone, PartialEq)]
pub enum TransportError {
    /// Pas de réponse dans le délai (REQ-09).
    Timeout,
    /// Toute autre erreur (réseau, statut HTTP).
    Failed(String),
}

/// Requête GET, avec ses seuls en-têtes et un délai maximal.
pub trait Transport: Send + Sync {
    fn get(
        &self,
        url: &str,
        headers: &[(&str, String)],
        timeout: Duration,
    ) -> Result<Vec<u8>, TransportError>;
}

/// Remplacement de l'application par le paquet vérifié ; rend `true` si un redémarrage est
/// nécessaire.
pub trait Installer: Send + Sync {
    fn install(&self, package: &[u8]) -> Result<bool, CommandError>;
}

/// [`Updater`] au-dessus d'un [`Transport`] et d'un [`Installer`].
pub struct ManifestUpdater<T: Transport, I: Installer> {
    pub transport: T,
    pub installer: I,
    /// Clé publique minisign des mises à jour, encodée en base64 (`plugins.updater.pubkey`).
    pub pubkey: String,
    pub current: String,
    pub os: String,
    pub arch: String,
    pub endpoint: String,
    last: Mutex<Option<Manifest>>,
}

impl<T: Transport, I: Installer> ManifestUpdater<T, I> {
    pub fn new(transport: T, installer: I, pubkey: &str, current: &str) -> Self {
        Self {
            transport,
            installer,
            pubkey: pubkey.to_owned(),
            current: current.to_owned(),
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            endpoint: ENDPOINT.to_owned(),
            last: Mutex::new(None),
        }
    }

    fn headers(&self) -> Vec<(&'static str, String)> {
        vec![(
            "User-Agent",
            user_agent(&self.current, &self.os, &self.arch),
        )]
    }

    fn fetch(&self, url: &str) -> Result<Vec<u8>, CommandError> {
        self.transport
            .get(url, &self.headers(), Duration::from_secs(TIMEOUT_S))
            .map_err(|e| match e {
                TransportError::Timeout => unreachable_err().param("detail", "timeout"),
                TransportError::Failed(d) => unreachable_err().param("detail", d),
            })
    }

    fn manifest(&self) -> Result<Manifest, CommandError> {
        let m = Manifest::parse(&self.fetch(&self.endpoint)?)?;
        *self.last.lock().unwrap() = Some(m.clone());
        Ok(m)
    }
}

impl<T: Transport, I: Installer> Updater for ManifestUpdater<T, I> {
    fn check(&self) -> Result<Option<Release>, CommandError> {
        let m = self.manifest()?;
        let here = platform_key(&self.os, &self.arch);
        Ok(
            (is_newer(&m.version, &self.current) && m.platforms.contains_key(&here)).then(|| {
                Release {
                    notes_url: notes_url(&m.version),
                    version: m.version,
                }
            }),
        )
    }

    fn install(&self, version: &str) -> Result<Installed, CommandError> {
        let known = self.last.lock().unwrap().clone();
        let m = match known {
            Some(m) if m.version == version => m,
            _ => self.manifest()?,
        };
        if m.version != version || !is_newer(&m.version, &self.current) {
            return Err(CommandError::new("invalid_input")
                .param("field", "version")
                .at("/version"));
        }
        let pkg = m
            .platforms
            .get(&platform_key(&self.os, &self.arch))
            .ok_or_else(|| unreachable_err().param("detail", "platform"))?;
        let bytes = self.fetch(&pkg.url)?;
        verify(&bytes, &pkg.signature, &self.pubkey)?;
        let restart_required = self.installer.install(&bytes)?;
        Ok(Installed {
            installed: true,
            restart_required,
        })
    }
}
