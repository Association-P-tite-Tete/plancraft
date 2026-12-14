//! Tests de la story S23.2 : profil pays du projet (tableau « Vérification »), au niveau des
//! commandes (CLI, MCP).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        // 2026-12-07T13:45:00Z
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

fn test_pack(name: &str) -> String {
    format!(
        "{}/../plancraft-rules/tests/data/packs/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl T {
    /// Projet créé sans juridiction, packs de test chargés.
    fn new(packs: &[&str]) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        for p in packs {
            reg.execute("rules.packs.load", json!({"path": test_pack(p)}), &mut ws)
                .unwrap();
        }
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, doc }
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    fn set(&mut self, input: Value) -> Value {
        self.run("project.set_locale", input)["locale"].clone()
    }
    fn get(&mut self) -> Value {
        self.run("project.get_locale", json!({}))["locale"].clone()
    }
}

/// Le profil sans la partie réglementaire.
fn profile(v: &Value) -> Value {
    let mut v = v.clone();
    v.as_object_mut().unwrap().remove("regulatory");
    v
}

#[test]
fn req01_juridiction_applique_les_defauts_du_pack() {
    let mut t = T::new(&["ca-qc"]);
    let l = t.set(json!({"jurisdiction": "CA-QC"}));
    assert_eq!(
        l,
        json!({
            "jurisdiction": "CA-QC",
            "doc_language": "fr",
            "locale": "fr-CA",
            "units": "imperial",
            "paper": "letter",
            "currency": "CAD",
            "vat_profile": "ca-qc",
            "graphic_conventions": "fr"
        })
    );
    let p = &t.ws.docs[&t.doc].project;
    assert_eq!(p.country, "CA");
    assert_eq!(p.language, "fr-CA");
    // Les règles du projet viennent du pack de la juridiction.
    let r =
        t.ws.referential()
            .find(&p.locale.jurisdiction, "stairs", "min_width", "2026-12-07")
            .unwrap();
    assert_eq!(r.rule.id, "ca.stairs.min_width");
    // INV-8 : rien n'est converti.
    assert_eq!(t.ws.docs[&t.doc].project.levels[0].storey_height, 2700.0);
}

#[test]
fn req01_region_herite_du_pack_du_pays() {
    // Vérification de la story : CH-VD → fr-CH, CHF, A4 (valeurs du pack CH).
    let mut t = T::new(&["ch", "ch-vd"]);
    t.set(json!({"jurisdiction": "CH-VD"}));
    let l = t.get();
    assert_eq!(l["jurisdiction"], "CH-VD");
    assert_eq!(l["locale"], "fr-CH");
    assert_eq!(l["currency"], "CHF");
    assert_eq!(l["paper"], "a4");
    assert!(l.get("regulatory").is_none());
}

#[test]
fn req02_huit_champs() {
    let mut t = T::new(&[]);
    let l = profile(&t.get());
    let mut keys: Vec<&str> = l.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "currency",
            "doc_language",
            "graphic_conventions",
            "jurisdiction",
            "locale",
            "paper",
            "units",
            "vat_profile"
        ]
    );
}

#[test]
fn req03_champ_fixe_garde_quand_la_juridiction_change() {
    let mut t = T::new(&["ca-qc"]);
    let l = t.set(json!({"paper": "a4"}));
    assert_eq!(l["overridden"], json!(["paper"]));
    let l = t.set(json!({"jurisdiction": "CA-QC"}));
    assert_eq!(l["paper"], "a4");
    assert_eq!(l["currency"], "CAD");
    assert_eq!(l["units"], "imperial");
    assert_eq!(l["overridden"], json!(["paper"]));
    // `null` rend le champ au pack.
    let l = t.set(json!({"paper": null}));
    assert_eq!(l["paper"], "letter");
    assert!(l.get("overridden").is_none());
    // Deux champs fixés, rangés dans l'ordre du profil.
    let l = t.set(json!({"currency": "USD", "doc_language": "en"}));
    assert_eq!(l["overridden"], json!(["doc_language", "currency"]));
    assert_eq!(t.ws.docs[&t.doc].project.language, "en");
}

#[test]
fn req04_projet_sans_juridiction_en_france_et_en_francais() {
    let mut t = T::new(&[]);
    let l = t.get();
    assert_eq!(
        profile(&l),
        json!({
            "jurisdiction": "FR",
            "doc_language": "fr",
            "locale": "fr-FR",
            "units": "metric",
            "paper": "a4",
            "currency": "EUR",
            "vat_profile": "fr",
            "graphic_conventions": "fr"
        })
    );
    let p = &t.ws.docs[&t.doc].project;
    assert_eq!((p.country.as_str(), p.language.as_str()), ("FR", "fr-FR"));
}

#[test]
fn req04_langue_donnee_a_la_creation_est_un_choix() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute(
            "project.new",
            json!({"name": "House", "language": "en-GB"}),
            &mut ws,
        )
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let l = &ws.docs[&doc].project.locale;
    assert_eq!(
        (l.doc_language.as_str(), l.locale.as_str()),
        ("en", "en-GB")
    );
    assert_eq!(l.overridden.len(), 2);
    assert_eq!(ws.docs[&doc].project.language, "en-GB");
}

#[test]
fn req05_juridiction_inconnue_refusee_sans_rien_changer() {
    let mut t = T::new(&[]);
    let before = t.get();
    let e = t
        .exec(
            "project.set_locale",
            json!({"jurisdiction": "ZZ-99", "paper": "letter"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "unknown_jurisdiction");
    assert_eq!(t.get(), before);
    // Langue sans catalogue.
    let e = t
        .exec("project.set_locale", json!({"doc_language": "xx"}))
        .unwrap_err();
    assert_eq!(e.code, "unknown_language");
    // Valeurs mal formées.
    for bad in [
        json!({"jurisdiction": "fr"}),
        json!({"currency": "eur"}),
        json!({"locale": "FR_fr"}),
        json!({"units": "furlong"}),
        json!({"paper": "b5"}),
    ] {
        let e = t.exec("project.set_locale", bad.clone()).unwrap_err();
        assert_eq!(e.code, "invalid_input", "{bad}");
    }
    assert_eq!(t.get(), before);
}

#[test]
fn req06_annulation_restaure_le_profil_precedent() {
    let mut t = T::new(&["ca-qc"]);
    let before = t.get();
    t.set(json!({"paper": "a3"}));
    let middle = t.get();
    t.set(json!({"jurisdiction": "CA-QC"}));
    t.run("history.undo", json!({}));
    assert_eq!(t.get(), middle);
    t.run("history.undo", json!({}));
    assert_eq!(t.get(), before);
    let p = &t.ws.docs[&t.doc].project;
    assert_eq!((p.country.as_str(), p.language.as_str()), ("FR", "fr-FR"));
    t.run("history.redo", json!({}));
    t.run("history.redo", json!({}));
    assert_eq!(t.get()["jurisdiction"], "CA-QC");
    assert_eq!(t.ws.docs[&t.doc].project.country, "CA");
}

#[test]
fn req07_partie_francaise_et_commandes_reglementaires_inchangees() {
    let mut t = T::new(&[]);
    t.run(
        "project.regulatory.set",
        json!({"profile": "renovation", "reference_date": "2026-01-15"}),
    );
    let reg = t.run("project.regulatory.get", json!({}));
    assert_eq!(
        reg,
        json!({"profile": "renovation", "reference_date": "2026-01-15"})
    );
    assert_eq!(t.get()["regulatory"], reg);
    // Changer un champ du profil pays ne touche pas au profil réglementaire.
    t.set(json!({"paper": "a3"}));
    assert_eq!(t.run("project.regulatory.get", json!({})), reg);
}
