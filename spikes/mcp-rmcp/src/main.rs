//! `spike-mcp-rmcp` : serveur stdio (par défaut) ou Streamable HTTP sans état (`--http <adresse>`,
//! fonctionnalité `http`, pour le banc de conformité).

use rmcp::ServiceExt;
use spike_mcp_rmcp::ServeurSpike;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--http") {
        let adresse = args
            .get(i + 1)
            .map(String::as_str)
            .unwrap_or("127.0.0.1:3000");
        return http(adresse).await;
    }
    let service = ServeurSpike::new().serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}

#[cfg(feature = "http")]
async fn http(adresse: &str) -> anyhow::Result<()> {
    use rmcp::transport::streamable_http_server::{
        session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
    };
    // Réglages indispensables : les valeurs par défaut de rmcp 3.12 gardent le mode à sessions
    // et tolèrent l'absence d'en-têtes de version (compatibilité ascendante).
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false) // aucune session
        .with_stateless_protocol_metadata_required(true) // en-têtes et _meta exigés à chaque requête
        .with_json_response(true) // réponse JSON simple, pas de flux
        .with_sse_keep_alive(None);
    let service = StreamableHttpService::new(
        || Ok(ServeurSpike::new()),
        LocalSessionManager::default().into(),
        config,
    );
    let app = axum::Router::new().nest_service("/mcp", service);
    let ecoute = tokio::net::TcpListener::bind(adresse).await?;
    eprintln!("serveur MCP 2026-07-28 sur http://{adresse}/mcp");
    axum::serve(ecoute, app).await?;
    Ok(())
}

#[cfg(not(feature = "http"))]
async fn http(_adresse: &str) -> anyhow::Result<()> {
    anyhow::bail!("recompiler avec --features http")
}
