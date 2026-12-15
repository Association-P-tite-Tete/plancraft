//! Pont `plancraft-cli mcp --connect` (S14.1/REQ-14) : l'assistant pilote l'application de bureau
//! ouverte.
//!
//! - L'application ouvre une écoute TCP sur la boucle locale (port choisi par le système) et sert
//!   le protocole MCP 2026-07-28 sur chaque connexion, avec l'espace de travail qu'elle affiche :
//!   l'assistant et l'interface voient les mêmes documents, la même sélection.
//! - Elle écrit son port et un jeton aléatoire dans `desktop/bridge.json`, dans le stockage de
//!   l'application (dossier de l'utilisateur). Une connexion qui ne commence pas par ce jeton est
//!   fermée : un autre compte de la machine ne peut pas piloter l'application.
//! - `plancraft-cli mcp --connect` lit ce fichier, envoie le jeton puis relaie octet pour octet
//!   son entrée et sa sortie standard : le client MCP croit parler au serveur stdio habituel.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use plancraft_commands::Env;
use rmcp::ServiceExt;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use crate::{PlanCraftServer, ServeError};

/// Clé du fichier du pont dans le stockage de l'application.
pub const BRIDGE_KEY: &str = "desktop/bridge.json";

/// Délai d'envoi du jeton par le client.
const TOKEN_TIMEOUT: Duration = Duration::from_secs(5);

/// Longueur maximale de la ligne du jeton, en octets.
const TOKEN_MAX: u64 = 256;

/// Contenu de `desktop/bridge.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeInfo {
    /// Port TCP sur 127.0.0.1.
    pub port: u16,
    /// Jeton à envoyer en première ligne.
    pub token: String,
    /// Processus de l'application.
    pub pid: u32,
}

/// Appelé à chaque connexion ou déconnexion d'un assistant, avec le nombre de connectés.
pub type OnChange = Arc<dyn Fn(usize) + Send + Sync>;

/// Pont ouvert par l'application.
pub struct Bridge {
    pub info: BridgeInfo,
    connected: Arc<AtomicUsize>,
    accept: tokio::task::JoinHandle<()>,
}

impl Bridge {
    /// Assistants connectés en ce moment.
    pub fn connected(&self) -> usize {
        self.connected.load(Ordering::SeqCst)
    }

    /// Ferme l'écoute et retire le fichier du pont.
    pub fn close(self, env: &dyn Env) {
        self.accept.abort();
        let _ = env.data_delete(BRIDGE_KEY);
    }
}

/// Jeton aléatoire de 40 octets, en hexadécimal.
fn token(env: &dyn Env) -> String {
    (0..4)
        .flat_map(|_| env.random_bytes())
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Ouvre le pont sur le moteur tokio courant et écrit `desktop/bridge.json`.
pub async fn start(
    server: PlanCraftServer,
    env: &dyn Env,
    on_change: OnChange,
) -> Result<Bridge, ServeError> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let info = BridgeInfo {
        port: listener.local_addr()?.port(),
        token: token(env),
        pid: std::process::id(),
    };
    env.data_write(
        BRIDGE_KEY,
        &serde_json::to_vec_pretty(&info).expect("JSON sérialisable"),
    )
    .map_err(|e| format!("{} : {}", e.code, e.path))?;
    let connected = Arc::new(AtomicUsize::new(0));
    let accept = tokio::spawn(accept_loop(
        listener,
        server,
        info.token.clone(),
        connected.clone(),
        on_change,
    ));
    Ok(Bridge {
        info,
        connected,
        accept,
    })
}

async fn accept_loop(
    listener: TcpListener,
    server: PlanCraftServer,
    token: String,
    connected: Arc<AtomicUsize>,
    on_change: OnChange,
) {
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(serve_connection(
            stream,
            server.clone(),
            token.clone(),
            connected.clone(),
            on_change.clone(),
        ));
    }
}

async fn serve_connection(
    stream: TcpStream,
    server: PlanCraftServer,
    token: String,
    connected: Arc<AtomicUsize>,
    on_change: OnChange,
) {
    let (read, write) = stream.into_split();
    let mut first = BufReader::new(read).take(TOKEN_MAX);
    let mut line = String::new();
    let received = tokio::time::timeout(TOKEN_TIMEOUT, first.read_line(&mut line)).await;
    if !matches!(received, Ok(Ok(_))) || line.trim_end() != token {
        return;
    }
    let read = first.into_inner();
    on_change(connected.fetch_add(1, Ordering::SeqCst) + 1);
    if let Ok(service) = server.serve((read, write)).await {
        let _ = service.waiting().await;
    }
    on_change(connected.fetch_sub(1, Ordering::SeqCst) - 1);
}

/// Lit `desktop/bridge.json` : `None` si aucune application n'est ouverte.
pub fn read_info(env: &dyn Env) -> Option<BridgeInfo> {
    let bytes = env.data_read(BRIDGE_KEY).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Relie l'entrée et la sortie standard au pont de l'application ouverte, jusqu'à la fermeture
/// de l'entrée puis de la connexion.
pub async fn connect_stdio(info: &BridgeInfo) -> Result<(), ServeError> {
    relay(info, tokio::io::stdin(), tokio::io::stdout()).await
}

/// Relaie `input` vers le pont et ses réponses vers `output` (tests : flux en mémoire).
pub async fn relay<R, W>(info: &BridgeInfo, mut input: R, mut output: W) -> Result<(), ServeError>
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let mut stream = TcpStream::connect(("127.0.0.1", info.port)).await?;
    stream
        .write_all(format!("{}\n", info.token).as_bytes())
        .await?;
    let (mut read, mut write) = stream.into_split();
    let upstream = async {
        tokio::io::copy(&mut input, &mut write).await?;
        // Fin de l'entrée : le serveur finit les réponses en cours puis ferme.
        write.shutdown().await
    };
    let downstream = async {
        tokio::io::copy(&mut read, &mut output).await?;
        output.flush().await
    };
    let (up, down) = tokio::join!(upstream, downstream);
    closed_by_peer(up)?;
    closed_by_peer(down)?;
    Ok(())
}

/// Une connexion fermée par l'application (jeton refusé, application quittée) termine le relais
/// normalement : Windows la signale par une erreur (ConnectionAborted) là où Linux lit une fin.
fn closed_by_peer(r: std::io::Result<()>) -> std::io::Result<()> {
    use std::io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset};
    match r {
        Err(e) if matches!(e.kind(), ConnectionAborted | ConnectionReset | BrokenPipe) => Ok(()),
        r => r,
    }
}
