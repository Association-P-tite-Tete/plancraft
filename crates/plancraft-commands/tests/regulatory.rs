//! Tests de la story S18.9 : profil réglementaire et date de référence du projet (tableau
//! « Vérification »), au niveau des commandes (CLI, MCP).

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
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": "FR"}),
                &mut ws,
            )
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
    fn get(&mut self) -> Value {
        self.run("project.regulatory.get", json!({}))
    }
}

#[test]
fn req01_profil_enregistre() {
    let mut t = T::new();
    let out = t.run("project.regulatory.set", json!({"profile": "renovation"}));
    assert_eq!(
        out,
        json!({"profile": "renovation", "reference_date": "2026-12-07"})
    );
    assert_eq!(t.get()["profile"], "renovation");
    // Enregistré dans le fichier du projet.
    let bytes = plancraft_model::write_project(&t.ws.docs[&t.doc].project);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["info"]["regulatory"], json!({"profile": "renovation"}));
    // Les quatre profils de la liste sont acceptés.
    for p in ["new_sale", "new_own", "renovation", "rental"] {
        assert_eq!(
            t.run("project.regulatory.set", json!({"profile": p}))["profile"],
            p
        );
    }
}

#[test]
fn req02_nouveau_projet_date_du_jour() {
    let mut t = T::new();
    assert_eq!(t.get(), json!({"reference_date": "2026-12-07"}));
    let out = t.run(
        "project.regulatory.set",
        json!({"reference_date": "2022-06-01"}),
    );
    assert_eq!(out, json!({"reference_date": "2022-06-01"}));
    // `null` : retour au jour de création.
    let out = t.run("project.regulatory.set", json!({"reference_date": null}));
    assert_eq!(out["reference_date"], "2026-12-07");
}

/// Pièce sous un plafond plat, pour lire le seuil de hauteur du référentiel.
fn room(t: &mut T) -> Value {
    let l0 = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
    );
    t.run("room.list", json!({}))["rooms"][0]["room_id"].clone()
}

#[test]
fn req03_regles_lues_a_la_date_de_reference() {
    let mut t = T::new();
    let room = room(&mut t);
    // Date du jour : version de 2021 de la surface habitable.
    let out = t.run("ceiling.below", json!({"room_id": room}));
    assert_eq!(out["rule_id"], "fr.surface.habitable");
    assert_eq!(out["threshold"], json!(1800.0));
    // Avant le 1er juillet 2021, le pack n'a pas de version : jamais de valeur par défaut. La
    // date de référence remplace donc bien la date du jour (ou de modification).
    t.run(
        "project.regulatory.set",
        json!({"reference_date": "2021-06-30"}),
    );
    let e = t
        .exec("ceiling.below", json!({"room_id": room}))
        .unwrap_err();
    assert_eq!(e.code, "rule_missing_for_country");
    assert_eq!(e.params["date"], "2021-06-30");
    t.run(
        "project.regulatory.set",
        json!({"reference_date": "2021-07-01"}),
    );
    assert_eq!(
        t.run("ceiling.below", json!({"room_id": room}))["threshold"],
        json!(1800.0)
    );
}

#[test]
fn req05_sans_profil_avertissement() {
    let mut t = T::new();
    let out = t.run("rules.check", json!({}));
    assert_eq!(
        out["warnings"],
        json!([{"code": "profile_missing"}, {"code": "nothing_evaluated"}]),
        "{out}"
    );
    t.run("project.regulatory.set", json!({"profile": "renovation"}));
    let out = t.run("rules.check", json!({}));
    // Projet vide : rien à comparer aux règles, sans autre avertissement (#570).
    assert_eq!(out["warnings"], json!([{"code": "nothing_evaluated"}]));
    // Message traduit de l'avertissement.
    let fr =
        plancraft_commands::i18n::translate("fr", "warning-profile-missing", &Default::default());
    assert!(fr.contains("profil réglementaire"), "{fr}");
}

#[test]
fn req07_profil_invalide_refuse() {
    let mut t = T::new();
    t.run("project.regulatory.set", json!({"profile": "rental"}));
    let e = t
        .exec("project.regulatory.set", json!({"profile": "office"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_profile");
    assert_eq!(e.path, "/profile");
    assert!(e.message("fr").contains("office"));
    assert!(e.message("en").contains("new_sale"));
    // Rien n'a changé.
    assert_eq!(t.get()["profile"], "rental");
    for d in [
        "2022-13-01",
        "2023-02-29",
        "2022-6-1",
        "hier",
        "2022-06-01T00:00:00Z",
    ] {
        let e = t
            .exec("project.regulatory.set", json!({"reference_date": d}))
            .unwrap_err();
        assert_eq!(e.code, "invalid_date", "{d}");
        assert_eq!(e.path, "/reference_date");
    }
    // 2024 est bissextile.
    t.run(
        "project.regulatory.set",
        json!({"reference_date": "2024-02-29"}),
    );
}

#[test]
fn req08_annulation_en_une_etape() {
    let mut t = T::new();
    t.run("project.regulatory.set", json!({"profile": "renovation"}));
    t.run(
        "project.regulatory.set",
        json!({"profile": "new_sale", "reference_date": "2022-06-01"}),
    );
    t.run("history.undo", json!({}));
    assert_eq!(
        t.get(),
        json!({"profile": "renovation", "reference_date": "2026-12-07"})
    );
    t.run("history.undo", json!({}));
    assert_eq!(t.get(), json!({"reference_date": "2026-12-07"}));
    assert!(t.ws.docs[&t.doc].project.info.regulatory.is_empty());
    t.run("history.redo", json!({}));
    assert_eq!(t.get()["profile"], "renovation");
}
