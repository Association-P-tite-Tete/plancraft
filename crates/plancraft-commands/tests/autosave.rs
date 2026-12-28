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
