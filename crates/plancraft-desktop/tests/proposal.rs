//! S14.13 : proposition en attente dans l'application (bandeau, aperçu, validation, retouche,
//! rejet, conflit) et champ de demande, pilotés comme le fait la coquille.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use plancraft_commands::assistant::{
    AssistantProvider, Brief, Conversation, Reply, ToolCall, ToolResult, Usage,
};
use plancraft_commands::proposal::ProposalSource;
use plancraft_commands::{CommandError, Env, Origin, SystemEnv};
use plancraft_desktop::proposal::BandState;
use plancraft_desktop::task::TaskState;
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use plancraft_render::interactive::{conflict_rgba, proposal_rgba};
use serde_json::{json, Value};

/// Un seul rendu à la fois (pilote logiciel sensible aux accès concurrents).
fn gpu() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct T {
    d: Desktop,
    dir: std::path::PathBuf,
    doc: String,
    level: Value,
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl T {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("plancraft-proposal-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let env = Arc::new(SystemEnv::with_data_dir(dir.join("donnees")));
        let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
        d.resize(800, 600);
        let doc = d.new_project("Maison").unwrap();
        let level = d.levels().unwrap()["active"].clone();
        Self { d, dir, doc, level }
    }

    fn wall(&mut self) -> Value {
        self.d
            .execute(
                "wall.create",
                json!({"doc": self.doc, "level_id": self.level, "thickness": 200,
                       "points": [[0, 0], [4000, 0]]}),
            )
            .unwrap()["wall_ids"][0]
            .clone()
    }

    fn partition(&self) -> Value {
        json!({"command": "partition.create", "input": {
            "level_id": self.level, "points": [[0, 1000], [2570, 1000]]}})
    }

    /// Proposition faite comme par un agent connecté en MCP : espace de travail partagé,
    /// origine `mcp`.
    fn by_agent(&mut self, steps: Value) -> String {
        let reg = plancraft_render::command::registry();
        let ws = self.d.shared_workspace();
        let mut ws = ws.lock().unwrap();
        reg.execute_from(
            "proposal.create",
            json!({"doc": self.doc, "title": "Proposition", "steps": steps}),
            &mut ws,
            Origin::Mcp,
        )
        .unwrap()
        .output["proposal_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn state(&self) -> BandState {
        self.d.proposal_state()
    }

    /// Nombre de pixels de la vue de couleur `rgba`, ou `None` sans adaptateur graphique.
    fn count(&mut self, rgba: [u8; 4]) -> Option<usize> {
        let img = match self.d.frame() {
            Ok(i) => i.expect("image"),
            Err(e)
                if e.code == "render_unavailable"
                    && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none() =>
            {
                eprintln!("rendu ignoré, aucun adaptateur : {e:?}");
                return None;
            }
            Err(e) => panic!("rendu : {e:?}"),
        };
        Some(img.rgba.chunks_exact(4).filter(|p| **p == rgba).count())
    }

    fn walls(&mut self) -> usize {
        let ws = self.d.shared_workspace();
        let ws = ws.lock().unwrap();
        ws.docs[&self.doc].project.levels[0].walls.len()
    }

    fn settled(&self) -> BandState {
        let limit = Instant::now() + Duration::from_secs(30);
        loop {
            let s = self.state();
            if !s.busy {
                return s;
            }
            assert!(Instant::now() < limit, "assistant sans réponse");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn provider(&self, replies: Vec<Reply>) -> Arc<Script> {
        let s = Arc::new(Script {
            replies: Mutex::new(replies),
            texts: Mutex::default(),
        });
        self.d
            .shared_workspace()
            .lock()
            .unwrap()
            .set_assistant(Some(Arc::new(Provider(s.clone()))));
        s
    }
}

/// Assistant simulé : rejoue ses réponses, garde les demandes reçues.
struct Script {
    replies: Mutex<Vec<Reply>>,
    texts: Mutex<Vec<String>>,
}
struct Provider(Arc<Script>);
struct Talk(Arc<Script>);
impl AssistantProvider for Provider {
    fn start(&self, brief: Brief) -> Box<dyn Conversation> {
        self.0.texts.lock().unwrap().push(brief.text);
        Box::new(Talk(self.0.clone()))
    }
}
impl Conversation for Talk {
    fn next(&mut self, _: &dyn Env, _: Vec<ToolResult>) -> Result<Reply, CommandError> {
        Ok(self.0.replies.lock().unwrap().remove(0))
    }
}

fn question(text: &str) -> Reply {
    Reply {
        text: text.to_owned(),
        ..Reply::default()
    }
}

fn creates(steps: Value) -> Reply {
    Reply {
        text: String::new(),
        calls: vec![ToolCall {
            id: "a".into(),
            name: "create_proposal".into(),
            input: json!({"title": "Cloison", "steps": steps}),
        }],
        usage: Some(Usage {
            input_tokens: 1200,
            output_tokens: 80,
        }),
    }
}

/// REQ-01, REQ-03, REQ-06 : aperçu tracé dans la vue, projet inchangé ; rejetée, l'aperçu part.
#[test]
fn req01_apercu_puis_req06_rejet() {
    let _g = gpu();
    let mut t = T::new("apercu");
    t.wall();
    t.d.fit().unwrap();
    let before = t.count(proposal_rgba());
    assert_eq!(t.state().height, 0.0);
    let step = t.partition();
    let id = t.by_agent(json!([step]));
    let outline =
        t.d.proposal_outline(serde_json::from_value(t.level.clone()).unwrap());
    let outline = outline.expect("aperçu");
    assert!(!outline.lines.is_empty());
    assert_eq!(outline.lengths.len(), 1);
    assert!((outline.lengths[0].1 - 2570.0).abs() < 1e-6);
    let shown = t.count(proposal_rgba());
    assert_eq!(t.walls(), 1, "projet inchangé");
    assert!(t.state().height > 0.0);

    t.d.discard_proposal(&id).unwrap();
    assert!(t.state().proposal.is_none());
    let after = t.count(proposal_rgba());
    if let (Some(b), Some(s), Some(a)) = (before, shown, after) {
        assert_eq!(b, 0, "rien de sélectionné");
        assert!(s > 100, "{s} pixels de proposition");
        assert_eq!(a, 0);
    }
}

/// REQ-02 : une ligne par commande, nom du registre, paramètres en mètres.
#[test]
fn req02_commandes_et_parametres_lisibles() {
    let mut t = T::new("liste");
    let wall = t.wall();
    let step = t.partition();
    t.by_agent(json!([
        step,
        {"command": "door.place", "input": {"wall_id": wall, "kind": "swing",
            "offset": 1000, "width": 830, "height": 2040}}
    ]));
    let card = t.state().proposal.unwrap();
    assert_eq!(card.source, ProposalSource::Agent);
    let names: Vec<_> = card.steps.iter().map(|s| s.command.as_str()).collect();
    assert_eq!(names, ["partition.create", "door.place"]);
    let text = |i: usize, name: &str| {
        let p = card.steps[i].params.iter().find(|p| p.name == name);
        p.unwrap_or_else(|| panic!("{name} : {:?}", card.steps[i]))
            .text
            .clone()
    };
    assert_eq!(text(0, "length"), "2,57 m");
    assert_eq!(text(0, "points"), "(0,00 m ; 1,00 m) (2,57 m ; 1,00 m)");
    assert_eq!(text(1, "width"), "0,83 m");
    assert_eq!(text(1, "kind"), "swing");
    for p in card.steps.iter().flat_map(|s| &s.params) {
        assert!(p.name != "doc" && p.name != "wall_id" && p.name != "wall_ids");
        assert!(!p.text.contains("null"), "{p:?}");
    }
}

/// REQ-04 : validée, la proposition s'applique et le journal la dit de l'assistant.
#[test]
fn req04_valider() {
    let mut t = T::new("valider");
    let step = t.partition();
    let id = t.by_agent(json!([step]));
    t.d.apply_proposal(&id).unwrap();
    assert_eq!(t.walls(), 1);
    assert!(t.state().proposal.is_none());
    let row = serde_json::to_value(&t.d.journal_rows(0, 1)[0]).unwrap();
    assert_eq!(row["origin"], "agent", "{row}");
    assert!(t
        .d
        .log_rows(0, 100)
        .iter()
        .any(|e| e.command == "proposal.apply"));
}

/// REQ-05 : longueur de 2,57 à 3,00 : nouvel aperçu à 3,00 m ; une valeur illisible est refusée
/// et l'aperçu reste.
#[test]
fn req05_modifier() {
    let mut t = T::new("modifier");
    let step = t.partition();
    let id = t.by_agent(json!([step]));
    let level = serde_json::from_value(t.level.clone()).unwrap();
    t.d.proposal_outline(level).unwrap();
    t.d.revise_proposal(&id, 0, "length", json!("3,00"))
        .unwrap();
    let card = t.state().proposal.unwrap();
    assert_ne!(card.id, id);
    assert_eq!((card.pending, card.source), (1, ProposalSource::Agent));
    assert_eq!(card.steps[0].params[0].text, "3,00 m");
    let o = t.d.proposal_outline(level).unwrap();
    assert!((o.lengths[0].1 - 3000.0).abs() < 1e-6);
    assert_eq!(t.walls(), 0);

    let e =
        t.d.revise_proposal(&card.id, 0, "length", json!("abc"))
            .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert!(e.message.contains("abc"), "{}", e.message);
    let e =
        t.d.revise_proposal(&card.id, 0, "height", json!("-1"))
            .unwrap_err();
    assert_eq!(e.code, "step_failed");
    assert_eq!(t.state().proposal.unwrap().id, card.id);
    t.d.revise_proposal(&card.id, 0, "height", json!("250,2 cm"))
        .unwrap();
    let card = t.state().proposal.unwrap();
    let height = card.steps[0].params.iter().find(|p| p.name == "height");
    let height = height.unwrap();
    assert_eq!(
        (&height.value, height.text.as_str()),
        (&json!(2502.0), "250,2 cm")
    );
}

/// REQ-09 : objet changé pendant l'attente : proposition gardée, objet surligné.
#[test]
fn req09_conflit() {
    let _g = gpu();
    let mut t = T::new("conflit");
    let wall = t.wall();
    t.d.fit().unwrap();
    let id = t.by_agent(json!([{"command": "door.place", "input": {"wall_id": wall,
        "kind": "swing", "offset": 1000, "width": 830, "height": 2040}}]));
    t.d.execute("wall.delete", json!({"doc": t.doc, "wall_id": wall}))
        .unwrap();
    assert_eq!(t.count(conflict_rgba()).unwrap_or(0), 0);
    let e = t.d.apply_proposal(&id).unwrap_err();
    assert_eq!(e.code, "proposal_conflict");
    let card = t.state().proposal.expect("proposition gardée");
    assert_eq!((card.id, card.conflicts), (id.clone(), 1));
    if let Some(n) = t.count(conflict_rgba()) {
        assert!(n > 100, "{n} pixels de conflit");
    }
    // Rejetée : plus de surlignage.
    t.d.discard_proposal(&id).unwrap();
    assert_eq!(t.count(conflict_rgba()).unwrap_or(0), 0);
}

/// REQ-08 : aucun assistant réglé : champ ouvert, erreur traduite, rien au projet.
#[test]
fn req08_assistant_absent() {
    let mut t = T::new("absent");
    t.d.open_ask(true);
    let s = t.state();
    assert!(s.open && s.available && s.assistant.is_none() && s.height > 0.0);
    t.d.ask("ajoute une porte").unwrap();
    let s = t.settled();
    let e = s.error.unwrap();
    assert_eq!(e.code, "assistant_not_configured");
    assert!(!e.message.starts_with("error-"));
    assert!(s.open);
    t.d.open_ask(false);
    assert!(t.state().error.is_none());
}

/// REQ-07, REQ-12 : question puis réponse, envoyées ensemble ; la proposition de l'assistant a
/// le même bandeau que celle d'un agent, origine à part.
#[test]
fn req07_question_puis_proposition() {
    let mut t = T::new("question");
    let step = t.partition();
    let script = t.provider(vec![question("Quelle longueur ?"), creates(json!([step]))]);
    t.d.open_ask(true);
    let generation = t.d.generation();
    t.d.ask("  ajoute une cloison ").unwrap();
    let s = t.settled();
    assert_eq!(s.question.as_deref(), Some("Quelle longueur ?"));
    assert!(s.proposal.is_none() && s.open);
    t.d.ask("2,57 m").unwrap();
    let s = t.settled();
    assert!(!s.open && s.question.is_none());
    let card = s.proposal.unwrap();
    assert_eq!(card.source, ProposalSource::Assistant);
    assert_eq!(card.steps[0].command, "partition.create");
    assert_eq!(t.walls(), 0);
    let sent = script.texts.lock().unwrap()[1].clone();
    for part in ["ajoute une cloison", "Quelle longueur ?", "2,57 m"] {
        assert!(sent.contains(part), "{sent}");
    }
    let limit = Instant::now() + Duration::from_secs(5);
    while t.d.generation() < generation + 2 && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(t.d.generation() >= generation + 2, "panneaux prévenus");
}

/// S08.6 : « Compléter l'électricité » se voit en tireté sur le plan avant d'être validé ; une
/// annulation retire toute la pose.
#[test]
fn completer_l_electricite() {
    let _gpu = gpu();
    let mut t = T::new("elec");
    t.d.execute(
        "wall.create",
        json!({"doc": t.doc, "level_id": t.level, "thickness": 200, "closed": true,
               "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]]}),
    )
    .unwrap();
    let rooms = json!({ "level_id": t.level, "phase": "project" });
    let room = t.d.ui_call("room.list", rooms).unwrap()["rooms"][0]["room_id"].clone();
    t.d.ui_call(
        "room.update",
        json!({ "room_id": room, "usage": "bedroom" }),
    )
    .unwrap();
    let devices = |t: &mut T| {
        let out = t.d.ui_call("elec.list", json!({})).unwrap();
        out["devices"].as_array().unwrap().len()
    };
    let steps = json!([{"command": "elec.autoplace", "input": {"room_ids": [room]}}]);
    let out =
        t.d.ui_call(
            "proposal.create",
            json!({"title": "Compléter l'électricité", "steps": steps}),
        )
        .unwrap();
    assert_eq!(out["results"][0]["placed"].as_array().unwrap().len(), 5);
    assert_eq!(devices(&mut t), 0, "rien n'est posé avant la validation");
    assert!(t.state().proposal.is_some(), "bandeau montré");
    t.d.ui_call("view.fit", json!({"view_id": "plan"})).unwrap();
    if let Some(n) = t.count(proposal_rgba()) {
        assert!(n > 20, "appareils proposés en tireté : {n}");
    }
    let id = out["proposal_id"].as_str().unwrap().to_owned();
    t.d.apply_proposal(&id).unwrap();
    assert_eq!(devices(&mut t), 5);
    t.d.ui_call("history.undo", json!({})).unwrap();
    assert_eq!(devices(&mut t), 0);
}

/// S14.25/REQ-14 : la consommation annoncée arrive au panneau et reste jusqu'à la suivante.
#[test]
fn s14_25_consommation_de_la_derniere_demande() {
    let mut t = T::new("consommation");
    assert_eq!(t.state().usage, None);
    let steps = json!([t.partition()]);
    t.provider(vec![creates(steps)]);
    t.d.ask("ajoute une cloison").unwrap();
    let s = t.settled();
    assert_eq!(
        s.usage,
        Some(json!({"input_tokens": 1200, "output_tokens": 80}))
    );
}

/// S14.25/REQ-11 : l'essai tourne en tâche et rend la cause de l'échec au panneau.
#[test]
fn s14_25_cause_de_l_echec() {
    let mut t = T::new("essai");
    t.provider(vec![question("Bonjour")]);
    let input = json!({"provider": "mistral", "api_key": "cle-de-test-01"});
    t.d.task_start("assistant.test", input).unwrap();
    let s = t.d.task_wait(30_000);
    assert_eq!(s.error.unwrap().code, "assistant_failed");
    assert_eq!(s.reason.as_deref(), Some("model"));
}

/// S14.25/REQ-11 : une panique du connecteur finit la demande ou la tâche en erreur ; la suite
/// marche sans redémarrer.
#[test]
fn s14_25_req11_panique_sans_blocage() {
    let _g = gpu();
    let mut t = T::new("panique");
    // Réponses épuisées : le fournisseur simulé panique.
    t.provider(vec![]);
    t.d.ask("cloison").unwrap();
    let s = t.settled();
    assert_eq!(s.error.expect("erreur montrée").code, "assistant_failed");

    t.provider(vec![]);
    t.d.task_start("assistant.test", json!({"provider": "mistral"}))
        .unwrap();
    let limit = Instant::now() + Duration::from_secs(30);
    let status = loop {
        let s = t.d.task_status();
        if s.state != TaskState::Running {
            break s;
        }
        assert!(Instant::now() < limit, "tâche sans fin");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(status.state, TaskState::Failed);

    t.provider(vec![question("Quelle pièce ?")]);
    t.d.ask("cloison").unwrap();
    assert_eq!(t.settled().question.as_deref(), Some("Quelle pièce ?"));
}
