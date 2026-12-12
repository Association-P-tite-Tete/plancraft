//! S02.7 : validation par l'utilisateur, côté registre (`Workspace::ask`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::confirm::{ConfirmMode, Confirmation, Request, DECLINED, INPUT_REQUIRED};
use plancraft_commands::{registry, Env, Registry, Workspace};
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
}

/// Type de mur de la bibliothèque française à couche porteuse.
const PORTEUR: &str = "0193d2a0-0000-7000-8000-000000000001";

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl T {
    fn new() -> Self {
        let mut reg = registry();
        plancraft_commands::testing::register(&mut reg).unwrap();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, doc }
    }

    fn ask_mode(&mut self, answers: &[(&str, &str)]) {
        self.ws.set_confirmation(Confirmation {
            mode: ConfirmMode::Ask,
            answers: answers
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect::<BTreeMap<_, _>>(),
        });
    }

    fn run(&mut self, name: &str, input: Value) -> Result<Value, plancraft_commands::CommandError> {
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn name(&self) -> String {
        self.ws.docs[&self.doc].project.name.clone()
    }

    /// Mur porteur sur le premier niveau ; rend son identifiant.
    fn bearing_wall(&mut self) -> String {
        let doc = self.doc.clone();
        let level = self.ws.docs[&doc].project.levels[0].id.to_string();
        let id = self
            .run(
                "wall.create",
                json!({"doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]]}),
            )
            .unwrap()["wall_ids"][0]
            .clone();
        self.run(
            "wall.set_type",
            json!({"doc": doc, "wall_ids": [id], "walltype_id": PORTEUR}),
        )
        .unwrap();
        id.as_str().unwrap().to_owned()
    }

    fn walls(&self) -> usize {
        self.ws.docs[&self.doc].project.levels[0].walls.len()
    }
}

/// REQ-08 : `command.describe` publie les points de validation.
#[test]
fn req08_points_declares() {
    let mut t = T::new();
    let d = t
        .run("command.describe", json!({"name": "wall.delete"}))
        .unwrap();
    let c = &d["confirms"][0];
    assert_eq!(c["id"], "delete_load_bearing");
    assert_eq!(c["default"], "delete");
    assert_eq!(c["preview"], true);
    assert_eq!(c["choices"][1]["id"], "keep");
    assert!(d["errors"]
        .as_array()
        .unwrap()
        .contains(&json!("confirmation_declined")));
    // Une commande sans validation n'en déclare pas.
    let d = t
        .run("command.describe", json!({"name": "wall.create"}))
        .unwrap();
    assert_eq!(d["confirms"], json!([]));
}

/// REQ-01, REQ-06 : sans réponse, demande et projet inchangé ; « non » : refus, projet inchangé.
#[test]
fn req01_req06_demande_puis_refus() {
    let mut t = T::new();
    t.ask_mode(&[]);
    let doc = t.doc.clone();
    let e = t
        .run("test.confirm", json!({"doc": doc, "name": "Villa"}))
        .unwrap_err();
    assert_eq!(e.code, INPUT_REQUIRED);
    let r = Request::from_error(&e).unwrap();
    assert_eq!(r.point, "apply");
    assert_eq!(r.question_key, "confirm-test-apply");
    assert_eq!(r.question_params["name"], "Villa");
    assert_eq!(r.default, "yes");
    assert_eq!(r.choices.len(), 2);
    // Pas de rendu branché : pas d'aperçu.
    assert!(r.preview_png.is_none());
    assert_eq!(t.name(), "Maison");
    t.ask_mode(&[("apply", "no")]);
    let e = t
        .run("test.confirm", json!({"doc": doc, "name": "Villa"}))
        .unwrap_err();
    assert_eq!(e.code, DECLINED);
    assert_eq!(t.name(), "Maison");
}

/// REQ-03 : la commande rejouée avec la réponse aboutit ; une réponse inconnue est refusée.
#[test]
fn req03_reprise_avec_reponse() {
    let mut t = T::new();
    let doc = t.doc.clone();
    t.ask_mode(&[("apply", "peut-etre")]);
    let e = t
        .run("test.confirm", json!({"doc": doc, "name": "Villa"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    t.ask_mode(&[("apply", "yes")]);
    let out = t
        .run("test.confirm", json!({"doc": doc, "name": "Villa"}))
        .unwrap();
    assert_eq!(out["choice"], "yes");
    assert_eq!(t.name(), "Villa");
}

/// REQ-02 : l'aperçu est rendu par le rendu branché, sur le projet tel que proposé.
#[test]
fn req02_apercu_du_projet_propose() {
    let mut t = T::new();
    let seen = Arc::new(std::sync::Mutex::new(String::new()));
    let s = seen.clone();
    t.ws.set_previewer(Some(Arc::new(move |ws: &Workspace, doc: &str, _| {
        *s.lock().unwrap() = ws.docs[doc].project.name.clone();
        Some("aGVsbG8=".to_owned())
    })));
    t.ask_mode(&[]);
    let doc = t.doc.clone();
    let e = t
        .run("test.confirm", json!({"doc": doc, "name": "Villa"}))
        .unwrap_err();
    let r = Request::from_error(&e).unwrap();
    assert_eq!(r.preview_png.as_deref(), Some("aGVsbG8="));
    // L'aperçu montre la proposition, le projet n'a pas changé.
    assert_eq!(*seen.lock().unwrap(), "Villa");
    assert_eq!(t.name(), "Maison");
}

/// REQ-09 : en mode automatique (défaut des appels directs), le choix par défaut s'applique.
#[test]
fn req09_mode_automatique() {
    let mut t = T::new();
    let doc = t.doc.clone();
    let out = t
        .run("test.confirm", json!({"doc": doc, "name": "Villa"}))
        .unwrap();
    assert_eq!(out["choice"], "yes");
    assert_eq!(t.name(), "Villa");
}

/// Suppression d'un mur porteur : demande avec le nombre de murs, « garder » le laisse en place,
/// « supprimer » l'enlève ; un mur sans type ne demande rien.
#[test]
fn mur_porteur_demande_validation() {
    let mut t = T::new();
    let id = t.bearing_wall();
    let doc = t.doc.clone();
    t.ask_mode(&[]);
    let e = t
        .run("wall.delete", json!({"doc": doc, "wall_id": id}))
        .unwrap_err();
    let r = Request::from_error(&e).unwrap();
    assert_eq!(r.point, "delete_load_bearing");
    assert_eq!(r.question_params["count"], 1);
    assert_eq!(t.walls(), 1);
    t.ask_mode(&[("delete_load_bearing", "keep")]);
    assert_eq!(
        t.run("wall.delete", json!({"doc": doc, "wall_id": id}))
            .unwrap_err()
            .code,
        DECLINED
    );
    assert_eq!(t.walls(), 1);
    t.ask_mode(&[("delete_load_bearing", "delete")]);
    t.run("wall.delete", json!({"doc": doc, "wall_id": id}))
        .unwrap();
    assert_eq!(t.walls(), 0);
    // Rétablir et annuler ne redemandent rien, même en mode demande.
    t.ask_mode(&[]);
    t.run("history.undo", json!({"doc": doc})).unwrap();
    assert_eq!(t.walls(), 1);
    t.run("history.redo", json!({"doc": doc})).unwrap();
    assert_eq!(t.walls(), 0);
    // Mur simple (sans type) : pas de demande.
    let level = t.ws.docs[&doc].project.levels[0].id.to_string();
    let simple = t
        .run(
            "wall.create",
            json!({"doc": doc, "level_id": level, "points": [[0, 0], [0, 3000]]}),
        )
        .unwrap()["wall_ids"][0]
        .clone();
    t.run("wall.delete", json!({"doc": doc, "wall_id": simple}))
        .unwrap();
}
