//! Le serveur MCP HTTP en ressource protégée OAuth 2.1 (S02.9/REQ-01 à REQ-03).
//!
//! - Métadonnées de ressource protégée (RFC 9728) sous `/.well-known/oauth-protected-resource`
//!   et `/.well-known/oauth-protected-resource/mcp` (insertion du chemin de la ressource).
//! - Sans jeton valide : 401 et `WWW-Authenticate: Bearer resource_metadata="…"` (REQ-02).
//! - Jeton JWT signé par l'émetteur configuré (clés JWKS de ses métadonnées, en cache, relues à
//!   la rotation), émis pour l'URL de cette ressource (audience, REQ-03), non expiré.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{header, HeaderValue, Request, Response, StatusCode};
use serde_json::{json, Value};

use super::jwt::{check_claims, Jwt};
use super::{discover_issuer, secure_url, AuthError, Fetch, HttpFetch};

/// Durée de conservation des clés de l'émetteur.
pub const KEYS_TTL: Duration = Duration::from_secs(3600);
/// Délai minimal entre deux relectures des clés provoquées par un `kid` inconnu.
pub const KEYS_REFRESH_MIN: Duration = Duration::from_secs(30);
/// Tolérance d'horloge sur `exp` et `nbf`, en secondes.
pub const LEEWAY_S: u64 = 60;

/// Réglages de l'autorisation du serveur.
#[derive(Debug, Clone)]
pub struct AuthConfig {
    /// Émetteur des jetons (serveur d'autorisation), tel qu'il s'annonce dans ses métadonnées.
    pub issuer: String,
    /// URL canonique de la ressource MCP (`https://plans.example.org/mcp`) : audience attendue.
    pub resource: String,
    /// Portées annoncées (`scopes_supported`), facultatives.
    pub scopes: Vec<String>,
}

impl AuthConfig {
    /// Vérifie les URL : émetteur et ressource en HTTPS (HTTP admis vers la boucle locale), sans
    /// fragment.
    pub fn new(issuer: &str, resource: &str) -> Result<Self, AuthError> {
        secure_url(issuer)?;
        let r = secure_url(resource)?;
        if r.fragment().is_some() {
            return Err(AuthError::new("resource_fragment", resource));
        }
        Ok(Self {
            issuer: issuer.to_owned(),
            resource: resource.trim_end_matches('/').to_owned(),
            scopes: Vec::new(),
        })
    }

    /// Chemin des métadonnées avec insertion du chemin de la ressource (`/mcp`).
    pub fn metadata_path(&self) -> String {
        let path = url::Url::parse(&self.resource)
            .map(|u| u.path().trim_end_matches('/').to_owned())
            .unwrap_or_default();
        format!("/.well-known/oauth-protected-resource{path}")
    }

    /// URL publique des métadonnées, annoncée dans `WWW-Authenticate`.
    pub fn metadata_url(&self) -> String {
        let origin = url::Url::parse(&self.resource)
            .map(|u| u.origin().ascii_serialization())
            .unwrap_or_default();
        format!("{origin}{}", self.metadata_path())
    }

    /// Document de métadonnées de ressource protégée (RFC 9728 §2).
    pub fn metadata(&self) -> Value {
        let mut doc = json!({
            "resource": self.resource,
            "authorization_servers": [self.issuer],
            "bearer_methods_supported": ["header"],
            "resource_name": "PlanCraft",
        });
        if !self.scopes.is_empty() {
            doc["scopes_supported"] = json!(self.scopes);
        }
        doc
    }

    /// En-tête `WWW-Authenticate` d'une réponse 401 ; `error` : jeton présent mais refusé.
    pub fn challenge(&self, error: Option<&AuthError>) -> String {
        let mut h = format!("Bearer resource_metadata=\"{}\"", self.metadata_url());
        if !self.scopes.is_empty() {
            h.push_str(&format!(", scope=\"{}\"", self.scopes.join(" ")));
        }
        if let Some(e) = error {
            // RFC 6750 §3 : description en ASCII imprimable ; le code de l'erreur suffit.
            let description = e.code;
            h.push_str(&format!(
                ", error=\"invalid_token\", error_description=\"{description}\""
            ));
        }
        h
    }
}

/// Clés de l'émetteur en cache.
struct Keys {
    by_kid: HashMap<String, Value>,
    all: Vec<Value>,
    fetched: Instant,
}

/// Vérificateur des jetons d'accès.
pub struct TokenVerifier {
    config: AuthConfig,
    fetch: Arc<dyn Fetch>,
    keys: Mutex<Option<Keys>>,
    refresh_min: Duration,
}

impl TokenVerifier {
    pub fn new(config: AuthConfig) -> Self {
        Self::with_fetch(config, Arc::new(HttpFetch::new()))
    }

    pub fn with_fetch(config: AuthConfig, fetch: Arc<dyn Fetch>) -> Self {
        Self {
            config,
            fetch,
            keys: Mutex::new(None),
            refresh_min: KEYS_REFRESH_MIN,
        }
    }

    /// Délai minimal entre deux relectures pour un `kid` inconnu (essais de rotation).
    pub fn with_refresh_min(mut self, d: Duration) -> Self {
        self.refresh_min = d;
        self
    }

    pub fn config(&self) -> &AuthConfig {
        &self.config
    }

    /// Lit les clés publiques de l'émetteur (métadonnées → `jwks_uri`).
    fn load_keys(&self) -> Result<Keys, AuthError> {
        let meta = discover_issuer(self.fetch.as_ref(), &self.config.issuer)?;
        let jwks_uri = meta["jwks_uri"]
            .as_str()
            .ok_or_else(|| AuthError::new("invalid_issuer", "jwks_uri"))?;
        let jwks = self
            .fetch
            .get_json(jwks_uri)?
            .ok_or_else(|| AuthError::new("jwks_not_found", jwks_uri))?;
        let all: Vec<Value> = jwks["keys"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            // Clés de signature seulement.
            .filter(|k| k["use"].as_str().is_none_or(|u| u == "sig"))
            .collect();
        let by_kid = all
            .iter()
            .filter_map(|k| Some((k["kid"].as_str()?.to_owned(), k.clone())))
            .collect();
        Ok(Keys {
            by_kid,
            all,
            fetched: Instant::now(),
        })
    }

    /// Clés candidates pour `kid` ; relit les clés si elles sont périmées ou si `kid` est inconnu
    /// (rotation), sans relire plus d'une fois par [`KEYS_REFRESH_MIN`].
    fn keys_for(&self, kid: Option<&str>) -> Result<Vec<Value>, AuthError> {
        let mut cache = self.keys.lock().unwrap_or_else(|e| e.into_inner());
        let stale = cache
            .as_ref()
            .is_none_or(|k| k.fetched.elapsed() > KEYS_TTL);
        let unknown = match (kid, cache.as_ref()) {
            (Some(kid), Some(k)) => {
                !k.by_kid.contains_key(kid) && k.fetched.elapsed() >= self.refresh_min
            }
            _ => false,
        };
        if stale || unknown {
            *cache = Some(self.load_keys()?);
        }
        let k = cache.as_ref().expect("clés chargées");
        Ok(match kid {
            Some(kid) => k.by_kid.get(kid).cloned().into_iter().collect(),
            None => k.all.clone(),
        })
    }

    /// Vérifie un jeton d'accès : signature, émetteur, audience, dates.
    pub fn verify(&self, token: &str) -> Result<Value, AuthError> {
        let jwt = Jwt::parse(token)?;
        let keys = self.keys_for(jwt.kid())?;
        if keys.is_empty() {
            return Err(AuthError::new("key_unknown", ""));
        }
        if !keys.iter().any(|k| jwt.verify_signature(k).is_ok()) {
            return Err(AuthError::new("signature_invalid", ""));
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        check_claims(
            &jwt.claims,
            &self.config.issuer,
            &self.config.resource,
            now,
            LEEWAY_S,
        )?;
        Ok(jwt.claims)
    }
}

/// Jeton porteur de l'en-tête `Authorization` (jamais de la chaîne de requête).
pub fn bearer(req: &Request<Body>) -> Option<&str> {
    let h = req.headers().get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = h.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| token.trim())
        .filter(|t| !t.is_empty())
}

/// Réponse 401 avec le défi `WWW-Authenticate`.
pub fn unauthorized(config: &AuthConfig, error: Option<&AuthError>) -> Response<Body> {
    let mut r = Response::new(Body::from(
        json!({
            "error": if error.is_some() { "invalid_token" } else { "unauthorized" },
            "error_description": error.map(|e| e.detail.clone()),
        })
        .to_string(),
    ));
    *r.status_mut() = StatusCode::UNAUTHORIZED;
    if let Ok(v) = HeaderValue::from_str(&config.challenge(error)) {
        r.headers_mut().insert(header::WWW_AUTHENTICATE, v);
    }
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    r
}

/// Réponse JSON des métadonnées de ressource protégée.
pub fn metadata_response(config: &AuthConfig) -> Response<Body> {
    let mut r = Response::new(Body::from(config.metadata().to_string()));
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    r
}

/// Garde des requêtes `/mcp` : passe la requête au serveur MCP seulement avec un jeton valide.
pub async fn guard(
    verifier: Arc<TokenVerifier>,
    req: Request<Body>,
    next: axum::middleware::Next,
) -> Response<Body> {
    let Some(token) = bearer(&req).map(str::to_owned) else {
        drain(req).await;
        return unauthorized(verifier.config(), None);
    };
    let v = verifier.clone();
    // La relecture des clés fait un appel réseau bloquant.
    let checked = tokio::task::spawn_blocking(move || v.verify(&token))
        .await
        .unwrap_or_else(|e| Err(AuthError::new("internal_error", e.to_string())));
    match checked {
        Ok(_) => next.run(req).await,
        Err(e) => {
            drain(req).await;
            unauthorized(verifier.config(), Some(&e))
        }
    }
}

/// Corps lu au plus avant un refus : une requête refusée sans lire son corps fait fermer la
/// connexion avec des données non lues, ce que Windows signale au client par une connexion
/// interrompue (RST) au lieu de la réponse 401.
const DRAIN_LIMIT: usize = 1 << 20;

async fn drain(req: Request<Body>) {
    let _ = axum::body::to_bytes(req.into_body(), DRAIN_LIMIT).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadonnees_et_defi() {
        let mut c =
            AuthConfig::new("https://auth.example.org", "https://plans.example.org/mcp/").unwrap();
        assert_eq!(c.resource, "https://plans.example.org/mcp");
        assert_eq!(
            c.metadata_path(),
            "/.well-known/oauth-protected-resource/mcp"
        );
        assert_eq!(
            c.metadata_url(),
            "https://plans.example.org/.well-known/oauth-protected-resource/mcp"
        );
        let m = c.metadata();
        assert_eq!(m["resource"], "https://plans.example.org/mcp");
        assert_eq!(
            m["authorization_servers"],
            json!(["https://auth.example.org"])
        );
        assert!(m.get("scopes_supported").is_none());
        assert_eq!(
            c.challenge(None),
            "Bearer resource_metadata=\"https://plans.example.org/.well-known/oauth-protected-resource/mcp\""
        );
        c.scopes = vec!["plancraft".into()];
        assert!(c.challenge(None).ends_with(", scope=\"plancraft\""));
        let e = AuthError::new("invalid_audience", "jeton \"expiré\"");
        let h = c.challenge(Some(&e));
        assert!(h.contains("error=\"invalid_token\""));
        assert!(h.contains("error_description=\"invalid_audience\""));
        assert!(h.is_ascii());
    }

    #[test]
    fn urls_refusees() {
        assert!(AuthConfig::new("http://auth.example.org", "https://p/mcp").is_err());
        assert!(AuthConfig::new("https://auth.example.org", "http://p.example.org/mcp").is_err());
        assert!(AuthConfig::new("https://a.example.org", "https://p.example.org/mcp#x").is_err());
    }
}
