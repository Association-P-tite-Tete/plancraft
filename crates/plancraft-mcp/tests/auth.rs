//! S02.9 : MCP distant protégé par l'autorisation de la spécification 2026-07-28.
//!
//! Chaque test lance, sur la boucle locale, un serveur d'autorisation de test (métadonnées
//! RFC 8414, clés JWKS, autorisation avec PKCE et `iss`, jetons ES256) et le serveur MCP HTTP
//! en ressource protégée, puis joue le client intégré de PlanCraft.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, Response, StatusCode};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use plancraft_mcp::auth::client::{self, CLIENT_ID};
use plancraft_mcp::auth::server::{AuthConfig, TokenVerifier};
use plancraft_mcp::auth::{Fetch, HttpFetch};
use plancraft_mcp::PlanCraftServer;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use serde_json::{json, Value};

const PROTOCOL: &str = "2026-07-28";

fn b64(b: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(b)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Clé de signature du serveur d'autorisation de test.
struct Key {
    kid: String,
    pair: EcdsaKeyPair,
}

impl Key {
    fn new(kid: &str) -> Self {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        Self {
            kid: kid.into(),
            pair,
        }
    }

    fn jwk(&self) -> Value {
        let p = self.pair.public_key().as_ref();
        json!({ "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": self.kid,
                "x": b64(&p[1..33]), "y": b64(&p[33..65]) })
    }

    fn sign(&self, claims: &Value) -> String {
        let header = json!({ "alg": "ES256", "typ": "at+jwt", "kid": self.kid });
        let signed = format!(
            "{}.{}",
            b64(header.to_string().as_bytes()),
            b64(claims.to_string().as_bytes())
        );
        let sig = self
            .pair
            .sign(&ring::rand::SystemRandom::new(), signed.as_bytes())
            .unwrap();
        format!("{signed}.{}", b64(sig.as_ref()))
    }
}

/// Demande d'autorisation reçue par le serveur d'autorisation de test.
#[derive(Clone)]
struct Grant {
    challenge: String,
    method: String,
    client_id: String,
    redirect_uri: String,
    resource: String,
}

#[derive(Default)]
struct AsState {
    issuer: String,
    keys: Vec<Key>,
    grants: HashMap<String, Grant>,
    /// Appels du point d'enregistrement dynamique (REQ-05 : aucun attendu).
    registrations: usize,
    /// Toutes les requêtes reçues, chemin et requête.
    log: Vec<String>,
    /// `iss` renvoyé dans la réponse d'autorisation (falsification, REQ-06).
    iss_override: Option<String>,
}

type Shared = Arc<Mutex<AsState>>;

fn json_response(status: StatusCode, v: Value) -> Response<Body> {
    Response::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .body(Body::from(v.to_string()))
        .unwrap()
}

async fn authorization_server(state: Shared, req: Request<Body>) -> Response<Body> {
    let path = req.uri().path().to_owned();
    let query: HashMap<String, String> =
        url::form_urlencoded::parse(req.uri().query().unwrap_or("").as_bytes())
            .into_owned()
            .collect();
    let body = axum::body::to_bytes(req.into_body(), 1 << 20)
        .await
        .unwrap();
    let form: HashMap<String, String> = url::form_urlencoded::parse(&body).into_owned().collect();
    let mut s = state.lock().unwrap();
    s.log.push(path.clone());
    let issuer = s.issuer.clone();
    match path.as_str() {
        "/.well-known/oauth-authorization-server" => json_response(
            StatusCode::OK,
            json!({
                "issuer": issuer,
                "authorization_endpoint": format!("{issuer}/authorize"),
                "token_endpoint": format!("{issuer}/token"),
                "jwks_uri": format!("{issuer}/jwks"),
                // Annoncé pour vérifier que le client ne s'en sert jamais (REQ-05).
                "registration_endpoint": format!("{issuer}/register"),
                "response_types_supported": ["code"],
                "code_challenge_methods_supported": ["S256"],
                "client_id_metadata_document_supported": true,
                "authorization_response_iss_parameter_supported": true,
            }),
        ),
        "/jwks" => json_response(
            StatusCode::OK,
            json!({ "keys": s.keys.iter().map(Key::jwk).collect::<Vec<_>>() }),
        ),
        "/register" => {
            s.registrations += 1;
            json_response(StatusCode::CREATED, json!({ "client_id": "dynamique" }))
        }
        "/authorize" => {
            let code = format!("code-{}", s.grants.len() + 1);
            let grant = Grant {
                challenge: query["code_challenge"].clone(),
                method: query["code_challenge_method"].clone(),
                client_id: query["client_id"].clone(),
                redirect_uri: query["redirect_uri"].clone(),
                resource: query["resource"].clone(),
            };
            s.grants.insert(code.clone(), grant.clone());
            let iss = s.iss_override.clone().unwrap_or(issuer);
            let mut location = url::Url::parse(&grant.redirect_uri).unwrap();
            location
                .query_pairs_mut()
                .append_pair("code", &code)
                .append_pair("state", &query["state"])
                .append_pair("iss", &iss);
            Response::builder()
                .status(StatusCode::FOUND)
                .header("Location", location.as_str())
                .body(Body::empty())
                .unwrap()
        }
        "/token" => {
            let Some(g) = s.grants.get(&form["code"]).cloned() else {
                return json_response(StatusCode::BAD_REQUEST, json!({"error": "invalid_grant"}));
            };
            let digest =
                ring::digest::digest(&ring::digest::SHA256, form["code_verifier"].as_bytes());
            if g.method != "S256"
                || b64(digest.as_ref()) != g.challenge
                || form["client_id"] != g.client_id
                || form["redirect_uri"] != g.redirect_uri
                || form["resource"] != g.resource
            {
                return json_response(StatusCode::BAD_REQUEST, json!({"error": "invalid_grant"}));
            }
            let token = s.keys.last().unwrap().sign(&json!({
                "iss": issuer, "aud": g.resource, "sub": "cedric",
                "client_id": g.client_id, "iat": now(), "exp": now() + 600,
            }));
            json_response(
                StatusCode::OK,
                json!({ "access_token": token, "token_type": "Bearer", "expires_in": 600 }),
            )
        }
        _ => json_response(StatusCode::NOT_FOUND, json!({"error": "not_found"})),
    }
}

/// Serveur d'autorisation et serveur MCP protégé, sur la boucle locale.
struct Bench {
    /// Porte les deux serveurs ; ils s'arrêtent avec lui.
    _rt: tokio::runtime::Runtime,
    state: Shared,
    issuer: String,
    mcp: String,
    agent: ureq::Agent,
    _dir: TempDir,
}

struct TempDir(std::path::PathBuf);
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Bench {
    fn start(name: &str) -> Self {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let state: Shared = Arc::default();
        let as_listener = rt
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let issuer = format!("http://{}", as_listener.local_addr().unwrap());
        {
            let mut s = state.lock().unwrap();
            s.issuer = issuer.clone();
            s.keys.push(Key::new("k1"));
        }
        let st = state.clone();
        let app = axum::Router::new().fallback(move |req| authorization_server(st.clone(), req));
        rt.spawn(async move { axum::serve(as_listener, app).await.unwrap() });

        let dir =
            std::env::temp_dir().join(format!("plancraft-auth-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let env = Arc::new(plancraft_commands::SystemEnv::with_data_dir(
            dir.join("donnees"),
        ));
        let server = PlanCraftServer::new(env, "fr");
        let listener = rt
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let mcp = format!("http://{}/mcp", listener.local_addr().unwrap());
        let verifier = Arc::new(
            TokenVerifier::new(AuthConfig::new(&issuer, &mcp).unwrap())
                .with_refresh_min(Duration::ZERO),
        );
        rt.spawn(async move {
            plancraft_mcp::serve_http_with(server, listener, Some(verifier))
                .await
                .unwrap()
        });
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .build()
            .into();
        Self {
            _rt: rt,
            state,
            issuer,
            mcp,
            agent,
            _dir: TempDir(dir),
        }
    }

    /// `tools/list` en Streamable HTTP, avec ou sans jeton : statut, en-tête de défi, corps.
    fn tools_list(&self, token: Option<&str>) -> (u16, Option<String>, Value) {
        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/list",
            "params": { "_meta": {
                "io.modelcontextprotocol/protocolVersion": PROTOCOL,
                "io.modelcontextprotocol/clientCapabilities": {},
                "io.modelcontextprotocol/clientInfo": { "name": "essai-auth", "version": "0" }
            } }
        });
        let mut req = self
            .agent
            .post(&self.mcp)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream")
            .header("MCP-Protocol-Version", PROTOCOL)
            .header("Mcp-Method", "tools/list");
        if let Some(t) = token {
            req = req.header("Authorization", &format!("Bearer {t}"));
        }
        let mut r = req.send(body.to_string()).unwrap();
        let challenge = r
            .headers()
            .get("www-authenticate")
            .map(|v| v.to_str().unwrap().to_owned());
        let status = r.status().as_u16();
        let text = r.body_mut().read_to_string().unwrap();
        (
            status,
            challenge,
            serde_json::from_str(&text).unwrap_or(Value::Null),
        )
    }

    fn get(&self, url: &str) -> (u16, Value) {
        let mut r = self.agent.get(url).call().unwrap();
        let status = r.status().as_u16();
        let text = r.body_mut().read_to_string().unwrap();
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    /// Jeton signé par la clé courante du serveur d'autorisation.
    fn token(&self, claims: Value) -> String {
        self.state
            .lock()
            .unwrap()
            .keys
            .last()
            .unwrap()
            .sign(&claims)
    }

    /// Parcours complet du client intégré : 401, découverte, autorisation, retour, jeton.
    fn login(&self) -> Result<String, plancraft_mcp::auth::AuthError> {
        let (_, challenge, _) = self.tools_list(None);
        let fetch = HttpFetch::new();
        let info = client::discover(&fetch, &self.mcp, challenge.as_deref())?;
        let (url, pending) = client::authorize(&info, "http://127.0.0.1:53682/callback")?;
        // Le navigateur de la personne : le serveur d'autorisation redirige vers le retour.
        let r = self.agent.get(&url).call().unwrap();
        let location = r.headers()["location"].to_str().unwrap().to_owned();
        let query = url::Url::parse(&location)
            .unwrap()
            .query()
            .unwrap()
            .to_owned();
        let code = pending.callback(&query)?;
        let tokens = pending.exchange(&fetch as &dyn Fetch, &code)?;
        Ok(tokens["access_token"].as_str().unwrap().to_owned())
    }
}

/// REQ-01 : métadonnées de ressource protégée, chemin inséré et racine.
#[test]
fn req01_metadonnees_de_ressource_protegee() {
    let b = Bench::start("req01");
    let origin = b.mcp.trim_end_matches("/mcp");
    for path in [
        "/.well-known/oauth-protected-resource/mcp",
        "/.well-known/oauth-protected-resource",
    ] {
        let (status, doc) = b.get(&format!("{origin}{path}"));
        assert_eq!(status, 200, "{path}");
        assert_eq!(doc["resource"], b.mcp);
        assert_eq!(doc["authorization_servers"], json!([b.issuer]));
        assert_eq!(doc["bearer_methods_supported"], json!(["header"]));
    }
}

/// REQ-02 : sans jeton ou avec un jeton invalide, 401 et défi vers les métadonnées.
#[test]
fn req02_jeton_requis() {
    let b = Bench::start("req02");
    let (status, challenge, _) = b.tools_list(None);
    assert_eq!(status, 401);
    let challenge = challenge.expect("WWW-Authenticate");
    let p = client::parse_challenge(&challenge);
    let origin = b.mcp.trim_end_matches("/mcp");
    assert_eq!(
        p["resource_metadata"],
        format!("{origin}/.well-known/oauth-protected-resource/mcp")
    );
    for bad in ["n'importe quoi", "a.b.c"] {
        let (status, challenge, _) = b.tools_list(Some(bad));
        assert_eq!(status, 401);
        assert!(challenge.unwrap().contains("error=\"invalid_token\""));
    }
    // Jeton signé par une clé inconnue de l'émetteur.
    let stranger = Key::new("k1").sign(&json!({
        "iss": b.issuer, "aud": b.mcp, "exp": now() + 600
    }));
    assert_eq!(b.tools_list(Some(&stranger)).0, 401);
    // Jeton expiré.
    let expired = b.token(json!({ "iss": b.issuer, "aud": b.mcp, "exp": now() - 3600 }));
    assert_eq!(b.tools_list(Some(&expired)).0, 401);
    // Jeton dans la chaîne de requête : ignoré.
    let good = b.token(json!({ "iss": b.issuer, "aud": b.mcp, "exp": now() + 600 }));
    let r = b
        .agent
        .post(&format!("{}?access_token={good}", b.mcp))
        .header("Content-Type", "application/json")
        .send("{}")
        .unwrap();
    assert_eq!(r.status().as_u16(), 401);
}

/// REQ-03 : un jeton émis pour une autre ressource est refusé ; le bon est accepté.
#[test]
fn req03_audience() {
    let b = Bench::start("req03");
    let other = b.token(json!({
        "iss": b.issuer, "aud": "https://autre.example.org/mcp", "exp": now() + 600
    }));
    let (status, challenge, _) = b.tools_list(Some(&other));
    assert_eq!(status, 401);
    assert!(challenge.unwrap().contains("invalid_audience"));
    let other_issuer = b.token(json!({
        "iss": "https://autre-emetteur.example.org", "aud": b.mcp, "exp": now() + 600
    }));
    assert_eq!(b.tools_list(Some(&other_issuer)).0, 401);
    let good = b.token(json!({ "iss": b.issuer, "aud": b.mcp, "exp": now() + 600 }));
    let (status, _, body) = b.tools_list(Some(&good));
    assert_eq!(status, 200, "{body}");
    assert!(body["result"]["tools"].as_array().unwrap().len() > 10);
}

/// REQ-04, REQ-05, REQ-07, REQ-08 : parcours complet du client intégré avec un serveur
/// d'autorisation qui accepte les documents de métadonnées de client.
#[test]
fn req04_req05_req08_parcours_du_client_integre() {
    let b = Bench::start("req04");
    let token = b.login().expect("connexion");
    let (status, _, body) = b.tools_list(Some(&token));
    assert_eq!(status, 200, "{body}");

    let s = b.state.lock().unwrap();
    // REQ-05 : aucun enregistrement dynamique, alors qu'il était annoncé.
    assert_eq!(s.registrations, 0, "{:?}", s.log);
    assert!(!s.log.iter().any(|p| p == "/register"));
    let grant = s.grants.values().next().unwrap();
    // REQ-04 : l'identifiant est l'URL HTTPS du document de métadonnées.
    assert_eq!(grant.client_id, CLIENT_ID);
    assert!(grant.client_id.starts_with("https://"));
    // REQ-08 : PKCE S256.
    assert_eq!(grant.method, "S256");
    assert_eq!(grant.resource, b.mcp);
    // REQ-07 : document natif.
    assert_eq!(client::client_metadata()["application_type"], "native");
}

/// REQ-06 : réponse d'autorisation avec un `iss` falsifié : flux interrompu, aucun échange de
/// code.
#[test]
fn req06_iss_falsifie() {
    let b = Bench::start("req06");
    b.state.lock().unwrap().iss_override = Some("https://pirate.example.org".into());
    let e = b.login().unwrap_err();
    assert_eq!(e.code, "issuer_mismatch");
    let s = b.state.lock().unwrap();
    assert!(!s.log.iter().any(|p| p == "/token"), "{:?}", s.log);
}

/// Serveur d'autorisation sans documents de métadonnées de client : refus, pas de repli sur
/// l'enregistrement dynamique (REQ-05).
#[test]
fn req05_sans_cimd_pas_d_enregistrement() {
    struct NoCimd(HttpFetch);
    impl Fetch for NoCimd {
        fn get_json(&self, url: &str) -> Result<Option<Value>, plancraft_mcp::auth::AuthError> {
            let mut v = self.0.get_json(url)?;
            if let Some(doc) = v.as_mut() {
                if doc.get("client_id_metadata_document_supported").is_some() {
                    doc["client_id_metadata_document_supported"] = json!(false);
                }
            }
            Ok(v)
        }
        fn post_form(
            &self,
            url: &str,
            form: &[(&str, &str)],
        ) -> Result<Value, plancraft_mcp::auth::AuthError> {
            self.0.post_form(url, form)
        }
    }
    let b = Bench::start("req05");
    let (_, challenge, _) = b.tools_list(None);
    let e = client::discover(&NoCimd(HttpFetch::new()), &b.mcp, challenge.as_deref()).unwrap_err();
    assert_eq!(e.code, "cimd_unsupported");
    assert_eq!(b.state.lock().unwrap().registrations, 0);
}

/// Rotation des clés : un jeton signé par une nouvelle clé est accepté après relecture des clés.
#[test]
fn rotation_des_cles() {
    let b = Bench::start("rotation");
    let first = b.token(json!({ "iss": b.issuer, "aud": b.mcp, "exp": now() + 600 }));
    assert_eq!(b.tools_list(Some(&first)).0, 200);
    b.state.lock().unwrap().keys.push(Key::new("k2"));
    let second = b.token(json!({ "iss": b.issuer, "aud": b.mcp, "exp": now() + 600 }));
    assert_eq!(b.tools_list(Some(&second)).0, 200);
}

/// REQ-09 : sans autorisation, une écoute hors de la boucle locale est refusée.
#[test]
fn req09_sans_autorisation_boucle_locale_seulement() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let env = Arc::new(plancraft_commands::SystemEnv::with_data_dir(
        std::env::temp_dir().join(format!("plancraft-auth-req09-{}", std::process::id())),
    ));
    let server = PlanCraftServer::new(env, "fr");
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("0.0.0.0:0"))
        .unwrap();
    let e = rt
        .block_on(plancraft_mcp::serve_http_with(server, listener, None))
        .unwrap_err();
    assert!(e.to_string().contains("--auth"), "{e}");
}
