//! Projet d'exemple et visite guidée (S25.6).
//!
//! Le projet d'exemple `assets/samples/maison-plain-pied.plancraft` est produit par le script
//! `scripts/samples/make_sample.json`, rejoué ici avec une horloge et des identifiants fixes.
//! Le test compare le projet obtenu au fichier fourni : un changement de format ou de commande
//! qui modifie l'exemple le fait échouer. Pour régénérer le fichier :
//! `PLANCRAFT_UPDATE_SAMPLE=1 cargo test -p plancraft-cli --test sample`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_cli::{run_steps, Script};
use plancraft_commands::sample::{
    SAMPLE_APPLICATION, SAMPLE_PATH, SAMPLE_SCRIPT, TOUR_KEY, TOWNHOUSE_PATH, TOWNHOUSE_SCRIPT,
};
use plancraft_commands::{Env, IoError, Registry, Workspace};
use plancraft_model::{read_archive, write_archive};
use plancraft_render::command::registry;
use serde_json::{json, Value};

/// Horloge fixe, identifiants en série, stockage de l'application en mémoire.
#[derive(Default)]
struct TestEnv {
    counter: AtomicU64,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_552_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.counter.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data.lock().unwrap().insert(key.into(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.data
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: key.into(),
                detail: String::new(),
            })
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn workspace() -> Workspace {
    Workspace::new(Arc::new(TestEnv::default()))
}

/// Espace de travail d'un utilisateur : identifiants distincts de ceux de l'exemple, comme
/// avec l'aléa réel.
fn user_workspace() -> Workspace {
    Workspace::new(Arc::new(TestEnv {
        counter: AtomicU64::new(1 << 40),
        ..TestEnv::default()
    }))
}

fn ok(reg: &Registry<Workspace>, ws: &mut Workspace, name: &str, input: Value) -> Value {
    reg.execute(name, input, ws)
        .unwrap_or_else(|e| panic!("{name} : {e:?}"))
        .output
}

/// Rejoue le script et rend l'archive de l'exemple (sans historique).
fn build_sample(script: &str) -> Vec<u8> {
    let script: Script =
        serde_json::from_slice(&std::fs::read(root().join(script)).unwrap()).unwrap();
    let reg = registry();
    let mut ws = workspace();
    let report = run_steps(&reg, &mut ws, &script.steps, None, "fr");
    assert!(report.ok, "script de l'exemple : {:?}", report.error);
    assert_eq!(ws.docs.len(), 1, "le script crée un seul projet");
    let d = ws.docs.values().next().unwrap();
    write_archive(
        &d.project,
        &d.assets,
        &BTreeMap::new(),
        SAMPLE_APPLICATION,
        d.project.modified_at.clone(),
    )
}

/// Le fichier fourni est celui que produit le script, au format courant (piège de la story).
#[test]
fn exemple_a_jour() {
    a_jour(SAMPLE_SCRIPT, SAMPLE_PATH);
}

/// Même garde pour la maison de ville, projet de référence pour développer.
#[test]
fn maison_de_ville_a_jour() {
    a_jour(TOWNHOUSE_SCRIPT, TOWNHOUSE_PATH);
}

fn a_jour(script: &str, path: &str) {
    let built = build_sample(script);
    let path = root().join(path);
    if std::env::var_os("PLANCRAFT_UPDATE_SAMPLE").is_some() {
        std::fs::write(&path, &built).unwrap();
    }
    let shipped = std::fs::read(&path).unwrap();
    let a = read_archive(&built).unwrap();
    let b = read_archive(&shipped).expect("exemple fourni lisible");
    assert_eq!(
        serde_json::to_value(&a.project).unwrap(),
        serde_json::to_value(&b.project).unwrap(),
        "exemple périmé : PLANCRAFT_UPDATE_SAMPLE=1 cargo test -p plancraft-cli --test sample"
    );
    assert_eq!(
        a.assets.keys().collect::<Vec<_>>(),
        b.assets.keys().collect::<Vec<_>>()
    );
}

fn open_sample(reg: &Registry<Workspace>, ws: &mut Workspace) -> String {
    let out = ok(reg, ws, "sample.open", json!({}));
    out["doc"].as_str().unwrap().to_owned()
}

/// REQ-01 : copie ouverte sans chemin ; REQ-02 : l'enregistrer demande un chemin.
#[test]
fn req01_req02_copie_sans_chemin() {
    let reg = registry();
    let mut ws = user_workspace();
    let doc = open_sample(&reg, &mut ws);
    let d = ok(&reg, &mut ws, "project.describe", json!({ "doc": doc }));
    assert!(d.get("path").is_none_or(Value::is_null), "{d}");
    let e = reg
        .execute("project.save", json!({ "doc": doc }), &mut ws)
        .unwrap_err();
    assert_eq!(e.code, "path_required");
    // Deux ouvertures : deux copies distinctes.
    let doc2 = open_sample(&reg, &mut ws);
    assert_ne!(
        ws.docs[&doc].project.id, ws.docs[&doc2].project.id,
        "chaque copie a son identifiant"
    );
    // La ressource d'origine n'est pas modifiée par l'édition de la copie.
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    ok(
        &reg,
        &mut ws,
        "wall.create",
        json!({"doc": doc, "level_id": level, "points": [[20000, 0], [25000, 0]]}),
    );
    let fresh = open_sample(&reg, &mut ws);
    assert_eq!(
        ws.docs[&fresh].project.levels[0].walls.len(),
        ws.docs[&doc2].project.levels[0].walls.len()
    );
}

/// REQ-03 : maison de plain-pied de 85 à 95 m² avec murs, baies, pièces, cotes, cuisine,
/// électricité et une feuille A3.
#[test]
fn req03_contenu() {
    let reg = registry();
    let mut ws = user_workspace();
    let doc = open_sample(&reg, &mut ws);
    let p = &ws.docs[&doc].project;
    assert_eq!(p.levels.len(), 1, "plain-pied");
    let s = ok(&reg, &mut ws, "surface.report", json!({ "doc": doc }));
    let m2 = s["totals"]["habitable_mm2"].as_f64().unwrap() / 1e6;
    assert!((85.0..=95.0).contains(&m2), "surface {m2} m²");
    let d = ok(&reg, &mut ws, "project.describe", json!({ "doc": doc }));
    let counts = &d["levels"][0]["counts"];
    let n = |k: &str| counts[k].as_u64().unwrap_or(0);
    assert!(
        n("wall") >= 4 && n("partition") >= 3,
        "murs et cloisons : {counts}"
    );
    assert!(n("door") >= 4 && n("window") >= 4, "baies : {counts}");
    assert_eq!(n("room"), 5, "pièces : {counts}");
    assert!(n("cabinet") >= 1, "cuisine : {counts}");
    assert!(n("electrical") >= 12, "électricité : {counts}");
    let dims = ok(
        &reg,
        &mut ws,
        "dimension.list",
        json!({ "doc": doc, "view_id": "plan" }),
    );
    let auto = dims["dimensions"]["dimensions"]
        .as_array()
        .map_or(0, Vec::len);
    assert!(auto >= 10, "cotes automatiques : {auto}");
    let sheets = ok(&reg, &mut ws, "sheet.list", json!({ "doc": doc }));
    let sheets = sheets["sheets"].as_array().unwrap();
    assert_eq!(sheets.len(), 1);
    assert_eq!(sheets[0]["format"], "A3", "{sheets:?}");
}

/// REQ-04 : aucun objet tiers (ressource importée, objet de bibliothèque ou bloc) dans
/// l'exemple ; tout est dessiné par les commandes du projet.
#[test]
fn req04_licence() {
    let reg = registry();
    let mut ws = user_workspace();
    let doc = open_sample(&reg, &mut ws);
    let p = &ws.docs[&doc].project;
    assert!(p.assets.is_empty(), "ressources : {:?}", p.assets.keys());
    assert!(p.imported_items.is_empty(), "objets importés");
    assert!(ws.docs[&doc].assets.is_empty());
}

/// Maison de ville : trois niveaux habitables et deux toits d'annexe, tous les métiers, trois
/// planches A0, sans ressource importée, sans adresse ni personne nommée.
#[test]
fn maison_de_ville_contenu() {
    let reg = registry();
    let mut ws = user_workspace();
    let out = ok(&reg, &mut ws, "sample.open", json!({"sample": "townhouse"}));
    let doc = out["doc"].as_str().unwrap().to_owned();
    let p = &ws.docs[&doc].project;
    assert_eq!(p.levels.len(), 5);
    assert!(p.assets.is_empty() && p.imported_items.is_empty());
    assert!(ws.docs[&doc].assets.is_empty());
    let d = ok(&reg, &mut ws, "project.describe", json!({ "doc": doc }));
    let total = |k: &str| -> u64 {
        let levels = d["levels"].as_array().unwrap();
        levels.iter().filter_map(|l| l["counts"][k].as_u64()).sum()
    };
    for (kind, min) in [
        ("wall", 30),
        ("partition", 15),
        ("door", 10),
        ("window", 8),
        ("stair", 3),
        ("roof", 3),
        ("furniture", 30),
        ("cabinet", 5),
        ("electrical", 100),
        ("plumbing", 8),
        ("pipe", 30),
        ("room", 13),
    ] {
        assert!(total(kind) >= min, "{kind} : {} < {min}", total(kind));
    }
    // Les lucarnes prolongent la façade : pas de morceau de mur rehaussé à la main dessous.
    let roofs = ws.docs[&doc].project.levels.iter().flat_map(|l| &l.roofs);
    let dormers: Vec<_> = roofs.flat_map(|r| &r.dormers).collect();
    assert_eq!(dormers.len(), 3);
    assert!(dormers
        .iter()
        .all(|d| d.placement == plancraft_model::DormerPlacement::Hanging));
    let sheets = ok(&reg, &mut ws, "sheet.list", json!({ "doc": doc }));
    let sheets = sheets["sheets"].as_array().unwrap();
    assert_eq!(sheets.len(), 3);
    assert!(sheets.iter().all(|s| s["format"] == "A0"), "{sheets:?}");
    let a = ok(
        &reg,
        &mut ws,
        "export.anonymize_preview",
        json!({ "doc": doc }),
    );
    assert_eq!(a["fields"], json!([]), "aucune donnée personnelle : {a}");
    assert_eq!(a["free_text_hits"], json!([]), "aucun texte à risque : {a}");
}

/// Un exemple inconnu est refusé à la lecture de l'entrée, sans ouvrir de document.
#[test]
fn exemple_inconnu() {
    let reg = registry();
    let mut ws = user_workspace();
    let e = reg
        .execute("sample.open", json!({"sample": "castle"}), &mut ws)
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert!(ws.docs.is_empty(), "aucun document ouvert");
}

/// REQ-05 à REQ-08 : visite proposée tant qu'elle n'est ni terminée ni passée ; 6 étapes dans
/// l'ordre ; état gardé hors du projet.
#[test]
fn req05_req08_visite() {
    let reg = registry();
    let env = Arc::new(TestEnv::default());
    let mut ws = Workspace::new(env.clone());
    let s = ok(&reg, &mut ws, "tour.status", json!({}));
    assert_eq!(s["state"], "new");
    assert_eq!(s["offer"], true);
    let ids: Vec<&str> = s["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "rail",
            "view",
            "command_bar",
            "inspector",
            "journal",
            "export"
        ]
    );
    ok(
        &reg,
        &mut ws,
        "tour.set",
        json!({"state": "skipped", "step": 2}),
    );
    assert!(env.data.lock().unwrap().contains_key(TOUR_KEY));
    // Redémarrage : nouvel espace de travail, même stockage.
    let mut ws = Workspace::new(env.clone());
    let s = ok(&reg, &mut ws, "tour.status", json!({}));
    assert_eq!(s["state"], "skipped");
    assert_eq!(s["step"], 2);
    assert_eq!(s["offer"], false);
    ok(&reg, &mut ws, "tour.set", json!({"state": "done"}));
    assert_eq!(ok(&reg, &mut ws, "tour.status", json!({}))["offer"], false);
    for step in [0, 7] {
        let e = reg
            .execute("tour.set", json!({"state": "done", "step": step}), &mut ws)
            .unwrap_err();
        assert_eq!(e.code, "invalid_input", "étape {step}");
    }
}

/// Chaque étape de la visite a ses textes en français et en anglais (INV-6).
#[test]
fn visite_traduite() {
    for step in plancraft_commands::sample::tour_steps() {
        for lang in ["fr", "en"] {
            for key in [&step.title_key, &step.body_key] {
                let t = plancraft_commands::i18n::translate(lang, key, &Default::default());
                assert_ne!(&t, key, "{lang} : clé {key} absente");
            }
        }
    }
}
