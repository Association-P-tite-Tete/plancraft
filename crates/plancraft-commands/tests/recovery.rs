//! S25.10 : récupération après plantage et rapport d'incident local.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::recovery::{
    begin_session, crash_text, end_session, issue_url, scrub, SESSION_LOCK,
};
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
    /// Seules les clés qui finissent ainsi sont refusées.
    refused: Mutex<Option<&'static str>>,
    /// Récupération présente, lecture refusée.
    recovery_unread: AtomicBool,
    rename_refused: AtomicBool,
    sheets_unread: AtomicBool,
    list_refused: AtomicBool,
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
        let refused = *self.refused.lock().unwrap();
        if self.data_broken.load(Ordering::SeqCst) || refused.is_some_and(|end| key.ends_with(end))
        {
            return Err(broken(key));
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
        if self.sheets_unread.load(Ordering::SeqCst) && key.starts_with("recoveries/") {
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
        if self.list_refused.load(Ordering::SeqCst) {
            return Err(broken(prefix));
        }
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

fn project_id(t: &T, doc: &str) -> String {
    t.ws.docs[doc].project.id.to_string()
}

/// Projet enregistré, modifié, récupération écrite, puis arrêt brutal (session non fermée).
fn crashed(t: &mut T) -> String {
    begin_session(&mut t.ws);
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    let id = project_id(t, &doc);
    t.modify(&doc, 1);
    t.env.advance(2000);
    assert_eq!(t.tick()["written"], json!([doc]));
    // Arrêt brutal : ni fermeture du projet ni fin de session.
    t.restart();
    id
}

#[test]
fn req02_marque_posee_puis_retiree() {
    let mut t = T::new();
    assert!(!begin_session(&mut t.ws), "premier démarrage : propre");
    assert!(t.env.data_keys().contains(&SESSION_LOCK.to_owned()));
    end_session(&t.ws);
    assert!(!t.env.data_keys().contains(&SESSION_LOCK.to_owned()));
    t.restart();
    assert!(!begin_session(&mut t.ws), "fermeture normale avant");
    assert_eq!(t.run("recovery.list", json!({}))["unclean_exit"], false);
}

#[test]
fn req01_arret_non_propre_et_recuperation_plus_recente() {
    let mut t = T::new();
    let id = crashed(&mut t);
    assert!(begin_session(&mut t.ws));
    let list = t.run("recovery.list", json!({}));
    assert_eq!(list["unclean_exit"], true);
    let items = list["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["project_id"], id.as_str());
    assert_eq!(items[0]["name"], "Maison");
    assert_eq!(items[0]["path"], "maison.plancraft");
    assert_eq!(items[0]["newer_than_file"], true);
}

/// Fiches présentes dans le stockage.
fn sheets(t: &T) -> usize {
    let keys = t.env.data_keys();
    keys.iter().filter(|k| k.starts_with("recoveries/")).count()
}

/// Arrêt entre la fiche et la récupération, écrites dans cet ordre : la fiche seule n'est pas
/// proposée. Le démarrage ne la retire pas : un dossier absent un moment ferait perdre celle d'une
/// vraie récupération.
#[test]
fn fiche_seule_ignoree() {
    let mut t = T::new();
    begin_session(&mut t.ws);
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.advance(2000);
    *t.env.refused.lock().unwrap() = Some("recovery.plancraft");
    assert_eq!(t.tick()["written"], json!([]));
    assert_eq!(sheets(&t), 1);
    *t.env.refused.lock().unwrap() = None;
    t.restart();
    let list = |t: &mut T| t.run("recovery.list", json!({}))["items"].clone();
    assert_eq!(list(&mut t), json!([]));
    assert!(begin_session(&mut t.ws));
    assert_eq!(sheets(&t), 1);
    assert_eq!(list(&mut t), json!([]));
}

/// Dossier du projet absent au démarrage, puis revenu : la récupération est de nouveau proposée.
#[test]
fn dossier_absent_un_moment() {
    let mut t = T::new();
    let folder = format!("projects/{}/", crashed(&mut t));
    let is_in = |k: &String| k.starts_with(&folder);
    let gone: Vec<_> = {
        let mut data = t.env.data.lock().unwrap();
        let keys: Vec<String> = data.keys().filter(|k| is_in(k)).cloned().collect();
        keys.into_iter()
            .map(|k| data.remove_entry(&k).unwrap())
            .collect()
    };
    begin_session(&mut t.ws);
    let list = |t: &mut T| t.run("recovery.list", json!({}))["items"].clone();
    assert_eq!(list(&mut t), json!([]));
    t.env.data.lock().unwrap().extend(gone);
    t.restart();
    begin_session(&mut t.ws);
    let items = list(&mut t);
    assert_eq!(items.as_array().unwrap().len(), 1);
    assert_eq!(items[0]["path"], "maison.plancraft");
}

/// Lecture refusée : la récupération est signalée illisible, pas donnée pour absente ; rien ne bouge
/// tant qu'elle n'est pas abandonnée, et l'abandonner la range sans la lire.
#[test]
fn lecture_refusee() {
    let mut t = T::new();
    let id = crashed(&mut t);
    let key = format!("projects/{id}/recovery.plancraft");
    let bytes = t.env.data_read(&key).unwrap();
    let before = t.env.data_keys();
    t.env.recovery_unread.store(true, Ordering::SeqCst);
    let items = t.run("recovery.list", json!({}))["items"].clone();
    assert_eq!(items[0]["unreadable"], true);
    let input = json!({"project_id": id});
    let e = t.exec("recovery.open", input.clone()).unwrap_err();
    assert_eq!(e.code, "recovery_unreadable");
    t.env.rename_refused.store(true, Ordering::SeqCst);
    let e = t.exec("recovery.discard", input.clone()).unwrap_err();
    assert_eq!(e.code, "io_error");
    assert_eq!(t.env.data_keys(), before);
    t.env.rename_refused.store(false, Ordering::SeqCst);
    let out = t.run("recovery.discard", input);
    let archive = out["archived_as"].as_str().unwrap();
    let archived = format!("projects/{id}/archives/{archive}.plancraft");
    assert_eq!(t.env.data_read(&archived).unwrap(), bytes);
    assert_eq!(sheets(&t), 0);
}

/// Fiche refusée à la lecture : le travail se reprend quand même, sans fichier, avec un
/// avertissement ; relue ensuite, elle donne le fichier d'origine.
#[test]
fn fiche_illisible() {
    let mut t = T::new();
    let id = crashed(&mut t);
    let input = json!({"project_id": id});
    t.env.sheets_unread.store(true, Ordering::SeqCst);
    let items = t.run("recovery.list", json!({}))["items"].clone();
    assert_eq!(items[0]["name"], "Maison");
    assert!(items[0].get("unreadable").is_none());
    let out = t.run("recovery.open", input.clone());
    assert_eq!(out["warnings"][0]["code"], "save_path_unknown");
    let doc = out["doc"].as_str().unwrap().to_owned();
    assert!(t.ws.docs[&doc].path.is_none());
    let e = t.exec("project.save", json!({ "doc": doc })).unwrap_err();
    assert_eq!(e.code, "path_required");
    t.env.sheets_unread.store(false, Ordering::SeqCst);
    let doc = t.run("recovery.open", input)["doc"].clone();
    let path = &t.ws.docs[doc.as_str().unwrap()].path;
    assert_eq!(path.as_deref(), Some("maison.plancraft"));
}

/// Dossier des fiches refusé : une erreur, pas une liste vide.
#[test]
fn liste_refusee() {
    let mut t = T::new();
    crashed(&mut t);
    t.env.list_refused.store(true, Ordering::SeqCst);
    let e = t.exec("recovery.list", json!({})).unwrap_err();
    assert_eq!(e.code, "io_error");
}

/// Arrêt pendant une réécriture : nom et date proposés sont ceux de la récupération en place.
#[test]
fn fiche_neuve_et_recuperation_precedente() {
    let mut t = T::new();
    begin_session(&mut t.ws);
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.advance(2000);
    assert_eq!(t.tick()["written"], json!([doc]));
    let before = t.run("recovery.list", json!({}))["items"][0].clone();
    t.modify(&doc, 2);
    t.env.advance(2000);
    *t.env.refused.lock().unwrap() = Some("recovery.plancraft");
    assert_eq!(t.tick()["warnings"][0]["code"], "autosave_failed");
    t.restart();
    begin_session(&mut t.ws);
    let items = t.run("recovery.list", json!({}))["items"].clone();
    assert_eq!(items, json!([before]));
    assert_eq!(items[0]["name"], "Maison");
}

/// Fiche refusée : l'échec est signalé, aucune récupération introuvable n'est laissée, et l'essai
/// suivant écrit les deux.
#[test]
fn fiche_refusee_signalee_puis_reessayee() {
    let mut t = T::new();
    begin_session(&mut t.ws);
    t.run("autosave.configure", json!({"interval_s": 1}));
    let doc = t.saved_project();
    t.modify(&doc, 1);
    t.env.advance(2000);
    *t.env.refused.lock().unwrap() = Some(".json");
    let out = t.tick();
    assert_eq!(out["written"], json!([]));
    assert_eq!(out["warnings"][0]["code"], "autosave_failed");
    let keys = t.env.data_keys();
    assert!(!keys.iter().any(|k| k.ends_with("recovery.plancraft")));
    *t.env.refused.lock().unwrap() = None;
    assert_eq!(t.tick()["written"], json!([doc]));
    let items = t.run("recovery.list", json!({}))["items"].clone();
    assert_eq!(items.as_array().unwrap().len(), 1);
}

#[test]
fn req04_restaurer_sans_ecrire_le_fichier() {
    let mut t = T::new();
    let id = crashed(&mut t);
    let before = sha256_hex(&t.env.file("maison.plancraft"));
    let doc = t.run("recovery.open", json!({"project_id": id}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let d = &t.ws.docs[&doc];
    assert!(d.save_state.modified(), "document modifié");
    assert_eq!(d.path.as_deref(), Some("maison.plancraft"));
    assert_eq!(
        d.assets.len(),
        1,
        "la modification d'avant le plantage est là"
    );
    assert_eq!(sha256_hex(&t.env.file("maison.plancraft")), before);
    // Annulable à partir de son état (INV-3) ; « Enregistrer » écrit le fichier d'origine et
    // retire la récupération.
    t.modify(&doc, 2);
    t.run("history.undo", json!({"doc": doc}));
    t.run("project.save", json!({"doc": doc}));
    assert_ne!(sha256_hex(&t.env.file("maison.plancraft")), before);
    assert_eq!(t.run("recovery.list", json!({}))["items"], json!([]));
}

/// Vrai disque : une récupération ouverte à la main depuis son dossier ne garde pas ce chemin, que
/// PlanCraft efface ; y enregistrer est refusé et le fichier reste.
#[test]
fn ouverte_a_la_main_depuis_le_stockage() {
    use plancraft_commands::SystemEnv;
    let dir = std::env::temp_dir().join(format!("plancraft-stockage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(SystemEnv::with_data_dir(dir.join("data"))));
    let mut run = |name: &str, input: Value| reg.execute(name, input, &mut ws).map(|o| o.output);
    let file = dir.join("maison.plancraft");
    let new = run("project.new", json!({"name": "Maison"})).unwrap();
    run("project.save", json!({"doc": new["doc"], "path": file})).unwrap();
    // Le travail non enregistré, tel que la sauvegarde automatique le range.
    let stored = dir.join("data/projects/essai/recovery.plancraft");
    std::fs::create_dir_all(stored.parent().unwrap()).unwrap();
    std::fs::copy(&file, &stored).unwrap();

    let out = run("project.open", json!({ "path": stored })).unwrap();
    let codes: Vec<&str> = out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| w["code"].as_str())
        .collect();
    assert!(codes.contains(&"save_path_unknown"), "{codes:?}");
    let doc = out["doc"].clone();
    let e = run("project.save", json!({ "doc": doc })).unwrap_err();
    assert_eq!(e.code, "path_required");
    // Par un autre nom du même fichier, ou à côté : refusé avant d'écrire.
    for path in [
        dir.join("data/projects/essai/../essai/recovery.plancraft"),
        dir.join("data/projects/essai/copie.plancraft"),
    ] {
        let e = run("project.save", json!({ "doc": doc, "path": path })).unwrap_err();
        assert_eq!(e.code, "path_reserved");
    }
    assert!(stored.exists());
    // Même dossier écrit avec une autre casse.
    #[cfg(any(windows, target_os = "macos"))]
    for path in [
        "DATA/projects/essai/copie.plancraft",
        "data/Projects/ESSAI/copie.plancraft",
    ] {
        let e = run(
            "project.save",
            json!({ "doc": doc, "path": dir.join(path) }),
        )
        .unwrap_err();
        assert_eq!(e.code, "path_reserved", "{path}");
    }
    // Dossier des projets déplacé sur un autre disque, un lien à sa place.
    #[cfg(unix)]
    {
        let moved = dir.join("ailleurs");
        std::fs::rename(dir.join("data/projects"), &moved).unwrap();
        std::os::unix::fs::symlink(&moved, dir.join("data/projects")).unwrap();
        for path in [&stored, &moved.join("essai/recovery.plancraft")] {
            let out = run("project.open", json!({ "path": path })).unwrap();
            let e = run("project.save", json!({ "doc": out["doc"] })).unwrap_err();
            assert_eq!(e.code, "path_required");
            let input = json!({ "doc": doc, "path": path });
            assert_eq!(
                run("project.save", input).unwrap_err().code,
                "path_reserved"
            );
        }
    }
    let recent = run("recent.list", json!({})).unwrap().to_string();
    assert!(!recent.contains("recovery.plancraft"), "{recent}");
    let kept = dir.join("reprise.plancraft");
    run("project.save", json!({ "doc": doc, "path": kept })).unwrap();
    assert!(kept.exists() && stored.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn req05_abandonner_range_dans_les_archives() {
    let mut t = T::new();
    let id = crashed(&mut t);
    let out = t.run("recovery.discard", json!({"project_id": id}));
    let archived = out["archived_as"].as_str().unwrap().to_owned();
    assert!(t
        .env
        .data_keys()
        .contains(&format!("projects/{id}/archives/{archived}.plancraft")));
    assert_eq!(t.run("recovery.list", json!({}))["items"], json!([]));
    let doc = t.run("project.open", json!({"path": "maison.plancraft"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let list = t.run("archive.list", json!({"doc": doc}));
    assert!(list["archives"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["archive_id"] == archived.as_str()));
    let e = t
        .exec("recovery.discard", json!({"project_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "recovery_not_found");
}

#[test]
fn req10_recuperation_illisible_gardee() {
    let mut t = T::new();
    let id = crashed(&mut t);
    let key = format!("projects/{id}/recovery.plancraft");
    let bytes = t.env.data_read(&key).unwrap();
    t.env.data_write(&key, &bytes[..bytes.len() / 3]).unwrap();
    let list = t.run("recovery.list", json!({}));
    assert_eq!(list["items"][0]["unreadable"], true);
    let e = t
        .exec("recovery.open", json!({"project_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "recovery_unreadable");
    assert_eq!(e.params["folder"], format!("projects/{id}"));
    assert!(t.env.data_keys().contains(&key), "récupération gardée");
}

#[test]
fn req06_req07_rapport_sans_donnees_personnelles() {
    let text = crash_text(
        "0.0.1",
        1_796_651_100_000,
        "projet \"Dupont\" introuvable dans /home/x/Documents/Dupont.plancraft (dupont@exemple.fr)",
        Some(("/home/builder/src/plancraft/crates/x/src/lib.rs", 12)),
        "   0: plancraft_commands::wall::create\n             at /home/x/src/wall.rs:10:5\n   1: std::panicking::begin_panic",
        &["wall.create", "project.save"],
    );
    assert!(!text.contains("Dupont"), "{text}");
    assert!(!text.contains("/home/x"), "{text}");
    assert!(!text.contains("dupont@"), "{text}");
    assert!(text.contains("version: 0.0.1"));
    assert!(text.contains("system: "));
    assert!(text.contains("location: lib.rs:12"));
    assert!(text.contains("plancraft_commands::wall::create"));
    assert!(text.contains("  wall.create\n  project.save\n"));
    assert_eq!(
        scrub("index out of bounds: the len is 3"),
        "index out of bounds: the len is 3"
    );
    assert_eq!(scrub("l'index C:\\Users\\x\\a.txt"), "l'index <chemin>");
}

#[test]
fn req09_formulaire_prerempli() {
    let url = issue_url("0.0.1", "linux");
    assert!(url.starts_with(
        "https://github.com/Association-P-tite-Tete/plancraft/issues/new?template=incident.yml"
    ));
    assert!(url.contains("version=0.0.1") && url.contains("os=linux"));
    let form = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.github/ISSUE_TEMPLATE/incident.yml"),
    )
    .unwrap();
    assert!(form.contains("id: version") && form.contains("id: os"));
}

#[test]
fn crash_report_liste_les_rapports() {
    let t = T::new();
    t.env
        .data_write("crash/1796651100000.txt", b"PlanCraft\nversion: 0.0.1\n")
        .unwrap();
    let mut t = t;
    let out = t.run("crash.report", json!({}));
    assert_eq!(out["reports"][0]["version"], "0.0.1");
    assert_eq!(out["reports"][0]["path"], "crash/1796651100000.txt");
    assert!(out["issue_url"].as_str().unwrap().contains("incident.yml"));
}

/// REQ-08 : aucun envoi ; le module ne touche jamais le réseau.
#[test]
fn req08_aucun_acces_reseau() {
    let src = include_str!("../src/recovery.rs");
    for word in ["http_get", "TcpStream", "ureq", "reqwest", "UdpSocket"] {
        assert!(!src.contains(word), "{word}");
    }
}

/// Travail mis de côté : vu sans ouvrir de projet, rouvert, puis supprimé seulement à la demande
/// (#777).
#[test]
fn travail_mis_de_cote_liste_et_supprime() {
    use plancraft_commands::SystemEnv;
    let dir = std::env::temp_dir().join(format!("plancraft-cote-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let env = Arc::new(SystemEnv::with_data_dir(&dir));
    let reg = registry();
    let mut ws = Workspace::new(env.clone());
    let mut run = |name: &str, input: Value| reg.execute(name, input, &mut ws).map(|o| o.output);
    assert_eq!(run("archive.kept", json!({})).unwrap()["items"], json!([]));
    let doc = run("project.new", json!({"name": "Maison"})).unwrap()["doc"].clone();
    let file = dir.join("maison.plancraft");
    run("project.save", json!({"doc": doc, "path": file})).unwrap();
    let bytes = std::fs::read(&file).unwrap();
    let id = plancraft_model::read_archive(&bytes).unwrap().project.id;
    let archives = format!("projects/{id}/archives");
    let put = |name: &str, bytes: &[u8]| {
        let key = format!("{archives}/{name}.plancraft");
        env.data_write(&key, bytes).unwrap();
    };
    put("001796630400000-kept", &bytes);
    put("000000000000001-kept", b"abime");
    put("001796630400001", &bytes);
    let items = run("archive.kept", json!({})).unwrap()["items"].clone();
    assert_eq!(items.as_array().unwrap().len(), 2, "{items}");
    assert_eq!(items[0]["name"], "Maison");
    assert_eq!(items[1]["unreadable"], true);

    let target = json!({"project_id": id, "archive_id": items[0]["archive_id"]});
    let opened = run("archive.restore", target.clone()).unwrap()["doc"].clone();
    let e = run("project.save", json!({ "doc": opened })).unwrap_err();
    assert_eq!(e.code, "path_required", "ouvert sans fichier");
    for wrong in [
        json!({"archive_id": "recovery"}),
        json!({"doc": doc, "project_id": id, "archive_id": "recovery"}),
    ] {
        assert_eq!(
            run("archive.restore", wrong).unwrap_err().code,
            "invalid_input"
        );
    }

    for _ in 0..2 {
        run("archive.delete", target.clone()).unwrap();
    }
    let items = run("archive.kept", json!({})).unwrap()["items"].clone();
    assert_eq!(items.as_array().unwrap().len(), 1, "{items}");
    for wrong in ["recovery", "../recovery", "001796630400001/../../recovery"] {
        let input = json!({"project_id": id, "archive_id": wrong});
        let e = run("archive.delete", input).unwrap_err();
        assert_eq!(e.code, "archive_not_found", "{wrong}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
