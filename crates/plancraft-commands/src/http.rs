//! Client HTTP des services publics en ligne (S20.2), hors navigateur.
//!
//! Requêtes GET en `https` seulement, sans clé d'API ni cookie ; mandataire pris dans
//! l'environnement (`HTTPS_PROXY`, `ALL_PROXY`), certificats du système. Délai global de 30 s.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use crate::project::IoError;

/// Délai maximal d'une requête, réponse comprise.
const TIMEOUT: Duration = Duration::from_secs(30);
/// Taille maximale d'une réponse lue (16 Mio).
const MAX_BODY: u64 = 16 * 1024 * 1024;

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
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
        ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .timeout_global(Some(TIMEOUT))
            .user_agent(concat!("PlanCraft/", env!("CARGO_PKG_VERSION")))
            .build()
            .into()
    })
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
