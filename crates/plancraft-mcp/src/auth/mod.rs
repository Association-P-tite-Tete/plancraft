//! Autorisation du mode distant (S02.9), spécification MCP 2026-07-28, section Autorisation.
//!
//! - [`server`] : le serveur HTTP est une ressource protégée OAuth 2.1. Il publie ses
//!   métadonnées (RFC 9728), répond 401 avec `WWW-Authenticate` sans jeton valide et ne garde
//!   que les jetons signés par son émetteur, pour son URL (audience, RFC 8707).
//! - [`client`] : client OAuth intégré à PlanCraft (bureau, CLI). Il s'identifie par un document
//!   de métadonnées de client publié en HTTPS (CIMD), jamais par l'enregistrement dynamique ;
//!   PKCE S256 ; vérifie `iss` dans la réponse d'autorisation (RFC 9207).
//! - Local : stdio et HTTP lié à la boucle locale fonctionnent sans autorisation (REQ-09).
//!
//! Les appels réseau (métadonnées, clés, jetons) passent par [`Fetch`] : HTTPS seulement, sauf
//! vers la boucle locale (essais, serveur d'autorisation local).

pub mod client;
pub mod jwt;
pub mod server;

use std::sync::Arc;
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::Value;

/// Erreur d'autorisation : un code stable et un détail technique (URL, champ, algorithme).
/// Le message lisible vient du catalogue (`mcp-auth-<code>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthError {
    pub code: &'static str,
    pub detail: String,
}

impl AuthError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl AuthError {
    /// Message dans la langue `lang`.
    pub fn message(&self, lang: &str) -> String {
        let mut params = serde_json::Map::new();
        params.insert("detail".into(), Value::from(self.detail.clone()));
        let key = format!("mcp-auth-{}", self.code.replace('_', "-"));
        plancraft_commands::i18n::translate(lang, &key, &params)
    }
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message("fr"), self.code)
    }
}

impl std::error::Error for AuthError {}

/// Accès réseau du serveur et du client OAuth.
pub trait Fetch: Send + Sync {
    /// GET d'un document JSON ; `Ok(None)` pour une réponse 404 (découverte).
    fn get_json(&self, url: &str) -> Result<Option<Value>, AuthError>;
    /// POST d'un formulaire `application/x-www-form-urlencoded`, réponse JSON (point de jeton).
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Value, AuthError>;
}

/// Une URL est-elle acceptable pour un échange OAuth : HTTPS, ou HTTP vers la boucle locale ?
pub fn secure_url(raw: &str) -> Result<url::Url, AuthError> {
    let u =
        url::Url::parse(raw).map_err(|e| AuthError::new("invalid_url", format!("{raw} : {e}")))?;
    match u.scheme() {
        "https" => Ok(u),
        "http" if is_loopback(&u) => Ok(u),
        _ => Err(AuthError::new("insecure_url", raw)),
    }
}

/// Hôte de boucle locale (`127.0.0.1`, `::1`, `localhost`).
pub fn is_loopback(u: &url::Url) -> bool {
    match u.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        Some(url::Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        None => false,
    }
}

/// Autorités de certification du système (Linux, macOS, Windows).
fn native_roots() -> ureq::tls::RootCerts {
    let found = rustls_native_certs::load_native_certs();
    let certs: Vec<ureq::tls::Certificate<'static>> = found
        .certs
        .iter()
        .map(|c| ureq::tls::Certificate::from_der(c.as_ref()).to_owned())
        .collect();
    ureq::tls::RootCerts::new_with_certs(&certs)
}

/// Accès réseau par `ureq` : TLS rustls (ring) et magasin de certificats du système.
pub struct HttpFetch {
    agent: ureq::Agent,
}

impl Default for HttpFetch {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpFetch {
    // Fournisseur ring : aws-lc-rs (seul à offrir l'échange de clés post-quantique dans rustls)
    // porte la licence OpenSSL, hors de la liste blanche de deny.toml.
    #[allow(deprecated)]
    pub fn new() -> Self {
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(native_roots())
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(10)))
            // Une redirection pourrait mener hors HTTPS : chaque URL est vérifiée avant l'appel.
            .max_redirects(0)
            .build()
            .into();
        Self { agent }
    }

    fn read(
        url: &str,
        r: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<(u16, Value), AuthError> {
        let mut r = r.map_err(|e| AuthError::new("network_error", format!("{url} : {e}")))?;
        let status = r.status().as_u16();
        let text = r
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_to_string()
            .map_err(|e| AuthError::new("network_error", format!("{url} : {e}")))?;
        let value = serde_json::from_str(&text).unwrap_or(Value::Null);
        Ok((status, value))
    }
}

impl Fetch for HttpFetch {
    fn get_json(&self, url: &str) -> Result<Option<Value>, AuthError> {
        secure_url(url)?;
        let (status, value) = Self::read(
            url,
            self.agent
                .get(url)
                .header("Accept", "application/json")
                .call(),
        )?;
        match status {
            200 => Ok(Some(value)),
            404 => Ok(None),
            s => Err(AuthError::new("http_error", format!("{url} : HTTP {s}"))),
        }
    }

    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Value, AuthError> {
        secure_url(url)?;
        let (status, value) = Self::read(
            url,
            self.agent
                .post(url)
                .header("Accept", "application/json")
                .send_form(form.iter().copied()),
        )?;
        if status == 200 {
            Ok(value)
        } else {
            let error = value["error"].as_str().unwrap_or("http_error").to_owned();
            Err(AuthError::new(
                "token_error",
                format!("{url} : HTTP {status} {error}"),
            ))
        }
    }
}

/// Base64 URL sans remplissage.
pub(crate) fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub(crate) fn unb64(s: &str) -> Result<Vec<u8>, AuthError> {
    URL_SAFE_NO_PAD
        .decode(s.trim_end_matches('='))
        .map_err(|_| AuthError::new("token_malformed", "base64"))
}

/// Octets aléatoires du système.
pub(crate) fn random(n: usize) -> Vec<u8> {
    use ring::rand::SecureRandom;
    let mut v = vec![0u8; n];
    ring::rand::SystemRandom::new()
        .fill(&mut v)
        .expect("générateur aléatoire du système");
    v
}

/// URL des métadonnées d'un émetteur, dans l'ordre de découverte de la spécification :
/// RFC 8414 avec insertion du chemin, OpenID Connect avec insertion, puis OpenID Connect ajouté
/// au chemin (émetteur sans chemin : les deux premières seulement).
pub fn issuer_metadata_urls(issuer: &str) -> Result<Vec<String>, AuthError> {
    let u = secure_url(issuer)?;
    let origin = u.origin().ascii_serialization();
    let path = u.path().trim_end_matches('/');
    Ok(if path.is_empty() {
        vec![
            format!("{origin}/.well-known/oauth-authorization-server"),
            format!("{origin}/.well-known/openid-configuration"),
        ]
    } else {
        vec![
            format!("{origin}/.well-known/oauth-authorization-server{path}"),
            format!("{origin}/.well-known/openid-configuration{path}"),
            format!("{origin}{path}/.well-known/openid-configuration"),
        ]
    })
}

/// Métadonnées de l'émetteur `issuer`, dont l'`issuer` doit être identique (RFC 8414 §3.3).
pub fn discover_issuer(fetch: &dyn Fetch, issuer: &str) -> Result<Value, AuthError> {
    for url in issuer_metadata_urls(issuer)? {
        if let Some(doc) = fetch.get_json(&url)? {
            if doc["issuer"].as_str() != Some(issuer) {
                return Err(AuthError::new(
                    "issuer_mismatch",
                    format!("{url} → {}", doc["issuer"]),
                ));
            }
            return Ok(doc);
        }
    }
    Err(AuthError::new("issuer_metadata_not_found", issuer))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque code d'erreur a son message dans les deux langues.
    #[test]
    fn messages_des_erreurs() {
        for code in [
            "algorithm_refused",
            "authorization_denied",
            "cimd_unsupported",
            "http_error",
            "insecure_url",
            "internal_error",
            "invalid_audience",
            "invalid_issuer",
            "invalid_key",
            "invalid_redirect_uri",
            "invalid_resource_metadata",
            "invalid_response",
            "invalid_url",
            "issuer_metadata_not_found",
            "issuer_mismatch",
            "issuer_missing",
            "issuer_unexpected",
            "jwks_not_found",
            "key_unknown",
            "key_unsuitable",
            "network_error",
            "pkce_unsupported",
            "resource_fragment",
            "resource_metadata_not_found",
            "resource_mismatch",
            "signature_invalid",
            "state_mismatch",
            "token_error",
            "token_expired",
            "token_malformed",
            "token_no_expiry",
            "token_not_yet_valid",
        ] {
            for lang in ["fr", "en"] {
                let m = AuthError::new(code, "x").message(lang);
                assert!(!m.starts_with("mcp-auth-"), "{lang} : {code} sans message");
            }
        }
    }

    /// HTTPS réel (réseau nécessaire) : `cargo test -p plancraft-mcp -- --ignored https_reel`.
    #[test]
    #[ignore]
    fn https_reel() {
        let doc = discover_issuer(&HttpFetch::new(), "https://accounts.google.com").unwrap();
        assert!(doc["jwks_uri"].as_str().unwrap().starts_with("https://"));
    }

    #[test]
    fn ordre_de_decouverte_des_metadonnees() {
        assert_eq!(
            issuer_metadata_urls("https://auth.example.com").unwrap(),
            [
                "https://auth.example.com/.well-known/oauth-authorization-server",
                "https://auth.example.com/.well-known/openid-configuration"
            ]
        );
        assert_eq!(
            issuer_metadata_urls("https://auth.example.com/tenant1").unwrap(),
            [
                "https://auth.example.com/.well-known/oauth-authorization-server/tenant1",
                "https://auth.example.com/.well-known/openid-configuration/tenant1",
                "https://auth.example.com/tenant1/.well-known/openid-configuration"
            ]
        );
    }

    #[test]
    fn https_obligatoire_hors_boucle_locale() {
        assert!(secure_url("https://auth.example.com").is_ok());
        assert!(secure_url("http://127.0.0.1:9000").is_ok());
        assert!(secure_url("http://localhost/x").is_ok());
        assert_eq!(
            secure_url("http://auth.example.com").unwrap_err().code,
            "insecure_url"
        );
        assert_eq!(secure_url("ftp://x").unwrap_err().code, "insecure_url");
    }
}
