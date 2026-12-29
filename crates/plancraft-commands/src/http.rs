//! Client HTTP des services publics en ligne (S20.2), hors navigateur.
//!
//! [`get`] : requêtes GET en `https` seulement, sans clé d'API ni cookie ; mandataire pris dans
//! l'environnement (`HTTPS_PROXY`, `ALL_PROXY`), certificats du système. Délai global de 30 s.
//! [`send`] : fournisseur de l'assistant intégré, avec la clé de l'utilisateur (S14.13). Aucune
//! redirection suivie ; `http` seulement sur la boucle locale, sans mandataire (S14.25).

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use crate::assistant::Address;
use crate::project::{HttpRequest, HttpResponse, IoError};

/// Délai maximal d'une requête, réponse comprise.
const TIMEOUT: Duration = Duration::from_secs(30);
/// Délai maximal d'une requête à un assistant : un modèle peut réfléchir plusieurs minutes.
const SEND_TIMEOUT: Duration = Duration::from_secs(600);
/// Attentes avant de renvoyer une requête à un service surchargé.
const RETRY: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(8)];
/// Taille maximale d'une réponse lue (16 Mio).
const MAX_BODY: u64 = 16 * 1024 * 1024;

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| build(false))
}

/// Client des services de l'ordinateur même : `http` admis, jamais de mandataire.
fn local_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| build(true))
}

fn build(local: bool) -> ureq::Agent {
    // ring : seul fournisseur admis par la politique de licences (deny.toml).
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    // Certificats du système ; ceux qui ne se lisent pas sont ignorés.
    let certs: Vec<ureq::tls::Certificate<'static>> = rustls_native_certs::load_native_certs()
        .certs
        .into_iter()
        .map(|c| ureq::tls::Certificate::from_der(c.as_ref()).to_owned())
        .collect();
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::new_with_certs(&certs))
        .unversioned_rustls_crypto_provider(provider)
        .build();
    let mut config = ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(!local)
        .timeout_global(Some(TIMEOUT))
        .user_agent(concat!("PlanCraft/", env!("CARGO_PKG_VERSION")));
    if local {
        config = config.proxy(None);
    }
    config.build().into()
}

fn error(url: &str, detail: String) -> IoError {
    IoError {
        code: "io_error",
        path: url.to_owned(),
        detail,
    }
}

/// Corps de la réponse à `GET url` ; statut hors 2xx, coupure ou délai dépassé : `io_error`.
pub fn get(url: &str) -> Result<Vec<u8>, IoError> {
    let mut resp = agent()
        .get(url)
        .call()
        .map_err(|e| error(url, e.to_string()))?;
    resp.body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_vec()
        .map_err(|e| error(url, e.to_string()))
}

/// Envoie `request` (S14.13) ; un service surchargé (429, 5xx) est rappelé deux fois.
pub fn send(request: &HttpRequest) -> Result<HttpResponse, IoError> {
    let mut waits = RETRY.iter().filter(|_| request.timeout.is_none());
    loop {
        let resp = send_once(request)?;
        let busy = resp.status == 429 || resp.status >= 500;
        match waits.next().filter(|_| busy) {
            Some(wait) => std::thread::sleep(*wait),
            None => return Ok(resp),
        }
    }
}

fn send_once(request: &HttpRequest) -> Result<HttpResponse, IoError> {
    let fail = |e: ureq::Error| error(&request.url, e.to_string());
    // Dernier contrôle, à la sortie : l'adresse jointe est celle qui a été acceptée.
    let address = Address::parse(request.url.split('?').next().unwrap_or_default())
        .ok_or_else(|| error(&request.url, "assistant_address_refused".to_owned()))?;
    let agent = if address.is_local() {
        local_agent()
    } else {
        agent()
    };
    let result = match &request.body {
        Some(body) => {
            let mut r = agent.post(&request.url);
            for (k, v) in &request.headers {
                r = r.header(*k, v);
            }
            r.config()
                .timeout_global(Some(request.timeout.unwrap_or(SEND_TIMEOUT)))
                .max_redirects(0)
                .http_status_as_error(false)
                .build()
                .send(body.as_slice())
        }
        None => {
            let mut r = agent.get(&request.url);
            for (k, v) in &request.headers {
                r = r.header(*k, v);
            }
            r.config()
                .timeout_global(Some(request.timeout.unwrap_or(TIMEOUT)))
                .max_redirects(0)
                .http_status_as_error(false)
                .build()
                .call()
        }
    };
    let mut resp = result.map_err(fail)?;
    Ok(HttpResponse {
        status: resp.status().as_u16(),
        body: resp
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_vec()
            .map_err(fail)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(url: &str) -> HttpRequest {
        HttpRequest {
            url: url.to_owned(),
            headers: Vec::new(),
            body: None,
            timeout: Some(Duration::from_millis(200)),
        }
    }

    /// S14.25/REQ-04 : rien de ce qui vise l'ordinateur ne passe par un mandataire.
    #[test]
    fn boucle_locale_sans_mandataire() {
        assert!(local_agent().config().proxy().is_none());
        assert!(agent().config().https_only());
    }

    /// S14.25/REQ-08 : dernier contrôle, même si l'appelant a laissé passer l'adresse.
    #[test]
    fn http_refuse_hors_de_l_ordinateur() {
        for url in ["http://exemple.org/v1", "http://localhost@exemple.org/v1"] {
            assert_eq!(
                send(&request(url)).unwrap_err().detail,
                "assistant_address_refused"
            );
        }
    }
}
