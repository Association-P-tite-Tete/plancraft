//! S23.5 : symboles et code graphique par pays (convention graphique du projet).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::elec::{symbol_in, symbol_set_in, symbol_sets, SymbolSet};
use plancraft_commands::{registry, Env, Registry, Workspace};
use plancraft_model::{ElecKind, PhaseState};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, plancraft_commands::IoError> {
        std::fs::read(path).map_err(|e| plancraft_commands::IoError {
            code: "file_not_found",
            path: path.to_owned(),
            detail: e.to_string(),
        })
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl T {
    fn new(country: &str, packs: &[String]) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        for p in packs {
            reg.execute("rules.packs.load", json!({ "path": p }), &mut ws)
                .unwrap();
        }
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": country}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, doc }
    }

    fn run(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn convention(&mut self) -> String {
        self.run("project.get_locale", json!({}))["locale"]["graphic_conventions"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

/// Pack de test écrit dans le dossier temporaire des tests (`<nom>/pack.json` + une règle).
fn pack(name: &str, jurisdiction: &str, parent: Option<&str>, conventions: Option<&str>) -> String {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("s23_5")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let mut m = json!({
        "comment": "Pack de test (S23.5) : fictif.",
        "jurisdiction": jurisdiction,
        "version": "0.1.0",
        "published_on": "2026-12-19",
        "languages": ["fr"],
        "domains": ["safety"]
    });
    if let Some(p) = parent {
        m["parent"] = p.into();
    }
    if let Some(c) = conventions {
        m["defaults"] = json!({ "graphic_conventions": c });
    }
    std::fs::write(dir.join("pack.json"), m.to_string()).unwrap();
    let country = jurisdiction.split('-').next().unwrap();
    let rules = json!({"rules": [{
        "id": format!("{}.safety.test_{}", country.to_ascii_lowercase(), name.replace('-', "_")),
        "country": country,
        "domain": "safety",
        "summary": {"fr": "Règle de test."},
        "versions": [{
            "valid_from": "2020-01-01",
            "parameters": {"min_height": {"value": 1000, "unit": "mm"}},
            "source": {"text": "Texte de test", "article": "1", "version": "2020", "url": "https://example.org/test"},
            "status": "unverified"
        }],
        "cases": [{"name": "valeurs", "date": "2026-12-19", "parameters": {"min_height": 1000}}]
    }]});
    std::fs::write(dir.join("safety.json"), rules.to_string()).unwrap();
    dir.to_string_lossy().into_owned()
}

/// Jeux de test : le français fourni, puis un jeu `ch` fictif où la prise est un carré et où la
/// prise USB manque.
fn sets_with_ch() -> Vec<SymbolSet> {
    let ch: SymbolSet = serde_json::from_value(json!({
        "set": "ch",
        "symbols": {
            "socket": [{"line": [[-100, 0], [-100, 200], [100, 200], [100, 0]]}]
        }
    }))
    .unwrap();
    vec![symbol_sets()[0].clone(), ch]
}

#[test]
fn req01_le_pack_declare_son_jeu() {
    let mut t = T::new("FR", &[pack("be", "BE", None, Some("be"))]);
    t.run("project.set_locale", json!({"jurisdiction": "BE"}));
    assert_eq!(t.convention(), "be");
}

#[test]
fn req02_repli_parent_puis_francais() {
    let parent = pack("be", "BE", None, Some("be"));
    let child = pack("be-bru", "BE-BRU", Some("BE"), None);
    let lu = pack("lu", "LU", None, None);
    let mut t = T::new("FR", &[parent, child, lu]);
    t.run("project.set_locale", json!({"jurisdiction": "BE-BRU"}));
    assert_eq!(t.convention(), "be");
    t.run("project.set_locale", json!({"jurisdiction": "LU"}));
    assert_eq!(t.convention(), "lu");
    // Aucun jeu `lu` fourni : jeu français, sans avertissement.
    assert_eq!(t.run("elec.list", json!({}))["symbol_set"], "fr");
    assert_eq!(symbol_set_in(&sets_with_ch(), "lu").set, "fr");
}

#[test]
fn req03_changement_de_convention_sans_toucher_aux_objets() {
    let mut t = T::new("FR", &[]);
    let l0 = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "point": [1000, 1000]}),
    );
    let before = t.run("elec.list", json!({}))["devices"].clone();
    let objects = t.ws.docs[&t.doc].project.levels[0]
        .electrical_devices
        .clone();
    t.run("project.set_locale", json!({"graphic_conventions": "ch"}));
    assert_eq!(t.convention(), "ch");
    let after = t.run("elec.list", json!({}));
    assert_eq!(after["devices"], before);
    assert_eq!(
        t.ws.docs[&t.doc].project.levels[0].electrical_devices,
        objects
    );
    // Le dessin suit la convention : symbole du jeu `ch` quand il existe.
    let sets = sets_with_ch();
    let (fr, _) = symbol_in(&sets, "fr", ElecKind::Socket);
    let (ch, fallback) = symbol_in(&sets, "ch", ElecKind::Socket);
    assert!(!fallback);
    assert_ne!(fr, ch);
}

#[test]
fn req04_couleurs_de_phase_lues_dans_le_pack() {
    let t = T::new("FR", &[]);
    let code = plancraft_commands::phase::code(&t.ws.docs[&t.doc].project);
    let pack = &plancraft_commands::phase::packs()[0];
    for state in [PhaseState::Kept, PhaseState::Demolished, PhaseState::New] {
        assert_eq!(
            Some(&code[&state].color),
            pack.phases[&state].color.as_ref()
        );
    }
    assert_eq!(code[&PhaseState::Demolished].color, "#E8C800");
    assert_eq!(code[&PhaseState::New].color, "#D62828");
}

#[test]
fn req05_chaque_jeu_a_ses_sources() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/symbols");
    let mut n = 0;
    for e in std::fs::read_dir(root).unwrap() {
        let dir = e.unwrap().path();
        assert!(
            dir.join("SOURCES.md").is_file(),
            "{} sans SOURCES.md",
            dir.display()
        );
        let set = dir.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            symbol_sets().iter().any(|s| s.set == set),
            "jeu {set} non fourni"
        );
        n += 1;
    }
    assert_eq!(n, symbol_sets().len());
}

#[test]
fn req06_symbole_manquant_repris_du_jeu_francais() {
    let sets = sets_with_ch();
    let (prims, fallback) = symbol_in(&sets, "ch", ElecKind::UsbSocket);
    assert!(fallback);
    assert_eq!(prims, symbol_in(&sets, "fr", ElecKind::UsbSocket).0);
    assert!(!prims.is_empty());
    let w = plancraft_commands::elec::symbol_fallback("ch", ElecKind::UsbSocket);
    assert_eq!(w.code, "symbol_fallback");
    assert_eq!(w.params["kind"], "usb_socket");
    assert_eq!(w.params["set"], "ch");
}
