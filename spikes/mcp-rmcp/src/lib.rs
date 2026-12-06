//! Spike S00.11 : serveur MCP fixé sur la spécification 2026-07-28, sans état.
//!
//! - une seule version annoncée et acceptée : 2026-07-28 ;
//! - la poignée de main historique est refusée (aucune version à poignée de main n'est servie) ;
//! - un outil `echo` avec schéma d'entrée et de sortie.

use std::borrow::Cow;

use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{Implementation, ProtocolVersion, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router, Json, ServerHandler,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// La seule version du protocole servie par PlanCraft.
pub const PROTOCOLE: ProtocolVersion = ProtocolVersion::V_2026_07_28;
const VERSIONS: &[ProtocolVersion] = &[PROTOCOLE];

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EchoEntree {
    /// Texte à renvoyer.
    pub texte: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct EchoSortie {
    /// Texte reçu, renvoyé tel quel.
    pub texte: String,
    /// Nombre de caractères du texte.
    pub longueur: usize,
}

#[derive(Debug, Clone)]
pub struct ServeurSpike {
    tool_router: ToolRouter<Self>,
}

impl Default for ServeurSpike {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router(router = tool_router)]
impl ServeurSpike {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    /// Renvoie le texte reçu et sa longueur.
    #[tool(name = "echo")]
    pub async fn echo(&self, Parameters(e): Parameters<EchoEntree>) -> Json<EchoSortie> {
        let longueur = e.texte.chars().count();
        Json(EchoSortie {
            texte: e.texte,
            longueur,
        })
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for ServeurSpike {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::new(ServerCapabilities::builder().enable_tools().build());
        info.server_info = Implementation::new("plancraft-spike-mcp", env!("CARGO_PKG_VERSION"));
        info.protocol_version = PROTOCOLE;
        info
    }

    /// Fixe explicitement 2026-07-28 : `server/discover` n'annonce qu'elle, toute autre version
    /// est refusée, et la poignée de main historique n'a aucune version à négocier.
    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(VERSIONS)
    }
}
