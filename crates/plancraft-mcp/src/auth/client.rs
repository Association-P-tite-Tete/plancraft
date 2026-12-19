//! Client OAuth intégré à PlanCraft (bureau, CLI) pour se connecter à un serveur MCP distant
//! (S02.9/REQ-04 à REQ-08).
//!
//! 1. [`discover`] : défi `WWW-Authenticate` (ou adresses bien connues) → métadonnées de la
//!    ressource → métadonnées de l'émetteur, dont l'`issuer` est vérifié.
//! 2. [`authorize`] : URL d'autorisation avec l'identifiant CIMD (REQ-04), PKCE S256 (REQ-08),
//!    `state` et `resource` ; l'émetteur attendu est noté avec le vérificateur PKCE.
//! 3. [`Pending::callback`] : réponse d'autorisation, `iss` vérifié avant tout (REQ-06).
//! 4. [`Pending::exchange`] : échange du code contre le jeton.
//!
//! Jamais d'enregistrement dynamique (REQ-05) : un serveur d'autorisation qui n'accepte pas les
//! documents de métadonnées de client est refusé (`cimd_unsupported`).

use std::collections::HashMap;

use ring::digest::{digest, SHA256};
use serde_json::Value;

use super::{b64, discover_issuer, is_loopback, random, secure_url, AuthError, Fetch};

/// Identifiant du client : URL HTTPS de son document de métadonnées, publié par le site du
/// projet.
pub const CLIENT_ID: &str =
    "https://plancraft.ptitetete.org/.well-known/oauth-client/plancraft.json";

/// Document de métadonnées de client (CIMD) publié à [`CLIENT_ID`].
pub const CLIENT_METADATA: &str = include_str!("../../cimd/plancraft.json");

/// Document de métadonnées de client, analysé.
pub fn client_metadata() -> Value {
    serde_json::from_str(CLIENT_METADATA).expect("document CIMD valide")
}

/// Paramètres d'un défi `WWW-Authenticate: Bearer k="v", …`.
pub fn parse_challenge(header: &str) -> HashMap<String, String> {
    let rest = header
        .trim()
        .strip_prefix("Bearer")
        .or_else(|| header.trim().strip_prefix("bearer"))
        .unwrap_or_default();
    let mut out = HashMap::new();
    let mut s = rest.trim_start();
    while let Some(eq) = s.find('=') {
        let key = s[..eq].trim().trim_start_matches(',').trim().to_owned();
        let after = &s[eq + 1..];
        let (value, next) = if let Some(quoted) = after.strip_prefix('"') {
            let end = quoted.find('"').unwrap_or(quoted.len());
            (
                quoted[..end].to_owned(),
                &quoted[(end + 1).min(quoted.len())..],
            )
        } else {
            let end = after.find(',').unwrap_or(after.len());
            (after[..end].trim().to_owned(), &after[end..])
        };
        out.insert(key, value);
        s = next.trim_start_matches([',', ' ']);
    }
    out
}

/// Serveur MCP distant découvert : ressource, émetteur et ses métadonnées.
#[derive(Debug, Clone)]
pub struct ServerInfo {
    /// URL canonique de la ressource (audience des jetons).
    pub resource: String,
    pub issuer: String,
    pub issuer_metadata: Value,
    /// Portées à demander : celles du défi, sinon `scopes_supported` de la ressource.
    pub scopes: Vec<String>,
}

/// Adresses des métadonnées de ressource à essayer pour `mcp_url` : chemin inséré, puis racine.
pub fn resource_metadata_urls(mcp_url: &str) -> Result<Vec<String>, AuthError> {
    let u = secure_url(mcp_url)?;
    let origin = u.origin().ascii_serialization();
    let path = u.path().trim_end_matches('/');
    let root = format!("{origin}/.well-known/oauth-protected-resource");
    Ok(if path.is_empty() {
        vec![root]
    } else {
        vec![format!("{root}{path}"), root]
    })
}

/// Découvre l'autorisation du serveur `mcp_url` à partir du défi reçu avec le 401.
pub fn discover(
    fetch: &dyn Fetch,
    mcp_url: &str,
    challenge: Option<&str>,
) -> Result<ServerInfo, AuthError> {
    let params = challenge.map(parse_challenge).unwrap_or_default();
    let urls = match params.get("resource_metadata") {
        Some(u) => vec![u.clone()],
        None => resource_metadata_urls(mcp_url)?,
    };
    let mut prm = None;
    for url in urls {
        if let Some(doc) = fetch.get_json(&url)? {
            prm = Some(doc);
            break;
        }
    }
    let prm = prm.ok_or_else(|| AuthError::new("resource_metadata_not_found", mcp_url))?;
    // RFC 9728 §3.3 : la ressource annoncée est celle que l'on veut joindre.
    let resource = prm["resource"].as_str().unwrap_or_default();
    if resource.trim_end_matches('/') != mcp_url.trim_end_matches('/') {
        return Err(AuthError::new("resource_mismatch", resource));
    }
    let issuer = prm["authorization_servers"][0]
        .as_str()
        .ok_or_else(|| AuthError::new("invalid_resource_metadata", "authorization_servers"))?
        .to_owned();
    let meta = discover_issuer(fetch, &issuer)?;
    // PKCE S256 annoncé, sinon refus (REQ-08).
    let pkce = meta["code_challenge_methods_supported"]
        .as_array()
        .is_some_and(|m| m.iter().any(|v| v == "S256"));
    if !pkce {
        return Err(AuthError::new("pkce_unsupported", issuer.as_str()));
    }
    // Documents de métadonnées de client, jamais d'enregistrement dynamique (REQ-04, REQ-05).
    if meta["client_id_metadata_document_supported"] != Value::Bool(true) {
        return Err(AuthError::new("cimd_unsupported", issuer.as_str()));
    }
    let scopes = match params.get("scope") {
        Some(s) => s.split_whitespace().map(str::to_owned).collect(),
        None => prm["scopes_supported"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_str().map(str::to_owned))
            .collect(),
    };
    Ok(ServerInfo {
        resource: mcp_url.trim_end_matches('/').to_owned(),
        issuer,
        issuer_metadata: meta,
        scopes,
    })
}

/// Demande d'autorisation en cours : ce qu'il faut garder jusqu'au retour du navigateur.
#[derive(Debug, Clone)]
pub struct Pending {
    pub client_id: String,
    pub redirect_uri: String,
    pub resource: String,
    pub state: String,
    pub code_verifier: String,
    /// Émetteur attendu dans `iss` (RFC 9207), noté avant la redirection.
    pub issuer: String,
    /// L'émetteur annonce `authorization_response_iss_parameter_supported`.
    pub iss_required: bool,
    pub token_endpoint: String,
}

/// Défi PKCE S256 d'un vérificateur (RFC 7636 §4.2).
pub fn code_challenge(verifier: &str) -> String {
    b64(digest(&SHA256, verifier.as_bytes()).as_ref())
}

/// Adresse de retour d'une application native : boucle locale, chemin `/callback`, port libre
/// (RFC 8252 §7.3).
pub fn check_redirect(redirect_uri: &str) -> Result<(), AuthError> {
    let u = url::Url::parse(redirect_uri)
        .map_err(|e| AuthError::new("invalid_redirect_uri", e.to_string()))?;
    let host_ok = matches!(u.host(), Some(url::Host::Ipv4(ip)) if ip.is_loopback())
        || matches!(u.host(), Some(url::Host::Ipv6(ip)) if ip.is_loopback());
    if u.scheme() != "http" || !host_ok || u.path() != "/callback" || !is_loopback(&u) {
        return Err(AuthError::new("invalid_redirect_uri", redirect_uri));
    }
    Ok(())
}

/// URL d'autorisation à ouvrir dans le navigateur du système, et la demande en cours.
pub fn authorize(info: &ServerInfo, redirect_uri: &str) -> Result<(String, Pending), AuthError> {
    check_redirect(redirect_uri)?;
    let meta = &info.issuer_metadata;
    let endpoint = meta["authorization_endpoint"]
        .as_str()
        .ok_or_else(|| AuthError::new("invalid_issuer", "authorization_endpoint"))?;
    let token_endpoint = meta["token_endpoint"]
        .as_str()
        .ok_or_else(|| AuthError::new("invalid_issuer", "token_endpoint"))?;
    let mut url = secure_url(endpoint)?;
    secure_url(token_endpoint)?;
    let code_verifier = b64(&random(32));
    let state = b64(&random(16));
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("response_type", "code")
            .append_pair("client_id", CLIENT_ID)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("code_challenge", &code_challenge(&code_verifier))
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state)
            .append_pair("resource", &info.resource);
        if !info.scopes.is_empty() {
            q.append_pair("scope", &info.scopes.join(" "));
        }
    }
    let pending = Pending {
        client_id: CLIENT_ID.to_owned(),
        redirect_uri: redirect_uri.to_owned(),
        resource: info.resource.clone(),
        state,
        code_verifier,
        issuer: info.issuer.clone(),
        iss_required: meta["authorization_response_iss_parameter_supported"] == Value::Bool(true),
        token_endpoint: token_endpoint.to_owned(),
    };
    Ok((url.into(), pending))
}

impl Pending {
    /// Réponse d'autorisation (chaîne de requête du retour) : renvoie le code.
    ///
    /// `iss` est vérifié en premier, par comparaison exacte de chaînes, erreurs comprises : en cas
    /// d'écart, ni l'erreur ni sa description ne sont reprises (REQ-06).
    pub fn callback(&self, query: &str) -> Result<String, AuthError> {
        let params: HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .collect();
        match params.get("iss") {
            Some(iss) if *iss != self.issuer => return Err(AuthError::new("issuer_mismatch", "")),
            None if self.iss_required => return Err(AuthError::new("issuer_missing", "")),
            _ => {}
        }
        if params.get("state") != Some(&self.state) {
            return Err(AuthError::new("state_mismatch", ""));
        }
        if let Some(e) = params.get("error") {
            // Le code d'erreur seul : la description vient du serveur d'autorisation.
            return Err(AuthError::new("authorization_denied", e.as_str()));
        }
        params
            .get("code")
            .cloned()
            .ok_or_else(|| AuthError::new("invalid_response", "code"))
    }

    /// Formulaire de la demande de jeton (PKCE, ressource).
    pub fn token_form<'a>(&'a self, code: &'a str) -> Vec<(&'a str, &'a str)> {
        vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &self.redirect_uri),
            ("client_id", &self.client_id),
            ("code_verifier", &self.code_verifier),
            ("resource", &self.resource),
        ]
    }

    /// Échange le code contre le jeton d'accès.
    pub fn exchange(&self, fetch: &dyn Fetch, code: &str) -> Result<Value, AuthError> {
        let tokens = fetch.post_form(&self.token_endpoint, &self.token_form(code))?;
        if !tokens["access_token"].is_string() {
            return Err(AuthError::new("token_error", "access_token"));
        }
        Ok(tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// REQ-04, REQ-07 : identifiant HTTPS avec chemin, document cohérent et natif.
    #[test]
    fn document_de_metadonnees_de_client() {
        let doc = client_metadata();
        assert_eq!(doc["client_id"], CLIENT_ID);
        let u = url::Url::parse(CLIENT_ID).unwrap();
        assert_eq!(u.scheme(), "https");
        assert!(u.path().len() > 1);
        assert_eq!(doc["application_type"], "native");
        assert!(doc["client_name"].is_string());
        assert_eq!(doc["token_endpoint_auth_method"], "none");
        for r in doc["redirect_uris"].as_array().unwrap() {
            check_redirect(r.as_str().unwrap()).unwrap();
        }
    }

    #[test]
    fn defi_www_authenticate() {
        let p = parse_challenge(
            "Bearer resource_metadata=\"https://p.example.org/.well-known/oauth-protected-resource/mcp\", scope=\"a b\", error=invalid_token",
        );
        assert_eq!(
            p["resource_metadata"],
            "https://p.example.org/.well-known/oauth-protected-resource/mcp"
        );
        assert_eq!(p["scope"], "a b");
        assert_eq!(p["error"], "invalid_token");
    }

    /// REQ-08 : exemple de l'annexe B de la RFC 7636.
    #[test]
    fn pkce_s256() {
        assert_eq!(
            code_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    fn info() -> ServerInfo {
        ServerInfo {
            resource: "https://p.example.org/mcp".into(),
            issuer: "https://auth.example.org".into(),
            issuer_metadata: json!({
                "issuer": "https://auth.example.org",
                "authorization_endpoint": "https://auth.example.org/authorize",
                "token_endpoint": "https://auth.example.org/token",
                "code_challenge_methods_supported": ["S256"],
                "client_id_metadata_document_supported": true,
                "authorization_response_iss_parameter_supported": true,
            }),
            scopes: vec!["plancraft".into()],
        }
    }

    #[test]
    fn requete_d_autorisation() {
        let (url, pending) = authorize(&info(), "http://127.0.0.1:53682/callback").unwrap();
        let u = url::Url::parse(&url).unwrap();
        let q: HashMap<String, String> = u.query_pairs().into_owned().collect();
        assert_eq!(q["client_id"], CLIENT_ID);
        assert_eq!(q["code_challenge_method"], "S256");
        assert_eq!(q["code_challenge"], code_challenge(&pending.code_verifier));
        assert_eq!(q["resource"], "https://p.example.org/mcp");
        assert_eq!(q["scope"], "plancraft");
        assert_eq!(q["state"], pending.state);
        assert!(pending.code_verifier.len() >= 43);
        assert!(authorize(&info(), "https://evil.example/callback").is_err());
        assert!(authorize(&info(), "http://example.org:80/callback").is_err());
    }

    /// REQ-06 : tableau de la spécification 2026-07-28 (RFC 9207 §2.4).
    #[test]
    fn parametre_iss() {
        let (_, mut p) = authorize(&info(), "http://127.0.0.1:1/callback").unwrap();
        let st = p.state.clone();
        let ok = format!("code=abc&state={st}&iss=https%3A%2F%2Fauth.example.org");
        assert_eq!(p.callback(&ok).unwrap(), "abc");
        // Falsifié : refusé, même pour une erreur, sans reprendre sa description.
        let forged = format!("code=abc&state={st}&iss=https%3A%2F%2Fevil.example");
        assert_eq!(p.callback(&forged).unwrap_err().code, "issuer_mismatch");
        let forged_err =
            format!("error=x&error_description=piege&state={st}&iss=https%3A%2F%2Fevil.example");
        let e = p.callback(&forged_err).unwrap_err();
        assert_eq!(e.code, "issuer_mismatch");
        assert!(!e.detail.contains("piege"));
        // Pas de normalisation : barre finale ou casse différentes = refus.
        let slash = format!("code=abc&state={st}&iss=https%3A%2F%2Fauth.example.org%2F");
        assert_eq!(p.callback(&slash).unwrap_err().code, "issuer_mismatch");
        let case = format!("code=abc&state={st}&iss=https%3A%2F%2FAUTH.example.org");
        assert_eq!(p.callback(&case).unwrap_err().code, "issuer_mismatch");
        // Annoncé mais absent : refus ; non annoncé et absent : accepté.
        let absent = format!("code=abc&state={st}");
        assert_eq!(p.callback(&absent).unwrap_err().code, "issuer_missing");
        p.iss_required = false;
        assert_eq!(p.callback(&absent).unwrap(), "abc");
        assert_eq!(p.callback(&forged).unwrap_err().code, "issuer_mismatch");
        // State inattendu.
        let bad_state = "code=abc&state=autre&iss=https%3A%2F%2Fauth.example.org";
        assert_eq!(p.callback(bad_state).unwrap_err().code, "state_mismatch");
    }

    #[test]
    fn formulaire_de_jeton() {
        let (_, p) = authorize(&info(), "http://127.0.0.1:1/callback").unwrap();
        let form: HashMap<_, _> = p.token_form("abc").into_iter().collect();
        assert_eq!(form["grant_type"], "authorization_code");
        assert_eq!(form["code_verifier"], p.code_verifier);
        assert_eq!(form["resource"], "https://p.example.org/mcp");
        assert_eq!(form["client_id"], CLIENT_ID);
    }
}
