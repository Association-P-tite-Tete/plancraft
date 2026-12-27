//! Hôte du navigateur (S14.2/REQ-03, REQ-04) : horloge et aléa du navigateur, fichiers en
//! mémoire. La page dépose les fichiers ouverts par l'utilisateur et reprend ceux qu'il
//! enregistre ; le stockage durable (projets gardés dans le navigateur) est fait par la page,
//! dans le stockage privé de l'origine. Rien ne part vers un serveur, sauf une recherche au cadastre
//! demandée par l'utilisateur (S24.15).

use std::collections::BTreeMap;
use std::sync::Mutex;

use plancraft_commands::{Env, IoError};

/// Fichiers de l'hôte : chemins de la page (`/Maison.plancraft`), entrées du stockage de
/// l'application (`data:`), blocs d'historique (`spill:`).
#[derive(Default)]
pub struct WebEnv {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    /// Projets gardés dans le stockage privé de l'origine, par nom (S25.1/REQ-13) : la page
    /// tient cette liste à jour ; un récent `/<nom>` existe s'il y est.
    stored: Mutex<Vec<String>>,
    /// Fichiers écrits par des commandes et pas encore repris par la page.
    written: Mutex<Vec<String>>,
}

fn not_found(path: &str) -> IoError {
    IoError {
        code: "file_not_found",
        path: path.to_owned(),
        detail: String::new(),
    }
}

impl WebEnv {
    fn files(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Vec<u8>>> {
        self.files.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Dépose un fichier choisi par l'utilisateur.
    pub fn put(&self, path: &str, bytes: Vec<u8>) {
        self.files().insert(path.to_owned(), bytes);
    }

    /// Contenu d'un fichier écrit par une commande (enregistrement, export).
    pub fn get(&self, path: &str) -> Option<Vec<u8>> {
        self.files().get(path).cloned()
    }

    /// Contenu d'un fichier, retiré de la mémoire.
    pub fn take(&self, path: &str) -> Option<Vec<u8>> {
        self.files().remove(path)
    }

    /// Chemins des fichiers écrits depuis le dernier appel, dans l'ordre et sans doublon.
    pub fn take_written(&self) -> Vec<String> {
        std::mem::take(&mut *self.written.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Entrées du stockage de l'application (`data:`) utiles à une commande d'export : tout sauf
    /// les récupérations et archives des projets.
    pub fn shared_data(&self) -> Vec<String> {
        self.files()
            .keys()
            .filter(|k| k.starts_with("data:") && !k.starts_with("data:projects/"))
            .cloned()
            .collect()
    }

    /// Noms des projets gardés dans le navigateur.
    pub fn set_stored(&self, names: Vec<String>) {
        *self.stored.lock().unwrap_or_else(|e| e.into_inner()) = names;
    }

    /// Entrées du stockage de l'application dont la clé commence par `prefix`.
    pub fn data_entries(&self, prefix: &str) -> BTreeMap<String, Vec<u8>> {
        let start = format!("data:{prefix}");
        self.files()
            .iter()
            .filter(|(k, _)| k.starts_with(&start))
            .map(|(k, v)| (k["data:".len()..].to_owned(), v.clone()))
            .collect()
    }

    fn read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.files().get(key).cloned().ok_or_else(|| not_found(key))
    }
}

impl Env for WebEnv {
    fn now_millis(&self) -> i64 {
        now()
    }

    fn random_bytes(&self) -> [u8; 10] {
        random()
    }

    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.read(path)
    }

    fn file_exists(&self, path: &str) -> bool {
        let name = path.trim_start_matches('/');
        self.files().contains_key(path)
            || self
                .stored
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .any(|s| s == name)
    }

    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.put(path, bytes.to_vec());
        let mut written = self.written.lock().unwrap_or_else(|e| e.into_inner());
        if !written.iter().any(|w| w == path) {
            written.push(path.to_owned());
        }
        Ok(())
    }

    fn spill_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.put(&format!("spill:{key}"), bytes.to_vec());
        Ok(())
    }

    fn spill_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.read(&format!("spill:{key}"))
    }

    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.put(&format!("data:{key}"), bytes.to_vec());
        Ok(())
    }

    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.read(&format!("data:{key}"))
    }

    fn data_list(&self, prefix: &str) -> Result<Vec<(String, u64)>, IoError> {
        let dir = format!("data:{}/", prefix.trim_end_matches('/'));
        Ok(self
            .files()
            .iter()
            .filter_map(|(k, v)| {
                let rest = k.strip_prefix(&dir)?;
                (!rest.contains('/')).then(|| (k["data:".len()..].to_owned(), v.len() as u64))
            })
            .collect())
    }

    /// Service public en ligne (S20.2), sur action de l'utilisateur seulement : requête sans
    /// cookie ni identifiant, faite dans un worker (la page ne peut pas attendre une réponse).
    #[cfg(target_arch = "wasm32")]
    fn http_get(&self, url: &str) -> Result<Vec<u8>, IoError> {
        http_get(url).map_err(|e| IoError {
            code: "io_error",
            path: url.to_owned(),
            detail: format!("{e:?}"),
        })
    }

    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        self.files().remove(&format!("data:{key}"));
        Ok(())
    }
}

/// Délai maximal d'une requête, comme au bureau, en millisecondes.
#[cfg(target_arch = "wasm32")]
const HTTP_TIMEOUT_MS: u32 = 30_000;

#[cfg(target_arch = "wasm32")]
fn http_get(url: &str) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    if !url.starts_with("https://") {
        return Err("https".into());
    }
    let r = web_sys::XmlHttpRequest::new()?;
    r.open_with_async("GET", url, false)?;
    // Refusés dans une page pour une requête synchrone : seul un worker passe ici.
    r.set_response_type(web_sys::XmlHttpRequestResponseType::Arraybuffer);
    r.set_timeout(HTTP_TIMEOUT_MS);
    r.send()?;
    let status = r.status()?;
    if !(200..300).contains(&status) {
        return Err(format!("status {status}").into());
    }
    Ok(js_sys::Uint8Array::new(&r.response()?).to_vec())
}

#[cfg(target_arch = "wasm32")]
fn now() -> i64 {
    js_sys::Date::now() as i64
}

#[cfg(not(target_arch = "wasm32"))]
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
fn random() -> [u8; 10] {
    let mut b = [0u8; 10];
    // Lu sur l'objet global : un worker n'a pas de `window`.
    let filled = js_sys::Reflect::get(&js_sys::global(), &"crypto".into())
        .ok()
        .and_then(|c| wasm_bindgen::JsCast::dyn_into::<web_sys::Crypto>(c).ok())
        .is_some_and(|c| c.get_random_values_with_u8_array(&mut b).is_ok());
    if !filled {
        for x in &mut b {
            *x = (js_sys::Math::random() * 256.0) as u8;
        }
    }
    b
}

#[cfg(not(target_arch = "wasm32"))]
fn random() -> [u8; 10] {
    // Hors navigateur (tests) : horloge et compteur, suffisants pour des identifiants.
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default()
        ^ (u128::from(COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) << 64);
    let mut b = [0u8; 10];
    b.copy_from_slice(&n.to_le_bytes()[..10]);
    b
}
