//! Service de mise à jour du bureau (S25.8) : extension de Tauri, réglée par `plugins.updater` de
//! `tauri.conf.json`. Elle lit le manifeste de la dernière version publiée, télécharge le paquet
//! du système et n'installe que s'il est signé par la clé du projet, pour la version annoncée
//! (`requireSignedVersion`). Sans clé publique, l'application n'a pas de service : rien n'est
//! demandé ni annoncé.

use std::time::Duration;

use plancraft_commands::recovery::SessionMark;
use plancraft_commands::update::{
    not_applicable, package_prefix, unreachable, user_agent, Installed, Reason, Updater, TIMEOUT,
};
use plancraft_commands::CommandError;
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Error, Update, UpdaterBuilder, UpdaterExt};

/// Un téléchargement sans aucune donnée pendant ce temps est abandonné.
const STALLED: Duration = Duration::from_secs(30);

/// L'extension, vue par `update.check` et `update.install`.
pub struct Service<R: Runtime> {
    app: AppHandle<R>,
    /// Retirée juste avant que l'installateur de Windows arrête l'application, qui ne passe alors
    /// pas par sa fin normale.
    session: SessionMark,
    /// Début permis de l'adresse des paquets d'une version.
    packages: fn(&str) -> String,
    can_install: bool,
    /// Fichier remplacé (essais) ; sinon celui de l'application.
    target: Option<std::path::PathBuf>,
}

impl<R: Runtime> Service<R> {
    /// Service de cette copie, ou `None` si elle n'a pas de clé publique.
    pub fn new(app: &AppHandle<R>, session: SessionMark) -> Option<Self> {
        let pubkey = &app.config().plugins.0.get("updater")?["pubkey"];
        if pubkey.as_str().is_none_or(str::is_empty) {
            return None;
        }
        Some(Self {
            app: app.clone(),
            session,
            packages: package_prefix,
            can_install: self_installing(tauri::utils::platform::bundle_type()),
            target: None,
        })
    }

    fn builder(&self) -> Result<UpdaterBuilder, Error> {
        let mut builder = self
            .app
            .updater_builder()
            .header("User-Agent", user_agent())?;
        if let Some(target) = &self.target {
            builder = builder.executable_path(target);
        }
        #[cfg(windows)]
        {
            // L'espace de travail est retenu ici (`stops_application`) : ne pas le reprendre. Pas de
            // `cleanup_before_exit` : il cache les fenêtres, et l'application continue si
            // l'installateur ne démarre pas.
            let session = self.session.clone();
            builder = builder.on_before_exit(move || session.lift());
        }
        Ok(builder.configure_client(|c| c.connect_timeout(TIMEOUT).read_timeout(STALLED)))
    }

    /// Version publiée plus récente que celle-ci.
    fn find(&self) -> Result<Option<Update>, CommandError> {
        let updater = self
            .builder()
            .and_then(|b| b.timeout(TIMEOUT).build())
            .map_err(error)?;
        let update = tauri::async_runtime::block_on(updater.check()).map_err(error)?;
        match update {
            Some(u)
                if !u
                    .download_url
                    .as_str()
                    .starts_with(&(self.packages)(&u.version)) =>
            {
                Err(unreachable(format!("adresse refusée : {}", u.download_url)))
            }
            update => Ok(update),
        }
    }
}

/// Paquets que l'extension remplace elle-même. Le DEB appartient au gestionnaire du système, et un
/// exécutable hors paquet (construction locale) n'a rien à remplacer.
fn self_installing(bundle: Option<BundleType>) -> bool {
    matches!(
        bundle,
        Some(BundleType::AppImage | BundleType::App | BundleType::Msi | BundleType::Nsis)
    )
}

/// Erreur de l'extension, en erreur de commande.
fn error(e: Error) -> CommandError {
    match e {
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => {
            CommandError::new("update_signature_invalid").param("detail", e.to_string())
        }
        Error::Reqwest(_)
        | Error::Network(_)
        | Error::ReleaseNotFound
        | Error::Serialization(_)
        | Error::Semver(_)
        | Error::TargetNotFound(_)
        | Error::TargetsNotFound(_) => unreachable(e),
        // Dossier protégé, disque plein, archive illisible : la copie en place est gardée.
        _ => not_applicable(Reason::Manual).param("detail", e.to_string()),
    }
}

impl<R: Runtime> Updater for Service<R> {
    fn check(&self) -> Result<Option<String>, CommandError> {
        Ok(self.find()?.map(|u| u.version))
    }

    fn install(
        &self,
        version: &str,
        ready: &dyn Fn() -> Result<(), CommandError>,
    ) -> Result<Installed, CommandError> {
        if !self.can_install {
            return Err(not_applicable(Reason::Manual));
        }
        // Le manifeste a pu changer depuis l'annonce : seule la version montrée est installée.
        let update = self
            .find()?
            .filter(|u| u.version == version)
            .ok_or_else(|| unreachable("version annoncée absente du manifeste"))?;
        let package =
            tauri::async_runtime::block_on(update.download(|_, _| {}, || {})).map_err(error)?;
        ready()?;
        // Windows : l'installateur arrête l'application ici, puis la relance.
        update.install(package).map_err(|e| {
            // L'installateur n'a pas démarré : la session continue.
            self.session.put_back();
            error(e)
        })?;
        Ok(Installed {
            restart_required: true,
        })
    }

    fn can_install(&self) -> bool {
        self.can_install
    }

    fn stops_application(&self) -> bool {
        cfg!(windows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use minisign::{KeyAlgorithm, KeyPair};
    use plancraft_commands::SystemEnv;
    use plancraft_desktop::update::NoticeState;
    use plancraft_desktop::Desktop;
    use serde_json::json;
    use std::io::{Cursor, Read, Write};
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime};

    /// Début d'un exécutable Linux : l'extension refuse un paquet AppImage qui n'en est pas un.
    const PACKAGE: &[u8] =
        b"\x7fELF nouvelle version, plus longue que l'en-tete d'un programme de 64 bits";

    /// En base64, comme les fichiers `.pub` et `.sig` de l'outil de Tauri.
    fn base64(text: &str) -> String {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let group = |c: &[u8]| {
            let n = c.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
            (0..4)
                .map(|i| match i <= c.len() {
                    true => T[(n >> (18 - 6 * i)) as usize & 63] as char,
                    false => '=',
                })
                .collect::<String>()
        };
        text.as_bytes().chunks(3).map(group).collect()
    }

    /// Clé d'essai, fabriquée pour un essai et perdue avec lui.
    fn key() -> KeyPair {
        KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap()
    }

    fn sign(key: &KeyPair, version: &str) -> String {
        let comment = format!("timestamp:1\tfile:PlanCraft\tversion:{version}");
        let sig = minisign::sign(
            Some(&key.pk),
            &key.sk,
            Cursor::new(PACKAGE),
            Some(&comment),
            None,
        );
        base64(&sig.unwrap().into_string())
    }

    /// Serveur local : `/latest.json` et `/paquet`. Garde les requêtes reçues, en-têtes compris.
    struct Server {
        url: String,
        requests: Arc<Mutex<Vec<String>>>,
    }
    impl Server {
        fn paths(&self) -> Vec<String> {
            let r = self.requests.lock().unwrap();
            r.iter()
                .map(|r| r.split(' ').nth(1).unwrap().to_owned())
                .collect()
        }
    }

    /// Annonce `version` avec `signature`. Une version vide : le serveur accepte les connexions
    /// et ne répond jamais.
    fn server(version: &str, signature: &str) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let platform = json!({ "signature": signature, "url": format!("{url}/paquet") });
        let targets = [
            "linux-x86_64",
            "windows-x86_64",
            "darwin-aarch64",
            "darwin-x86_64",
        ];
        let platforms: serde_json::Map<_, _> = targets
            .iter()
            .map(|t| (t.to_string(), platform.clone()))
            .collect();
        let manifest = json!({ "version": version, "platforms": platforms }).to_string();
        let mute = version.is_empty();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        std::thread::spawn(move || {
            let mut kept = Vec::new();
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = Vec::new();
                let mut byte = [0];
                while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                    request.push(byte[0]);
                }
                let request = String::from_utf8(request).unwrap();
                let body = match request.starts_with("GET /paquet ") {
                    true => PACKAGE,
                    false => manifest.as_bytes(),
                };
                seen.lock().unwrap().push(request);
                if mute {
                    kept.push(stream);
                    continue;
                }
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&[head.as_bytes(), body].concat());
            }
        });
        Server { url, requests }
    }

    /// Dossier d'essai avec le fichier de la version en place.
    struct Installed(PathBuf);
    impl Installed {
        fn new(name: &str) -> Self {
            let name = format!("plancraft-maj-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("PlanCraft.AppImage"), "ancienne version").unwrap();
            Self(dir)
        }
        fn file(&self) -> PathBuf {
            self.0.join("PlanCraft.AppImage")
        }
        fn content(&self) -> Vec<u8> {
            std::fs::read(self.file()).unwrap()
        }
    }
    impl Drop for Installed {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Application 0.1.0 qui a la clé publique `pubkey` et remplace `target`.
    fn service(url: &str, pubkey: &str, target: &Path) -> Option<Service<MockRuntime>> {
        let mut context = mock_context(noop_assets());
        let endpoint = format!("{url}/latest.json");
        let config =
            json!({ "pubkey": pubkey, "endpoints": [endpoint], "requireSignedVersion": true });
        context
            .config_mut()
            .plugins
            .0
            .insert("updater".into(), config);
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .unwrap();
        let env = SystemEnv::with_data_dir(target.with_file_name("session"));
        let session = Desktop::new(Arc::new(env), "fr").session_mark();
        let mut service = Service::new(app.handle(), session)?;
        service.packages = |_| "http://127.0.0.1:".to_owned();
        service.can_install = true;
        service.target = Some(target.to_owned());
        Some(service)
    }

    fn public(key: &KeyPair) -> String {
        base64(&key.pk.to_box().unwrap().into_string())
    }

    #[test]
    fn sans_cle_publique_pas_de_service() {
        let dir = Installed::new("sans-cle");
        assert!(service("http://127.0.0.1:9", "", &dir.file()).is_none());
    }

    /// REQ-03 : la requête ne porte que la version, le système et l'architecture.
    #[test]
    fn req03_requete_anonyme() {
        let (key, dir) = (key(), Installed::new("anonyme"));
        let server = server("0.2.0", &sign(&key, "0.2.0"));
        let service = service(&server.url, &public(&key), &dir.file()).unwrap();
        assert_eq!(service.check().unwrap().as_deref(), Some("0.2.0"));
        let requests = server.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        let mut lines: Vec<_> = requests[0]
            .trim_end()
            .split("\r\n")
            .map(|l| match l.split_once(": ") {
                Some((name, value)) => format!("{}: {value}", name.to_lowercase()),
                None => l.to_owned(),
            })
            .collect();
        lines[1..].sort();
        assert_eq!(
            lines,
            [
                "GET /latest.json HTTP/1.1".to_owned(),
                "accept: application/json".to_owned(),
                format!("host: {}", server.url.trim_start_matches("http://")),
                format!("user-agent: {}", user_agent()),
            ]
        );
    }

    /// Un manifeste qui envoie ailleurs que sur la page de sa version n'est pas suivi.
    #[test]
    fn adresse_etrangere_refusee() {
        let (key, dir) = (key(), Installed::new("adresse"));
        let server = server("0.2.0", &sign(&key, "0.2.0"));
        let mut service = service(&server.url, &public(&key), &dir.file()).unwrap();
        service.packages = package_prefix;
        assert_eq!(service.check().unwrap_err().code, "update_unreachable");
        let e = service.install("0.2.0", &|| Ok(())).unwrap_err();
        assert_eq!(e.code, "update_unreachable");
        assert_eq!(server.paths(), ["/latest.json", "/latest.json"]);
        assert_eq!(dir.content(), b"ancienne version");
    }

    /// Même version ou plus ancienne : rien à annoncer.
    #[test]
    fn version_a_jour() {
        let (key, dir) = (key(), Installed::new("a-jour"));
        for version in ["0.1.0", "0.0.9"] {
            let server = server(version, &sign(&key, version));
            let service = service(&server.url, &public(&key), &dir.file()).unwrap();
            assert_eq!(service.check().unwrap(), None, "{version}");
        }
    }

    /// REQ-05 : signature d'une autre clé, abîmée, ou d'une autre version : rien n'est installé.
    #[test]
    fn req05_signature_refusee() {
        let (trusted, other) = (key(), key());
        let dir = Installed::new("refusee");
        let bad = [
            sign(&other, "0.2.0"),
            // Ancien paquet du projet, annoncé sous un numéro plus récent.
            sign(&trusted, "0.1.0"),
            "abc".to_owned(),
        ];
        for signature in bad {
            let server = server("0.2.0", &signature);
            let service = service(&server.url, &public(&trusted), &dir.file()).unwrap();
            let e = service.install("0.2.0", &|| Ok(())).unwrap_err();
            assert_eq!(e.code, "update_signature_invalid", "{e:?}");
            assert_eq!(server.paths(), ["/latest.json", "/paquet"]);
            assert_eq!(dir.content(), b"ancienne version");
        }
    }

    #[test]
    fn installe_la_version_annoncee() {
        let (key, dir) = (key(), Installed::new("installe"));
        let server = server("0.2.0", &sign(&key, "0.2.0"));
        let service = service(&server.url, &public(&key), &dir.file()).unwrap();
        // Le manifeste annonce une autre version que celle montrée : rien n'est téléchargé.
        let e = service.install("0.3.0", &|| Ok(())).unwrap_err();
        assert_eq!(e.code, "update_unreachable");
        assert_eq!(server.paths(), ["/latest.json"]);
        // Projet modifié pendant le téléchargement (REQ-07) : rien n'est remplacé.
        let modified = || Err(CommandError::new("unsaved_changes"));
        let e = service.install("0.2.0", &modified).unwrap_err();
        assert_eq!(e.code, "unsaved_changes");
        assert_eq!(dir.content(), b"ancienne version");
        // L'installation elle-même : AppImage seulement, les autres remplacent l'application.
        #[cfg(target_os = "linux")]
        {
            let out = service.install("0.2.0", &|| Ok(())).unwrap();
            assert!(out.restart_required);
            assert_eq!(dir.content(), PACKAGE);
        }
    }

    /// REQ-01, REQ-02, REQ-04 et REQ-06, de l'application au serveur : une requête au démarrage,
    /// aucune si la préférence est inactive, aucun paquet téléchargé sans un clic.
    #[test]
    fn req01_req02_req06_du_demarrage_au_bandeau() {
        let (key, dir) = (key(), Installed::new("demarrage"));
        let server = server("9.2.0", &sign(&key, "9.2.0"));
        let start = || {
            let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("data")));
            let mut d = Desktop::new(env, "fr");
            let service = service(&server.url, &public(&key), &dir.file()).unwrap();
            d.set_updater(Arc::new(service));
            d
        };
        let mut d = start();
        d.update_check(false);
        let notice = d.update_wait(20_000).unwrap();
        assert_eq!(notice.state, NoticeState::Available);
        assert_eq!(notice.version.as_deref(), Some("9.2.0"));
        assert!(notice.notes_url.unwrap().ends_with("/v9.2.0"));
        assert_eq!(server.paths(), ["/latest.json"]);
        let off = json!({ "values": { "updates.check": false } });
        d.execute("prefs.set", off).unwrap();
        let mut d = start();
        d.update_check(false);
        assert_eq!(d.update_wait(20_000), None);
        assert_eq!(server.paths(), ["/latest.json"], "aucune requête");
    }

    /// REQ-09 : serveur muet, abandon après 10 s.
    #[test]
    fn req09_serveur_muet() {
        let dir = Installed::new("muet");
        let server = server("", "");
        let service = service(&server.url, &public(&key()), &dir.file()).unwrap();
        let start = std::time::Instant::now();
        assert_eq!(service.check().unwrap_err().code, "update_unreachable");
        let elapsed = start.elapsed();
        assert!(elapsed >= TIMEOUT && elapsed < TIMEOUT * 2, "{elapsed:?}");
    }

    #[test]
    fn paquets_qui_se_remplacent_eux_memes() {
        for b in [
            BundleType::AppImage,
            BundleType::App,
            BundleType::Msi,
            BundleType::Nsis,
        ] {
            assert!(self_installing(Some(b)));
        }
        assert!(!self_installing(Some(BundleType::Deb)));
        assert!(!self_installing(None));
    }
}
