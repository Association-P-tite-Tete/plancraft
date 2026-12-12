//! Tests de la story S13.2 : propositions (création sur une copie, différences, application en un
//! groupe d'historique, refus, abandon, rejeu sur un projet modifié, annulation).
//! L'image de `proposal.preview` est testée avec le rendu (plancraft-render/tests/proposal.rs).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::confirm::{ConfirmMode, Confirmation, Request, INPUT_REQUIRED};
use plancraft_commands::proposal::diff;
use plancraft_commands::{registry, CommandError, Env, Origin, Registry, Workspace};
use plancraft_model::Project;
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

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    level: String,
    /// Cloison entre la cuisine et le séjour.
    partition: String,
}

impl T {
    /// Maison 8 × 6 m coupée en deux par une cloison (cuisine | séjour).
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        reg.execute(
            "wall.create",
            json!({"doc": doc, "level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
            &mut ws,
        )
        .unwrap();
        let partition = reg
            .execute(
                "partition.create",
                json!({"doc": doc, "level_id": level, "points": [[4000, 100], [4000, 5900]]}),
                &mut ws,
            )
            .unwrap()
            .output["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned();
        Self {
            reg,
            ws,
            doc,
            level,
            partition,
        }
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute_from(name, input, &mut self.ws, Origin::Mcp)
            .map(|o| o.output)
    }

    fn project(&self) -> Project {
        self.ws.docs[&self.doc].project.clone()
    }

    fn history_len(&self) -> usize {
        self.ws.docs[&self.doc].history.len()
    }

    /// Proposition « Ouvrir la cuisine sur le séjour » : supprime la cloison.
    fn open_kitchen(&mut self) -> String {
        let partition = self.partition.clone();
        self.run(
            "proposal.create",
            json!({
                "title": "Ouvrir la cuisine sur le séjour",
                "steps": [{"command": "wall.delete", "input": {"wall_id": partition}}],
            }),
        )
        .unwrap()["proposal_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn has_wall(p: &Project, id: &str) -> bool {
        p.levels
            .iter()
            .flat_map(|l| &l.walls)
            .any(|w| w.id.to_string() == id)
    }
}

#[test]
fn req01_proposition_sur_une_copie() {
    let mut t = T::new();
    let before = t.project();
    let ops = t.history_len();
    let id = t.open_kitchen();
    assert!(!id.is_empty());
    // Original intact : projet et historique.
    assert_eq!(t.project(), before);
    assert_eq!(t.history_len(), ops);
    let p = &t.ws.docs[&t.doc].proposals[&id];
    assert!(!T::has_wall(&p.project, &t.partition));
    assert!(T::has_wall(&p.base, &t.partition));
    // Aucun document de travail laissé ouvert.
    assert_eq!(t.ws.docs.len(), 1);
}

#[test]
fn req01_resultats_et_identifiants_gardes() {
    let mut t = T::new();
    let level = t.level.clone();
    let out = t
        .run(
            "proposal.create",
            json!({
                "title": "Placard",
                "steps": [{"command": "partition.create", "input": {"level_id": level, "points": [[1000, 100], [1000, 2000]]}}],
            }),
        )
        .unwrap();
    let created = out["results"][0]["wall_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let id = out["proposal_id"].as_str().unwrap().to_owned();
    assert!(!T::has_wall(&t.project(), &created));
    let r = t.run("proposal.apply", json!({"proposal_id": id})).unwrap();
    assert_eq!(r["applied"], 1);
    // L'objet créé dans la copie garde son identifiant à l'application.
    assert!(T::has_wall(&t.project(), &created));
}

#[test]
fn req02_differences() {
    let mut t = T::new();
    let id = t.open_kitchen();
    let p = t.ws.docs[&t.doc].proposals[&id].clone();
    let d = diff(&t.project(), &p.project);
    let removed: Vec<String> = d.removed.iter().map(|o| o.id.to_string()).collect();
    assert!(removed.contains(&t.partition), "{d:?}");
    let cloison = d.removed.iter().find(|o| o.id.to_string() == t.partition);
    assert_eq!(cloison.unwrap().category, "partition");
    assert!(d.added.iter().all(|o| o.category == "room"), "{d:?}");
    assert!(diff(&t.project(), &t.project()).is_empty());
}

#[test]
fn req04_une_operation_d_historique() {
    let mut t = T::new();
    let id = t.open_kitchen();
    let before = t.history_len();
    let r = t.run("proposal.apply", json!({"proposal_id": id})).unwrap();
    assert_eq!(r, json!({"applied": 1, "conflicts": []}));
    assert!(!T::has_wall(&t.project(), &t.partition));
    // Les étapes forment un seul groupe, au titre de la proposition, d'origine MCP.
    let list = t.run("history.list", json!({})).unwrap();
    let new: Vec<&Value> = list["ops"].as_array().unwrap()[before..].iter().collect();
    assert!(!new.is_empty());
    assert!(new.iter().all(|o| o["group"] == new[0]["group"]));
    assert!(new[0]["group"].is_object());
    assert_eq!(new[0]["group"]["label"], "Ouvrir la cuisine sur le séjour");
    assert!(new.iter().all(|o| o["origin"] == "mcp"));
    // La proposition appliquée disparaît.
    assert!(t.ws.docs[&t.doc].proposals.is_empty());
}

#[test]
fn req05_demande_avec_apercu() {
    let mut t = T::new();
    let id = t.open_kitchen();
    let before = t.project();
    t.ws.set_confirmation(Confirmation {
        mode: ConfirmMode::Ask,
        answers: Default::default(),
    });
    // Rendu factice : il note le projet qu'il montre (le projet proposé).
    let seen = Arc::new(std::sync::Mutex::new(None::<bool>));
    let s = seen.clone();
    let partition = t.partition.clone();
    t.ws.set_previewer(Some(Arc::new(move |ws: &Workspace, doc: &str, _| {
        *s.lock().unwrap() = Some(T::has_wall(&ws.docs[doc].project, &partition));
        Some("aperçu".into())
    })));
    let e = t
        .run("proposal.apply", json!({"proposal_id": id}))
        .unwrap_err();
    assert_eq!(e.code, INPUT_REQUIRED);
    let r = Request::from_error(&e).unwrap();
    assert_eq!(r.point, "apply");
    assert_eq!(r.default, "apply");
    assert_eq!(
        r.question_params["title"],
        "Ouvrir la cuisine sur le séjour"
    );
    assert_eq!(r.preview_png.as_deref(), Some("aperçu"));
    assert_eq!(
        *seen.lock().unwrap(),
        Some(false),
        "aperçu de la proposition"
    );
    assert_eq!(t.project(), before);
    // Réponse « appliquer » : la commande est relancée depuis le début.
    t.ws.set_confirmation(Confirmation {
        mode: ConfirmMode::Ask,
        answers: [("apply".to_owned(), "apply".to_owned())].into(),
    });
    let r = t.run("proposal.apply", json!({"proposal_id": id})).unwrap();
    assert_eq!(r["applied"], 1);
    assert!(!T::has_wall(&t.project(), &t.partition));
    // Le mode de validation de l'appelant est rendu tel quel.
    assert_eq!(t.ws.confirmation().mode, ConfirmMode::Ask);
}

#[test]
fn req06_refus() {
    let mut t = T::new();
    let id = t.open_kitchen();
    let before = t.project();
    let ops = t.history_len();
    t.ws.set_confirmation(Confirmation {
        mode: ConfirmMode::Ask,
        answers: [("apply".to_owned(), "decline".to_owned())].into(),
    });
    let e = t
        .run("proposal.apply", json!({"proposal_id": id}))
        .unwrap_err();
    assert_eq!(e.code, plancraft_commands::confirm::DECLINED);
    assert_eq!(t.project(), before);
    assert_eq!(t.history_len(), ops);
    assert!(t.ws.docs[&t.doc].proposals.contains_key(&id));
}

#[test]
fn req07_abandon() {
    let mut t = T::new();
    let id = t.open_kitchen();
    let before = t.project();
    assert_eq!(
        t.run("proposal.discard", json!({"proposal_id": id}))
            .unwrap(),
        json!({})
    );
    assert!(t.ws.docs[&t.doc].proposals.is_empty());
    assert_eq!(t.project(), before);
    for cmd in ["proposal.discard", "proposal.apply"] {
        let e = t.run(cmd, json!({"proposal_id": id})).unwrap_err();
        assert_eq!(e.code, "proposal_not_found", "{cmd}");
        assert_eq!(e.path, "/proposal_id");
    }
}

#[test]
fn req08_projet_modifie_rejeu() {
    let mut t = T::new();
    let id = t.open_kitchen();
    // Un mur ajouté entre la création et l'application : rejeu, aucun conflit.
    let level = t.level.clone();
    let added = t
        .run(
            "partition.create",
            json!({"level_id": level, "points": [[6000, 100], [6000, 3000]]}),
        )
        .unwrap()["wall_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let r = t.run("proposal.apply", json!({"proposal_id": id})).unwrap();
    assert_eq!(r["applied"], 1);
    let p = t.project();
    assert!(!T::has_wall(&p, &t.partition));
    assert!(T::has_wall(&p, &added));
}

#[test]
fn req08_conflits_signales() {
    let mut t = T::new();
    let partition = t.partition.clone();
    let id = t
        .run(
            "proposal.create",
            json!({
                "title": "Décaler la cloison",
                "steps": [{"command": "wall.update", "input": {"wall_id": partition, "start": [4500, 100], "end": [4500, 5900]}}],
            }),
        )
        .unwrap()["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned();
    // L'utilisateur modifie la même cloison entre-temps.
    t.run("wall.update", json!({"wall_id": partition, "height": 2400}))
        .unwrap();
    let r = t.run("proposal.apply", json!({"proposal_id": id})).unwrap();
    assert_eq!(r["applied"], 1);
    let conflicts = r["conflicts"].as_array().unwrap();
    assert!(
        conflicts.iter().any(|c| c["id"] == partition.as_str()),
        "{conflicts:?}"
    );
}

#[test]
fn req08_etape_impossible() {
    let mut t = T::new();
    let id = t.open_kitchen();
    // La cloison est supprimée entre-temps : la proposition ne s'applique plus.
    let partition = t.partition.clone();
    t.run("wall.delete", json!({"wall_id": partition})).unwrap();
    let before = t.project();
    let ops = t.history_len();
    let e = t
        .run("proposal.apply", json!({"proposal_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "proposal_conflict");
    assert_eq!(e.params["step"], 0);
    assert_eq!(e.params["command"], "wall.delete");
    assert_eq!(t.project(), before);
    assert_eq!(t.history_len(), ops);
    assert!(t.ws.docs[&t.doc].proposals.contains_key(&id));
}

#[test]
fn req09_annuler_retire_toute_la_proposition() {
    let mut t = T::new();
    let level = t.level.clone();
    let partition = t.partition.clone();
    let id = t
        .run(
            "proposal.create",
            json!({
                "title": "Réaménager",
                "steps": [
                    {"command": "wall.delete", "input": {"wall_id": partition}},
                    {"command": "partition.create", "input": {"level_id": level, "points": [[2000, 100], [2000, 5900]]}},
                ],
            }),
        )
        .unwrap()["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let before = t.project();
    t.run("proposal.apply", json!({"proposal_id": id})).unwrap();
    assert_ne!(t.project().levels, before.levels);
    t.run("history.undo", json!({})).unwrap();
    // Un seul Annuler : la cloison revient, la nouvelle disparaît.
    assert_eq!(t.project().levels, before.levels);
    assert!(T::has_wall(&t.project(), &t.partition));
    t.run("history.redo", json!({})).unwrap();
    assert!(!T::has_wall(&t.project(), &t.partition));
}

#[test]
fn etape_en_echec() {
    let mut t = T::new();
    let before = t.project();
    let e = t
        .run(
            "proposal.create",
            json!({
                "title": "Erreur",
                "steps": [
                    {"command": "wall.update", "input": {"wall_id": t.partition.clone(), "height": 2400}},
                    {"command": "wall.delete", "input": {"wall_id": "0193d2a0-0000-7000-8000-00000000dead"}},
                ],
            }),
        )
        .unwrap_err();
    assert_eq!(e.code, "step_failed");
    assert_eq!(e.params["step"], 1);
    assert_eq!(e.params["cause"], "wall_not_found");
    assert_eq!(e.path, "/steps/1");
    assert_eq!(t.project(), before);
    assert!(t.ws.docs[&t.doc].proposals.is_empty());
    assert_eq!(t.ws.docs.len(), 1);
    // Seules les commandes modifiantes sont admises.
    for cmd in ["project.new", "wall.list", "history.undo", "inconnue.cmd"] {
        let e = t
            .run(
                "proposal.create",
                json!({"title": "x", "steps": [{"command": cmd, "input": {}}]}),
            )
            .unwrap_err();
        assert_eq!(e.code, "step_failed", "{cmd}");
        assert!(
            ["step_not_allowed", "command_not_found"]
                .contains(&e.params["cause"].as_str().unwrap()),
            "{cmd} : {e:?}"
        );
    }
}

#[test]
fn proposition_non_enregistree_dans_le_fichier() {
    let mut t = T::new();
    t.open_kitchen();
    // Les propositions sont un état de session : le projet (format) ne change pas.
    let json = serde_json::to_value(t.project()).unwrap();
    assert!(json.get("proposals").is_none());
}
