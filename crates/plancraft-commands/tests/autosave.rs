//! Tests de la story S01.7 : sauvegarde automatique, récupération, archives datées.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use plancraft_model::sha256_hex;
use serde_json::{json, Value};

/// Horloge simulée, fichiers et stockage de l'application en mémoire, panne d'écriture
/// du stockage commandée par le test.
#[derive(Default)]
struct SimEnv {
    now: AtomicI64,
    seq: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
    data_broken: AtomicBool,
    data_panics: AtomicBool,
    recovery_broken: AtomicBool,
    /// Récupération présente, lecture refusée.
    recovery_unread: AtomicBool,
    next_unread: AtomicBool,
    rename_refused: AtomicBool,
    /// Fin de la clé dont l'écriture est refusée.
    refused: Mutex<Option<&'static str>>,
}

impl SimEnv {
    fn new() -> Arc<Self> {
        let env = Self::default();
        env.now.store(1_796_651_100_000, Ordering::SeqCst);
        Arc::new(env)
    }
    fn advance(&self, ms: i64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }
    fn data_keys(&self) -> Vec<String> {
        self.data.lock().unwrap().keys().cloned().collect()
    }
    fn file(&self, path: &str) -> Vec<u8> {
        self.files.lock().unwrap()[path].clone()
    }
}

fn broken(key: &str) -> IoError {
    IoError {
        code: "io_error",
        path: key.to_owned(),
        detail: "disque plein".to_owned(),
    }
}

impl Env for SimEnv {
    fn now_millis(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.seq.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: path.to_owned(),
                detail: String::new(),
            })
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        assert!(
            !self.data_panics.load(Ordering::SeqCst),
            "écriture interrompue"
        );
        if self.recovery_broken.load(Ordering::SeqCst) && key.ends_with("recovery.plancraft") {
            return Err(broken(key));
        }
        if self.data_broken.load(Ordering::SeqCst) {
            return Err(broken(key));
        }
        let refused = *self.refused.lock().unwrap();
        if refused.is_some_and(|end| key.ends_with(end)) {
            return Err(broken(key));
        }
        // Arrêt brutal possible entre deux écritures : une récupération sans sa fiche ne serait
        // jamais proposée.
        if let Some(id) = key
            .strip_prefix("projects/")
            .and_then(|k| k.strip_suffix("/recovery.plancraft"))
        {
            let sheet = format!("recoveries/{id}.json");
            assert!(self.data.lock().unwrap().contains_key(&sheet), "{key}");
        }
        self.data
            .lock()
            .unwrap()
            .insert(key.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        if self.recovery_unread.load(Ordering::SeqCst) && key.ends_with("recovery.plancraft") {
            return Err(broken(key));
        }
        if self.next_unread.load(Ordering::SeqCst) && key.ends_with("recovery-next.plancraft") {
            return Err(broken(key));
        }
        let data = self.data.lock().unwrap();
        data.get(key).cloned().ok_or_else(|| IoError {
            code: "file_not_found",
            path: key.to_owned(),
            detail: String::new(),
        })
    }
    fn data_rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        if self.rename_refused.load(Ordering::SeqCst) {
            return Err(broken(from));
        }
        let mut data = self.data.lock().unwrap();
        let bytes = data.remove(from).unwrap();
        data.insert(to.to_owned(), bytes);
        Ok(())
    }
    fn data_list(&self, prefix: &str) -> Result<Vec<(String, u64)>, IoError> {
        let dir = format!("{}/", prefix.trim_end_matches('/'));
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .filter(|(k, _)| k.starts_with(&dir) && !k[dir.len()..].contains('/'))
            .map(|(k, v)| (k.clone(), v.len() as u64))
            .collect())
    }
    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        self.data.lock().unwrap().remove(key);
        Ok(())
    }
}

struct T {
    env: Arc<SimEnv>,
    reg: Registry<Workspace>,
    ws: Workspace,
}

impl T {
    fn new() -> Self {
        let env = SimEnv::new();
        Self {
            reg: registry(),
            ws: Workspace::new(env.clone()),
            env,
        }
    }
    /// Nouvel espace de travail sur le même stockage : redémarrage après un arrêt brutal.
    fn restart(&mut self) {
        self.ws = Workspace::new(self.env.clone());
    }
    fn exec(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    /// Projet enregistré dans `maison.plancraft`, renvoie son document.
    fn saved_project(&mut self) -> String {
        let doc = self.run("project.new", json!({"name": "Maison"}))["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        self.run(
            "project.save",
            json!({"doc": doc, "path": "maison.plancraft"}),
        );
        doc
    }
    /// Une modification annulable : ajout d'une ressource distincte.
    fn modify(&mut self, doc: &str, n: u32) {
        self.run(
            "asset.add",
            json!({"doc": doc, "media_type": "image/svg+xml",
                   "base64": base64_of(&format!("<svg>{n}</svg>"))}),
        );
    }
    fn tick(&mut self) -> Value {
        self.run("autosave.tick", json!({}))
    }
}

fn base64_of(s: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(s)
}

fn recovery_keys(env: &SimEnv) -> Vec<String> {
    env.data_keys()
        .into_iter()
        .filter(|k| k.ends_with("/recovery.plancraft"))
        .collect()
}

#[test]
fn req01_intervalle() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    // Non modifié : rien à écrire, même après l'intervalle.
    t.env.advance(1500);
    assert_eq!(t.tick()["written"], json!([]));
    t.modify(&doc, 1);
    t.env.advance(500);
    assert_eq!(
        t.tick()["written"],
        json!([]),
        "intervalle pas encore écoulé"
    );
    t.env.advance(1000);
    assert_eq!(t.tick()["written"], json!([doc]));
    assert_eq!(recovery_keys(&t.env).len(), 1);
    // Rien de nouveau depuis : pas de réécriture.
    t.env.advance(5000);
    assert_eq!(t.tick()["written"], json!([]));
    assert_eq!(
        t.run("autosave.configure", json!({}))["interval_s"],
        1,
        "réglage gardé"
    );
}

#[test]
fn req01_valeurs_par_defaut() {
    let mut t = T::new();
    let s = t.run("autosave.configure", json!({}));
    assert_eq!(
        s,
        json!({"enabled": true, "interval_s": 120, "keep_archives": 10})
    );
    let e = t
        .exec("autosave.configure", json!({"interval_s": 0}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// L'application écrit sans retenir l'espace de travail : ce qui se passe pendant l'écriture ne
/// perd rien et ne laisse pas de récupération périmée.
#[test]
fn ecriture_hors_de_l_espace_de_travail() {
    use plancraft_commands::autosave::due;
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 10}));
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.advance(10_000);
    // Modifié pendant l'écriture : écrit de nouveau, un intervalle après l'instantané.
    let snapshot = due(&t.ws).remove(0);
    t.env.advance(3_000);
    t.modify(&doc, 2);
    snapshot.write().unwrap();
    snapshot.finish(&mut t.ws);
    assert_eq!(recovery_keys(&t.env).len(), 1);
    assert!(due(&t.ws).is_empty());
    t.env.advance(7_000);
    let snapshot = due(&t.ws).remove(0);
    // Enregistré pendant l'écriture : la récupération ne reste pas.
    t.run(
        "project.save",
        json!({"doc": doc, "path": "maison.plancraft"}),
    );
    snapshot.write().unwrap();
    snapshot.finish(&mut t.ws);
    assert!(recovery_keys(&t.env).is_empty());
    assert!(due(&t.ws).is_empty());
    // Enregistré puis modifié pendant l'écriture : la copie est plus ancienne que le fichier, elle
    // part ; l'intervalle suivant en écrit une à jour.
    t.modify(&doc, 4);
    t.env.advance(10_000);
    let snapshot = due(&t.ws).remove(0);
    t.run(
        "project.save",
        json!({"doc": doc, "path": "maison.plancraft"}),
    );
    t.modify(&doc, 5);
    snapshot.write().unwrap();
    snapshot.finish(&mut t.ws);
    assert!(recovery_keys(&t.env).is_empty());
    t.env.advance(9_999);
    assert!(due(&t.ws).is_empty());
    t.env.advance(1);
    assert_eq!(t.tick()["written"], json!([doc]));
    // Fermé pendant l'écriture : de même.
    t.modify(&doc, 3);
    t.env.advance(10_000);
    let snapshot = due(&t.ws).remove(0);
    t.run("project.close", json!({"doc": doc}));
    snapshot.write().unwrap();
    snapshot.finish(&mut t.ws);
    assert!(recovery_keys(&t.env).is_empty());
}

/// Un geste fait de plusieurs opérations est attendu, sans retenir la sauvegarde pour toujours.
#[test]
fn groupe_ouvert_attendu() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 10}));
    let doc = t.saved_project();
    t.run(
        "history.begin_group",
        json!({"doc": doc, "label": "Déplacer"}),
    );
    t.modify(&doc, 1);
    t.env.advance(11_000);
    assert_eq!(t.tick()["written"], json!([]));
    t.env.advance(9_000);
    assert_eq!(t.tick()["written"], json!([doc]), "groupe jamais fermé");
    t.modify(&doc, 2);
    t.env.advance(11_000);
    assert_eq!(t.tick()["written"], json!([]));
    t.run("history.end_group", json!({"doc": doc}));
    assert_eq!(t.tick()["written"], json!([doc]));
}

/// Une récupération laissée de côté n'est pas perdue quand le projet, rouvert depuis son
/// fichier, est sauvegardé à son tour ; reprise, elle est remplacée.
#[test]
fn recuperation_non_reprise_gardee_en_archive() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.advance(1500);
    t.tick();
    t.restart();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.run("project.open", json!({"path": "maison.plancraft"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    for n in 2..4 {
        t.modify(&doc, n);
        t.env.advance(1500);
        assert_eq!(t.tick()["written"], json!([doc]));
    }
    let archives = |t: &T| {
        t.env
            .data_keys()
            .iter()
            .filter(|k| k.contains("/archives/"))
            .count()
    };
    assert_eq!(archives(&t), 1);
    let id = t.ws.docs[&doc].project.id;
    t.restart();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.run("recovery.open", json!({"project_id": id}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    t.env.advance(1500);
    assert_eq!(t.tick()["written"], json!([doc]));
    assert_eq!(archives(&t), 1);
}

impl T {
    fn keys(&self, part: &str) -> usize {
        let keys = self.env.data_keys();
        keys.iter().filter(|k| k.contains(part)).count()
    }

    fn open(&mut self) -> String {
        let out = self.run("project.open", json!({"path": "maison.plancraft"}));
        out["doc"].as_str().unwrap().to_owned()
    }
    /// Copie la récupération sous le nom qu'elle porte avant de prendre sa place ; rend les deux
    /// clés.
    fn next_copy(&self) -> (String, String) {
        let mut data = self.env.data.lock().unwrap();
        let key = data
            .keys()
            .find(|k| k.ends_with("/recovery.plancraft"))
            .unwrap()
            .clone();
        let next = key.replace("recovery.plancraft", "recovery-next.plancraft");
        let bytes = data[&key].clone();
        data.insert(next.clone(), bytes);
        (key, next)
    }

    /// Récupération d'une session arrêtée net, que la nouvelle session n'a pas reprise.
    fn ignored_recovery(&mut self) {
        self.run("autosave.configure", json!({"interval_s": 1}));
        let doc = self.saved_project();
        self.modify(&doc, 1);
        self.env.advance(1500);
        self.tick();
        self.restart();
        self.run("autosave.configure", json!({"interval_s": 1}));
        assert_eq!(self.keys("recovery.plancraft"), 1);
    }
}

/// Récupération ignorée : fermer le projet sans y toucher la laisse en place.
#[test]
fn recuperation_ignoree_gardee_a_la_fermeture() {
    let mut t = T::new();
    t.ignored_recovery();
    let doc = t.open();
    t.run("project.close", json!({"doc": doc}));
    assert_eq!(t.keys("recovery.plancraft"), 1);
    let doc = t.open();
    t.modify(&doc, 2);
    t.run("project.close", json!({"doc": doc}));
    assert_eq!(t.keys("recovery.plancraft"), 1, "modifié puis refusé");
}

/// Enregistrer avant le premier intervalle range la récupération ignorée dans les archives.
#[test]
fn recuperation_ignoree_archivee_a_l_enregistrement() {
    let mut t = T::new();
    t.ignored_recovery();
    let id = t.run("recovery.list", json!({}))["items"][0]["project_id"].clone();
    let key = format!("projects/{}/recovery.plancraft", id.as_str().unwrap());
    let bytes = t.env.data.lock().unwrap()[&key].clone();
    let doc = t.open();
    t.modify(&doc, 2);
    t.run("project.save", json!({"doc": doc}));
    assert_eq!(t.keys("recovery.plancraft"), 0);
    let data = t.env.data.lock().unwrap();
    let kept = |(k, b): (&String, &Vec<u8>)| k.contains("/archives/") && *b == bytes;
    assert!(data.iter().any(kept), "travail ignoré gardé en archive");
}

/// Deux documents du même projet : fermer ou enregistrer l'un garde la récupération de l'autre.
#[test]
fn recuperation_d_un_autre_document_du_meme_projet() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let first = t.saved_project();
    t.modify(&first, 1);
    t.env.advance(1500);
    assert_eq!(t.tick()["written"], json!([first]));
    let second = t.open();
    t.run("project.save", json!({"doc": second}));
    assert_eq!(t.keys("recovery.plancraft"), 1, "autre enregistré");
    t.run("project.close", json!({"doc": second}));
    assert_eq!(t.keys("recovery.plancraft"), 1, "autre fermé");
    t.run("project.close", json!({"doc": first}));
    assert_eq!(t.keys("recovery.plancraft"), 0, "le dernier fermé");
}

/// Fermé pendant l'écriture : l'instantané est retiré, la récupération ignorée qu'il a
/// remplacée reste en archive.
#[test]
fn ferme_pendant_l_ecriture_garde_la_recuperation_ignoree() {
    let mut t = T::new();
    t.ignored_recovery();
    let doc = t.open();
    t.modify(&doc, 2);
    t.env.advance(1500);
    let snapshot = plancraft_commands::autosave::due(&t.ws).remove(0);
    snapshot.write().unwrap();
    t.run("project.close", json!({"doc": doc}));
    snapshot.finish(&mut t.ws);
    assert_eq!(t.keys("recovery.plancraft"), 0);
    assert_eq!(t.keys("/archives/"), 1);
}

/// Archive acceptée mais récupération refusée : une seule copie, quel que soit le nombre
/// d'essais.
#[test]
fn ecriture_refusee_une_seule_archive() {
    let mut t = T::new();
    t.ignored_recovery();
    let doc = t.open();
    t.modify(&doc, 2);
    t.env.recovery_broken.store(true, Ordering::SeqCst);
    for _ in 0..20 {
        t.env.advance(1500);
        assert_eq!(t.tick()["written"], json!([]));
    }
    assert_eq!(t.keys("/archives/"), 1);
}

impl T {
    fn entry(&self, part: &str) -> Option<Vec<u8>> {
        let data = self.env.data.lock().unwrap();
        let found = data.iter().find(|(k, _)| k.contains(part));
        found.map(|(_, b)| b.clone())
    }

    fn archived(&self, bytes: &[u8]) -> bool {
        let data = self.env.data.lock().unwrap();
        data.iter()
            .any(|(k, b)| k.contains("/archives/") && b == bytes)
    }
}

/// Récupération ignorée illisible pour toujours : déplacée telle quelle dans les archives, elle
/// n'arrête ni la sauvegarde automatique ni l'enregistrement.
#[test]
fn recuperation_ignoree_illisible_pour_toujours() {
    let mut t = T::new();
    t.ignored_recovery();
    t.env.recovery_unread.store(true, Ordering::SeqCst);
    let before = t.entry("/recovery.plancraft").unwrap();
    let doc = t.open();
    for n in 2..5 {
        t.modify(&doc, n);
        t.env.advance(1500);
        assert_eq!(t.tick()["written"], json!([doc]));
    }
    assert!(t.archived(&before));
    assert_eq!(t.keys("/archives/"), 1);
    assert_eq!(t.keys("recovery.plancraft"), 1);

    // Même chose en enregistrant avant le premier intervalle.
    let mut t = T::new();
    t.ignored_recovery();
    t.env.recovery_unread.store(true, Ordering::SeqCst);
    let before = t.entry("/recovery.plancraft").unwrap();
    let doc = t.open();
    t.modify(&doc, 2);
    t.run("project.save", json!({"doc": doc}));
    assert!(t.archived(&before));
    assert_eq!(t.keys("recovery.plancraft"), 0);
    assert_eq!(t.keys("recoveries/"), 0);
}

/// Ni lue ni déplacée : la récupération et sa fiche restent en place, l'échec est signalé, et
/// l'essai suivant range l'ancienne puis écrit la nouvelle.
#[test]
fn recuperation_ignoree_refusee_un_moment() {
    let mut t = T::new();
    t.ignored_recovery();
    let place = |t: &T| (t.entry("/recovery.plancraft"), t.entry("recoveries/"));
    let before = place(&t);
    let refuse = |t: &T, on: bool| {
        t.env.recovery_unread.store(on, Ordering::SeqCst);
        t.env.rename_refused.store(on, Ordering::SeqCst);
    };
    let doc = t.open();
    t.modify(&doc, 2);
    t.env.advance(1500);
    refuse(&t, true);
    let out = t.tick();
    assert_eq!(out["written"], json!([]));
    assert_eq!(out["warnings"][0]["code"], "autosave_failed");
    assert_eq!(place(&t), before);
    t.run("project.save", json!({"doc": doc}));
    assert_eq!(place(&t), before);
    let ignored = before.0.unwrap();
    assert!(!t.archived(&ignored));
    refuse(&t, false);
    t.modify(&doc, 3);
    t.env.advance(1500);
    assert_eq!(t.tick()["written"], json!([doc]));
    assert!(t.archived(&ignored));
}

/// L'ancienne est illisible et la nouvelle ne s'écrit pas, ou pas sa fiche : l'ancienne reste ou
/// revient à sa place, il y a toujours une récupération à proposer.
#[test]
fn illisible_puis_ecriture_refusee() {
    for refused in ["recovery-next.plancraft", ".json"] {
        let mut t = T::new();
        t.ignored_recovery();
        let before = t.entry("/recovery.plancraft");
        let doc = t.open();
        t.env.recovery_unread.store(true, Ordering::SeqCst);
        *t.env.refused.lock().unwrap() = Some(refused);
        t.modify(&doc, 2);
        t.env.advance(1500);
        assert_eq!(t.tick()["warnings"][0]["code"], "autosave_failed");
        assert_eq!(t.entry("/recovery.plancraft"), before, "{refused}");
        assert_eq!(t.keys("/archives/"), 0, "{refused}");
        assert_eq!(t.keys("recovery-next"), 0, "{refused}");
        *t.env.refused.lock().unwrap() = None;
        assert_eq!(t.tick()["written"], json!([doc]));
        assert!(t.archived(&before.unwrap()));
        assert_eq!(t.keys("recovery-next"), 0);
    }
}

/// Arrêt brutal pendant le remplacement d'une récupération illisible, l'ancienne déjà partie : la
/// nouvelle, prête, est proposée et reprise, puis elle disparaît comme une autre.
#[test]
fn arret_brutal_apres_le_deplacement() {
    let mut t = T::new();
    t.ignored_recovery();
    let (key, next) = t.next_copy();
    let bytes = t.env.data.lock().unwrap().remove(&key).unwrap();
    let items = t.run("recovery.list", json!({}))["items"].clone();
    assert_eq!(items.as_array().unwrap().len(), 1);
    assert_eq!(items[0]["newer_than_file"], true);
    let out = t.run(
        "recovery.open",
        json!({"project_id": items[0]["project_id"]}),
    );
    let doc = out["doc"].as_str().unwrap().to_owned();
    t.run("project.save", json!({"doc": doc}));
    assert_eq!(t.keys("recovery.plancraft") + t.keys("recovery-next"), 0);
    assert_eq!(t.run("recovery.list", json!({}))["items"], json!([]));
    // Pas reprise : gardée dans les archives dès que le projet est modifié de nouveau.
    t.modify(&doc, 5);
    t.env.advance(1500);
    t.tick();
    t.restart();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let mut data = t.env.data.lock().unwrap();
    data.remove(&key);
    data.insert(next, bytes.clone());
    drop(data);
    let doc = t.open();
    t.modify(&doc, 6);
    t.env.advance(1500);
    assert_eq!(t.tick()["written"], json!([doc]));
    assert!(t.archived(&bytes));
    assert_eq!(t.keys("recovery-next"), 0);
}

/// Arrêt brutal avant le déplacement : l'illisible et la nouvelle sont gardées toutes les deux.
#[test]
fn arret_brutal_avant_le_deplacement() {
    let mut t = T::new();
    t.ignored_recovery();
    let (key, next) = t.next_copy();
    let ready = b"nouvelle".to_vec();
    t.env.data.lock().unwrap().insert(next, ready.clone());
    let old = t.env.data.lock().unwrap()[&key].clone();
    t.env.recovery_unread.store(true, Ordering::SeqCst);
    let doc = t.open();
    t.modify(&doc, 2);
    t.env.advance(1500);
    assert_eq!(t.tick()["written"], json!([doc]));
    assert!(t.archived(&old) && t.archived(&ready));
    assert_eq!(t.keys("recovery-next"), 0);
}

/// Récupération interrompue, illisible pour toujours : mise de côté sans être lue, que l'ancienne
/// soit lisible, illisible ou partie. Les sauvegardes et l'abandon continuent.
#[test]
fn recovery_next_illisible_pour_toujours() {
    for old in ["lisible", "illisible", "partie"] {
        let mut t = T::new();
        t.ignored_recovery();
        let (key, next) = t.next_copy();
        let ready = b"abimee".to_vec();
        t.env.data.lock().unwrap().insert(next, ready.clone());
        t.env.next_unread.store(true, Ordering::SeqCst);
        let ignored = t.entry("/recovery.plancraft").unwrap();
        match old {
            "illisible" => t.env.recovery_unread.store(true, Ordering::SeqCst),
            "partie" => drop(t.env.data.lock().unwrap().remove(&key)),
            _ => {}
        }
        let doc = t.open();
        for n in 2..4 {
            t.modify(&doc, n);
            t.env.advance(1500);
            assert_eq!(t.tick()["written"], json!([doc]), "{old}");
        }
        assert!(t.archived(&ready), "{old}");
        assert!(old == "partie" || t.archived(&ignored), "{old}");
        assert_eq!(t.keys("recovery-next"), 0, "{old}");
        t.run("project.save", json!({"doc": doc}));
        assert!(t.archived(&ready), "{old}");
    }
}

/// La limite du nombre d'archives n'efface jamais une récupération mise de côté, et celle-ci ne
/// prend la place d'aucune version du fichier.
#[test]
fn recuperation_mise_de_cote_hors_limite() {
    let mut t = T::new();
    t.ignored_recovery();
    let ignored = t.entry("/recovery.plancraft").unwrap();
    let doc = t.open();
    for n in 2..15 {
        t.modify(&doc, n);
        t.env.advance(1500);
        t.run("project.save", json!({ "doc": doc }));
    }
    assert!(t.archived(&ignored));
    let list = t.run("archive.list", json!({ "doc": doc }))["archives"].clone();
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 11);
    let kept = list.last().unwrap();
    assert!(kept["archive_id"].as_str().unwrap().ends_with("-kept"));
    let input = json!({"doc": doc, "archive_id": kept["archive_id"]});
    t.run("archive.restore", input);
}

/// Lecture refusée : `archive.restore` ne la donne pas pour absente.
#[test]
fn restauration_refusee_n_est_pas_une_absence() {
    let mut t = T::new();
    t.ignored_recovery();
    let doc = t.open();
    let input = json!({"doc": doc, "archive_id": "recovery"});
    t.env.recovery_unread.store(true, Ordering::SeqCst);
    let e = t.exec("archive.restore", input.clone()).unwrap_err();
    assert_eq!(e.code, "io_error");
    t.env.recovery_unread.store(false, Ordering::SeqCst);
    t.run("archive.restore", input);
}

/// Horloge reculée d'une heure : la sauvegarde continue.
#[test]
fn horloge_reculee() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.advance(-3_600_000);
    assert_eq!(t.tick()["written"], json!([doc]));
}

/// Écriture interrompue par une panique : un avertissement, puis l'essai suivant réussit.
#[test]
fn panique_pendant_l_ecriture() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.advance(1500);
    let snapshot = plancraft_commands::autosave::due(&t.ws).remove(0);
    t.env.data_panics.store(true, Ordering::SeqCst);
    assert_eq!(snapshot.write().unwrap_err().code, "autosave_failed");
    t.env.data_panics.store(false, Ordering::SeqCst);
    assert_eq!(t.tick()["written"], json!([doc]));
}

#[test]
fn req02_fichier_du_projet_inchange() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    let before = sha256_hex(&t.env.file("maison.plancraft"));
    t.modify(&doc, 1);
    t.env.advance(1500);
    assert_eq!(t.tick()["written"], json!([doc]));
    assert_eq!(sha256_hex(&t.env.file("maison.plancraft")), before);
}

#[test]
fn req03_req04_recuperation_apres_arret_brutal() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    for n in 0..10 {
        t.modify(&doc, n);
    }
    t.env.advance(1500);
    t.tick();
    // Arrêt brutal : l'espace de travail disparaît sans fermeture.
    t.restart();
    let out = t.run("project.open", json!({"path": "maison.plancraft"}));
    let opened = out["doc"].as_str().unwrap().to_owned();
    let warning = &out["warnings"][0];
    assert_eq!(warning["code"], "recovery_available");
    assert_eq!(warning["params"]["archive_id"], "recovery");
    assert_eq!(
        t.ws.docs[&opened].project.assets.len(),
        0,
        "fichier tel qu'enregistré"
    );
    let restored = t.run(
        "archive.restore",
        json!({"doc": opened, "archive_id": "recovery"}),
    )["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(t.ws.docs[&restored].project.assets.len(), 10);
    let list = t.run("history.list", json!({ "doc": restored }));
    assert_eq!(list["total"], 10, "les 10 opérations sont récupérées");
    assert_eq!(
        t.ws.docs[&restored].path.as_deref(),
        Some("maison.plancraft"),
        "la récupération reprend le même fichier"
    );
    // On peut encore annuler les opérations récupérées.
    t.run("history.undo", json!({ "doc": restored }));
    assert_eq!(t.ws.docs[&restored].project.assets.len(), 9);
}

#[test]
fn recuperation_absente_apres_enregistrement_ou_fermeture() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.advance(1500);
    t.tick();
    t.run("project.save", json!({ "doc": doc }));
    assert!(
        recovery_keys(&t.env).is_empty(),
        "enregistré : récupération retirée"
    );
    t.modify(&doc, 2);
    t.env.advance(1500);
    t.tick();
    t.run("project.close", json!({ "doc": doc }));
    assert!(
        recovery_keys(&t.env).is_empty(),
        "fermé : récupération retirée"
    );
    let out = t.run("project.open", json!({"path": "maison.plancraft"}));
    assert_eq!(out["warnings"], json!([]));
}

#[test]
fn req05_archive_datee() {
    let mut t = T::new();
    let doc = t.saved_project();
    let first = t.env.file("maison.plancraft");
    t.modify(&doc, 1);
    t.env.advance(60_000);
    t.run("project.save", json!({ "doc": doc }));
    let list = t.run("archive.list", json!({ "doc": doc }))["archives"].clone();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["bytes"], first.len());
    let restored = t.run(
        "archive.restore",
        json!({"doc": doc, "archive_id": list[0]["archive_id"]}),
    )["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(t.ws.docs[&restored].project.assets.is_empty());
}

#[test]
fn req06_retention() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"keep_archives": 3}));
    let doc = t.saved_project();
    for n in 0..5 {
        t.modify(&doc, n);
        t.env.advance(1000);
        t.run("project.save", json!({ "doc": doc }));
    }
    let list = t.run("archive.list", json!({ "doc": doc }))["archives"].clone();
    let ats: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["at"].as_str().unwrap())
        .collect();
    assert_eq!(
        ats,
        [
            "2026-12-07T13:45:05Z",
            "2026-12-07T13:45:04Z",
            "2026-12-07T13:45:03Z"
        ],
        "les 3 plus récentes, de la plus récente à la plus ancienne"
    );
    // Aucune archive gardée si la limite est 0.
    t.run("autosave.configure", json!({"keep_archives": 0}));
    t.modify(&doc, 99);
    t.run("project.save", json!({ "doc": doc }));
    assert_eq!(
        t.run("archive.list", json!({ "doc": doc }))["archives"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn req07_liste() {
    let mut t = T::new();
    let doc = t.saved_project();
    assert_eq!(
        t.run("archive.list", json!({ "doc": doc }))["archives"],
        json!([])
    );
    t.modify(&doc, 1);
    t.run("project.save", json!({ "doc": doc }));
    let a = &t.run("archive.list", json!({ "doc": doc }))["archives"][0];
    assert_eq!(a["at"], "2026-12-07T13:45:00Z");
    assert!(a["bytes"].as_u64().unwrap() > 0);
    assert!(a["archive_id"].is_string());
}

#[test]
fn req08_restauration_sans_toucher_le_projet() {
    let mut t = T::new();
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.advance(1000);
    t.run("project.save", json!({ "doc": doc }));
    let before = t.ws.docs[&doc].clone();
    let id = t.run("archive.list", json!({ "doc": doc }))["archives"][0]["archive_id"].clone();
    let restored = t.run("archive.restore", json!({"doc": doc, "archive_id": id}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(restored, doc);
    assert_eq!(t.ws.docs[&doc], before, "projet courant inchangé");
    assert_eq!(
        t.ws.docs[&restored].path, None,
        "archive ouverte sans fichier"
    );
    for bad in ["000000000000000", "../../secret", "recovery"] {
        let e = t
            .exec("archive.restore", json!({"doc": doc, "archive_id": bad}))
            .unwrap_err();
        assert_eq!(e.code, "archive_not_found", "{bad}");
    }
}

#[test]
fn archive_endommagee() {
    let mut t = T::new();
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.run("project.save", json!({ "doc": doc }));
    let id = t.run("archive.list", json!({ "doc": doc }))["archives"][0]["archive_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let key = t
        .env
        .data_keys()
        .into_iter()
        .find(|k| k.contains(&id))
        .unwrap();
    t.env
        .data
        .lock()
        .unwrap()
        .insert(key, b"pas un zip".to_vec());
    let e = t
        .exec("archive.restore", json!({"doc": doc, "archive_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "file_corrupted");
}

#[test]
fn req09_desactivation() {
    let mut t = T::new();
    t.run(
        "autosave.configure",
        json!({"enabled": false, "interval_s": 1}),
    );
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.advance(5000);
    assert_eq!(t.tick()["written"], json!([]));
    assert!(recovery_keys(&t.env).is_empty());
}

#[test]
fn req10_ecriture_impossible() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.data_broken.store(true, Ordering::SeqCst);
    t.env.advance(1500);
    let out = t.tick();
    assert_eq!(out["written"], json!([]));
    assert_eq!(out["warnings"][0]["code"], "autosave_failed");
    assert_eq!(out["warnings"][0]["params"]["doc"], doc.as_str());
    // Le travail continue : modification, annulation et enregistrement passent.
    t.modify(&doc, 2);
    t.run("history.undo", json!({ "doc": doc }));
    let saved = t.run("project.save", json!({ "doc": doc }));
    assert_eq!(saved["warnings"][0]["code"], "archive_failed");
    // Stockage revenu : la récupération est réécrite au tick suivant.
    t.env.data_broken.store(false, Ordering::SeqCst);
    t.modify(&doc, 3);
    t.env.advance(1500);
    assert_eq!(t.tick()["written"], json!([doc]));
}

#[test]
fn hote_sans_stockage() {
    /// Hôte qui ne fournit pas de stockage (valeurs par défaut d'`Env`).
    struct Bare(AtomicU64);
    impl Env for Bare {
        fn now_millis(&self) -> i64 {
            1_796_651_100_000 + 10_000 * self.0.fetch_add(1, Ordering::SeqCst) as i64
        }
        fn random_bytes(&self) -> [u8; 10] {
            [self.0.load(Ordering::SeqCst) as u8; 10]
        }
    }
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(Bare(AtomicU64::new(0))));
    reg.execute("autosave.configure", json!({"interval_s": 1}), &mut ws)
        .unwrap();
    let doc = reg
        .execute("project.new", json!({"name": "x"}), &mut ws)
        .unwrap()
        .output["doc"]
        .clone();
    reg.execute(
        "asset.add",
        json!({"doc": doc, "media_type": "image/svg+xml", "base64": base64_of("<svg/>")}),
        &mut ws,
    )
    .unwrap();
    let out = reg
        .execute("autosave.tick", json!({}), &mut ws)
        .unwrap()
        .output;
    assert_eq!(out["warnings"][0]["code"], "autosave_failed");
    let list = reg
        .execute("archive.list", json!({ "doc": doc }), &mut ws)
        .unwrap()
        .output;
    assert_eq!(list["archives"], json!([]));
}

/// Coupure répétée pendant l'écriture de la récupération (écriture sûre de S01.2) : le fichier
/// de récupération est toujours lisible, ancien ou nouveau, jamais à moitié écrit.
#[test]
fn coupures_repetees_sans_fichier_corrompu() {
    use plancraft_commands::fs::write_atomic_with;
    let dir = std::env::temp_dir().join(format!("plancraft-s017-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let env = Arc::new(plancraft_commands::SystemEnv::with_data_dir(&dir));
    let reg = registry();
    let mut ws = Workspace::new(env.clone());
    reg.execute("autosave.configure", json!({"interval_s": 1}), &mut ws)
        .unwrap();
    let doc = reg
        .execute("project.new", json!({"name": "Coupures"}), &mut ws)
        .unwrap()
        .output["doc"]
        .clone();
    let pid = ws.docs[doc.as_str().unwrap()].project.id;
    let target = dir.join(format!("projects/{pid}/recovery.plancraft"));
    let mut last_good: Option<Vec<u8>> = None;
    for n in 0..100u32 {
        reg.execute(
            "asset.add",
            json!({"doc": doc, "media_type": "image/svg+xml", "base64": base64_of(&format!("<svg>{n}</svg>"))}),
            &mut ws,
        )
        .unwrap();
        let d = &ws.docs[doc.as_str().unwrap()];
        let extra = d
            .history
            .to_files(&d.project, &d.assets, env.as_ref())
            .unwrap();
        let bytes = plancraft_model::write_archive(&d.project, &d.assets, &extra, "t", ws.now());
        if n % 2 == 0 {
            // Coupure juste avant le renommage : l'ancienne version reste.
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            let r = write_atomic_with(&target, &bytes, |_| Err(std::io::Error::other("coupure")));
            assert!(r.is_err());
        } else {
            env.data_write(&format!("projects/{pid}/recovery.plancraft"), &bytes)
                .unwrap();
            last_good = Some(bytes);
        }
        if target.exists() {
            let on_disk = std::fs::read(&target).unwrap();
            plancraft_model::read_archive(&on_disk).expect("récupération lisible");
            assert_eq!(Some(&on_disk), last_good.as_ref());
        }
    }
    let names: Vec<String> = std::fs::read_dir(target.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        ["recovery.plancraft"],
        "aucun fichier temporaire laissé"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stockage_systeme_liste_et_supprime() {
    let dir = std::env::temp_dir().join(format!("plancraft-s017-data-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let env = plancraft_commands::SystemEnv::with_data_dir(&dir);
    assert_eq!(env.data_list("projects/x").unwrap(), vec![]);
    env.data_write("projects/x/a.plancraft", b"abc").unwrap();
    env.data_write("projects/x/b.plancraft", b"de").unwrap();
    assert_eq!(
        env.data_list("projects/x").unwrap(),
        vec![
            ("projects/x/a.plancraft".to_owned(), 3),
            ("projects/x/b.plancraft".to_owned(), 2)
        ]
    );
    env.data_delete("projects/x/a.plancraft").unwrap();
    env.data_delete("projects/x/absent").unwrap();
    assert_eq!(env.data_read("projects/x/b.plancraft").unwrap(), b"de");
    // Lecture impossible (ici, un dossier à la place du fichier) : déplacé sans être lu.
    std::fs::create_dir_all(dir.join("projects/x/recovery.plancraft")).unwrap();
    let e = env.data_read("projects/x/recovery.plancraft").unwrap_err();
    assert_eq!(e.code, "io_error");
    let moved = "projects/x/archives/1.plancraft";
    env.data_rename("projects/x/recovery.plancraft", moved)
        .unwrap();
    let e = env.data_read("projects/x/recovery.plancraft").unwrap_err();
    assert_eq!(e.code, "file_not_found");
    assert!(dir.join(moved).is_dir());
    for bad in ["../evasion", "/abs", "a/../b", "c:\\x"] {
        assert!(env.data_write(bad, b"x").is_err(), "{bad}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Un programme de plus sur le même stockage, sauvegarde automatique à une seconde.
struct Program {
    reg: Registry<Workspace>,
    ws: Workspace,
}

impl Program {
    fn new(data: &std::path::Path) -> Self {
        let env = Arc::new(plancraft_commands::SystemEnv::with_data_dir(data));
        let mut p = Self {
            reg: registry(),
            ws: Workspace::new(env),
        };
        p.run("autosave.configure", json!({"interval_s": 1}));
        p
    }
    fn exec(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        let out = self.reg.execute(name, input, &mut self.ws);
        out.map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    /// Ouvre `path`, y ajoute une ressource et écrit la récupération.
    fn work(&mut self, path: &std::path::Path, n: u32) -> Value {
        let doc = self.run("project.open", json!({ "path": path }))["doc"].clone();
        self.change(&doc, n);
        doc
    }
    fn change(&mut self, doc: &Value, n: u32) {
        let base64 = base64_of(&format!("<svg>{n}</svg>"));
        let input = json!({"doc": doc, "media_type": "image/svg+xml", "base64": base64});
        self.run("asset.add", input);
        let d = self.ws.docs.get_mut(doc.as_str().unwrap()).unwrap();
        d.save_state.dirty_since_ms -= 5000;
        assert_eq!(
            self.run("autosave.tick", json!({}))["written"],
            json!([doc])
        );
    }
    fn items(&mut self) -> Vec<Value> {
        let out = self.run("recovery.list", json!({}));
        out["items"].as_array().unwrap().clone()
    }
}

/// Le même projet ouvert dans deux programmes : chacun a sa récupération, et enregistrer, fermer ou
/// abandonner d'un côté ne touche pas à celle de l'autre (#777).
#[test]
fn deux_programmes_sur_le_meme_projet() {
    let dir = std::env::temp_dir().join(format!("plancraft-deux-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (data, file) = (dir.join("data"), dir.join("maison.plancraft"));
    let mut one = Program::new(&data);
    let new = one.run("project.new", json!({"name": "Maison"}))["doc"].clone();
    one.run("project.save", json!({"doc": new, "path": file}));
    one.run("project.close", json!({ "doc": new }));

    one.work(&file, 1);
    let mut two = Program::new(&data);
    let items = two.items();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["in_use"], true);
    let id = items[0]["project_id"].clone();
    for name in ["recovery.open", "recovery.discard"] {
        let e = two.exec(name, json!({ "project_id": id })).unwrap_err();
        assert_eq!(e.code, "recovery_in_use", "{name}");
    }
    // Le travail en cours de l'autre programme n'est pas annoncé comme à reprendre.
    let out = two.run("project.open", json!({ "path": file }));
    assert_eq!(out["warnings"], json!([]));
    let doc = out["doc"].clone();
    let input = json!({"doc": doc, "archive_id": "recovery"});
    let e = two.exec("archive.restore", input).unwrap_err();
    assert_eq!(e.code, "recovery_in_use");
    two.change(&doc, 2);
    let slots = |p: &mut Program| -> Vec<Value> {
        let mut slots: Vec<Value> = p.items().iter().map(|i| i["slot"].clone()).collect();
        slots.sort_by_key(|s| s.as_u64());
        slots
    };
    assert_eq!(slots(&mut one), [json!(1), json!(2)]);
    std::thread::sleep(std::time::Duration::from_millis(5));
    two.run("project.save", json!({ "doc": doc }));
    assert_eq!(slots(&mut two), [json!(1)], "enregistré d'un côté");
    two.change(&doc, 3);
    two.run("project.close", json!({ "doc": doc }));
    assert_eq!(slots(&mut two), [json!(1)], "fermé d'un côté");

    // Arrêt brutal du premier : sa récupération, plus ancienne que le fichier, a un travail que
    // celui-ci n'a pas.
    drop(one);
    let items = two.items();
    assert_eq!(items[0]["in_use"], Value::Null);
    assert_eq!(items[0]["newer_than_file"], false);
    assert_eq!(items[0]["missing_from_file"], true);
    let back = two.run("recovery.open", json!({"project_id": id, "slot": 1}));
    assert!(back["doc"].is_string());
    drop(two);
    // Reprise puis enregistrée : le fichier contient tout, une copie restée ne se propose plus.
    let kept = data.join(format!(
        "projects/{}/recovery.plancraft",
        id.as_str().unwrap()
    ));
    let sheet = data.join(format!("recoveries/{}.json", id.as_str().unwrap()));
    let copy = (
        std::fs::read(&kept).unwrap(),
        std::fs::read(&sheet).unwrap(),
    );
    let mut three = Program::new(&data);
    let doc = three.run("recovery.open", json!({ "project_id": id }))["doc"].clone();
    three.run("project.save", json!({ "doc": doc }));
    assert!(!kept.exists() && !sheet.exists());
    std::fs::write(&kept, copy.0).unwrap();
    std::fs::write(&sheet, copy.1).unwrap();
    let items = three.items();
    assert_eq!(items[0]["newer_than_file"], false);
    assert_eq!(items[0]["missing_from_file"], Value::Null);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Deux documents du même projet dans un programme : fermer l'un laisse la récupération de l'autre,
/// et enregistrer l'un ne fait pas oublier le travail de l'autre (#777).
#[test]
fn deux_documents_deux_recuperations() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let first = t.saved_project();
    let second = t.open();
    t.modify(&first, 1);
    t.modify(&second, 2);
    t.env.advance(1500);
    let written = t.tick()["written"].as_array().unwrap().len();
    assert_eq!((written, t.keys("/recovery")), (2, 2));
    t.env.advance(1500);
    t.run("project.save", json!({ "doc": second }));
    assert_eq!((t.keys("/recovery"), t.keys("/archives/")), (1, 1));
    t.run("project.close", json!({ "doc": second }));
    assert_eq!(t.keys("/recovery"), 1);
    t.restart();
    let items = t.run("recovery.list", json!({}))["items"].clone();
    assert_eq!(items.as_array().unwrap().len(), 1);
    assert_eq!(items[0]["missing_from_file"], true);
    let doc = t.run(
        "recovery.open",
        json!({"project_id": items[0]["project_id"], "slot": items[0]["slot"]}),
    );
    t.run("project.close", json!({ "doc": doc["doc"] }));
    assert_eq!(t.keys("/recovery") + t.keys("recoveries/"), 0);
}

/// Fichier temporaire d'une écriture coupée net : effacé à la suivante, sauf s'il est récent.
#[test]
fn fichiers_temporaires_anciens_effaces() {
    let dir = std::env::temp_dir().join(format!("plancraft-tmp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let env = plancraft_commands::SystemEnv::with_data_dir(&dir);
    let project = dir.join("projects/x");
    std::fs::create_dir_all(&project).unwrap();
    let temp = |name: &str, hours: u64| {
        let path = project.join(name);
        let file = std::fs::File::create(&path).unwrap();
        let age = std::time::Duration::from_secs(hours * 3600);
        file.set_modified(std::time::SystemTime::now() - age)
            .unwrap();
        path
    };
    let old = temp(".recovery.plancraft.12-0.tmp", 2);
    let recent = temp(".recovery.plancraft.13-0.tmp", 0);
    let other = temp(".notes.tmp", 2);
    env.data_write("projects/x/recovery.plancraft", b"abc")
        .unwrap();
    assert!(!old.exists());
    assert!(recent.exists() && other.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dossier vide pour un essai avec de vrais fichiers.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("plancraft-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Projet jamais enregistré, puis arrêt brutal ; rend son identifiant.
fn never_saved(data: &std::path::Path) -> Value {
    let mut p = Program::new(data);
    let doc = p.run("project.new", json!({"name": "Maison"}))["doc"].clone();
    p.change(&doc, 1);
    p.items()[0]["project_id"].clone()
}

/// Une récupération reprise puis fermée sans enregistrer est mise de côté, par `recovery.open` comme
/// par `archive.restore`, qui la refuse sans document : le seul exemplaire du travail ne s'efface pas.
#[test]
fn reprise_fermee_sans_enregistrer_mise_de_cote() {
    let dir = scratch("reprise");
    let data = dir.join("data");
    let id = never_saved(&data);
    let mut p = Program::new(&data);
    for archive_id in ["recovery", "recovery-2"] {
        let input = json!({"project_id": id, "archive_id": archive_id});
        let e = p.exec("archive.restore", input).unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("invalid_input", "/archive_id")
        );
    }
    assert_eq!(p.items().len(), 1, "récupération et fiche intactes");
    let doc = p.run("recovery.open", json!({ "project_id": id }))["doc"].clone();
    p.change(&doc, 2);
    p.run("project.close", json!({ "doc": doc }));
    assert_eq!(p.items().len(), 0);
    let kept = p.run("archive.kept", json!({}))["items"].clone();
    assert_eq!(kept.as_array().unwrap().len(), 1);
    let input = json!({"project_id": id, "archive_id": kept[0]["archive_id"]});
    let doc = p.run("archive.restore", input)["doc"].clone();
    assert_eq!(p.ws.docs[doc.as_str().unwrap()].project.assets.len(), 2);

    // Par un document du même projet, puis fermée ; enregistrée, elle ne laisse rien.
    let file = dir.join("maison.plancraft");
    p.run("project.save", json!({"doc": doc, "path": file}));
    p.run("project.close", json!({ "doc": doc }));
    for (n, saved) in [(3, false), (4, true)] {
        Program::new(&data).work(&file, n);
        let source = p.run("project.open", json!({ "path": file }))["doc"].clone();
        let input = json!({"doc": source, "archive_id": "recovery"});
        let doc = p.run("archive.restore", input)["doc"].clone();
        if saved {
            p.run("project.save", json!({ "doc": doc }));
        }
        p.run("project.close", json!({ "doc": doc }));
        p.run("project.close", json!({ "doc": source }));
        assert_eq!(p.items().len(), 0);
        let kept = p.run("archive.kept", json!({}))["items"].clone();
        assert_eq!(kept.as_array().unwrap().len(), 2, "enregistrée : {saved}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Récupération d'un projet jamais enregistré dont la fiche manque : listée, reprise, et le fichier
/// inconnu est dit.
#[test]
fn recuperation_sans_fiche_listee() {
    let dir = scratch("sans-fiche");
    let data = dir.join("data");
    let id = never_saved(&data);
    std::fs::remove_dir_all(data.join("recoveries")).unwrap();
    let mut p = Program::new(&data);
    let items = p.items();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["name"], "Maison");
    assert_eq!(items[0]["newer_than_file"], true);
    let out = p.run("recovery.open", json!({ "project_id": id }));
    assert_eq!(out["warnings"][0]["code"], "save_path_unknown");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Stockage sans réservation : deux programmes ouverts en même temps n'écrivent pas au même endroit,
/// et reprendre la récupération de l'un ne l'empêche pas d'écrire la suivante.
#[test]
fn stockage_sans_reservation() {
    let dir = scratch("sans-verrou");
    let (data, file) = (dir.join("data"), dir.join("maison.plancraft"));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("locks"), "").unwrap();
    let mut one = Program::new(&data);
    let new = one.run("project.new", json!({"name": "Maison"}))["doc"].clone();
    one.run("project.save", json!({"doc": new, "path": file}));
    one.run("project.close", json!({ "doc": new }));
    let first = one.work(&file, 1);
    let mut two = Program::new(&data);
    let second = two.work(&file, 2);
    let items = two.items();
    assert_eq!(items.len(), 2, "chacun la sienne");
    assert_ne!(items[0]["slot"], items[1]["slot"]);
    // Enregistrer d'un côté laisse celle de l'autre.
    two.run("project.save", json!({ "doc": second }));
    let items = two.items();
    assert_eq!(items.len(), 1);
    let (id, slot) = (items[0]["project_id"].clone(), items[0]["slot"].clone());
    let input = json!({"project_id": id, "slot": slot});
    let back = two.run("recovery.open", input)["doc"].clone();
    two.change(&back, 3);
    one.change(&first, 4);
    assert_eq!(two.items().len(), 2);
    two.run("project.save", json!({ "doc": back }));
    let items = two.items();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["slot"], slot);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Récupération plus ancienne que le fichier, avec un travail qu'il n'a pas : dite à l'ouverture.
#[test]
fn recuperation_plus_ancienne_annoncee_a_l_ouverture() {
    let mut t = T::new();
    t.run("autosave.configure", json!({"interval_s": 1}));
    let first = t.saved_project();
    let second = t.open();
    t.modify(&first, 1);
    t.modify(&second, 2);
    t.env.advance(1500);
    t.tick();
    t.env.advance(1500);
    t.run("project.save", json!({ "doc": second }));
    t.restart();
    let out = t.run("project.open", json!({"path": "maison.plancraft"}));
    assert_eq!(out["warnings"][0]["code"], "recovery_available");
}

/// Stockage qui note si, pendant un effacement ou un déplacement dans `projects/`, un autre
/// programme aurait pu réserver la première place.
struct Watched {
    host: plancraft_commands::SystemEnv,
    other: plancraft_commands::SystemEnv,
    lock: String,
    free: std::sync::atomic::AtomicBool,
    seen: std::sync::atomic::AtomicBool,
}

impl Watched {
    fn check(&self, key: &str) {
        use std::sync::atomic::Ordering::SeqCst;
        if key.starts_with("projects/") {
            self.seen.store(true, SeqCst);
            let lock = self.other.data_lock(&self.lock);
            if !matches!(lock, plancraft_commands::Reservation::Taken) {
                self.free.store(true, SeqCst);
            }
        }
    }
}

impl Env for Watched {
    fn now_millis(&self) -> i64 {
        self.host.now_millis()
    }
    fn random_bytes(&self) -> [u8; 10] {
        self.host.random_bytes()
    }
    fn data_lock(&self, key: &str) -> plancraft_commands::Reservation {
        self.host.data_lock(key)
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.check(key);
        self.host.data_read(key)
    }
    fn data_list(&self, prefix: &str) -> Result<Vec<(String, u64)>, IoError> {
        self.host.data_list(prefix)
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.check(key);
        self.host.data_write(key, bytes)
    }
    fn data_rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        self.check(from);
        self.host.data_rename(from, to)
    }
    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        self.check(key);
        self.host.data_delete(key)
    }
}

/// Reprendre ou abandonner garde la réservation du début à la fin : un autre programme ne peut pas
/// écrire à cette place entre la lecture et l'effacement.
#[test]
fn reservation_gardee_jusqu_a_la_fin() {
    use std::sync::atomic::Ordering::SeqCst;
    for name in ["recovery.open", "recovery.discard"] {
        let dir = scratch("reservation");
        let id = never_saved(&dir);
        let new = || plancraft_commands::SystemEnv::with_data_dir(&dir);
        let env = Arc::new(Watched {
            host: new(),
            other: new(),
            lock: format!("locks/{}.1.lock", id.as_str().unwrap()),
            free: false.into(),
            seen: false.into(),
        });
        let mut ws = Workspace::new(env.clone());
        let input = json!({ "project_id": id });
        registry().execute(name, input, &mut ws).unwrap();
        assert!(env.seen.load(SeqCst) && !env.free.load(SeqCst), "{name}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
