//! Tests de la story S14.13 : `assistant.ask`, `assistant.configure`, origine, recréation et
//! conflits des propositions. Aucun appel réseau : le fournisseur ou le service est simulé.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::assistant::{
    ask_shared, offered, AssistantProvider, Brief, Conversation, Reply, ToolCall, ToolResult,
};
use plancraft_commands::proposal::{conflicting, recreate, ProposalSource};
use plancraft_commands::Kind;
use plancraft_commands::{
    registry, CommandError, Env, HttpRequest, HttpResponse, IoError, Origin, Registry, Workspace,
};
use serde_json::{json, Value};

const KEY: &str = "sk-cle-de-test-0123456789";

/// Requête reçue : adresse, en-têtes, corps.
type Sent = (String, Vec<(String, String)>, Value);

/// Hôte simulé : stockage, trousseau et service en ligne en mémoire.
#[derive(Default)]
struct Host {
    counter: AtomicU64,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
    secrets: Mutex<BTreeMap<String, String>>,
    no_keychain: bool,
    /// Réponses du service, dans l'ordre.
    replies: Mutex<VecDeque<(u16, Value)>>,
    /// Requêtes reçues.
    sent: Mutex<Vec<Sent>>,
}

fn unavailable(name: &str) -> IoError {
    IoError {
        code: "io_error",
        path: name.to_owned(),
        detail: "aucun trousseau".to_owned(),
    }
}

impl Env for Host {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.counter.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data.lock().unwrap().insert(key.into(), bytes.into());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        let data = self.data.lock().unwrap();
        data.get(key)
            .cloned()
            .ok_or_else(|| IoError::unsupported(key))
    }
    fn secret_get(&self, name: &str) -> Result<Option<String>, IoError> {
        Ok(self.secrets.lock().unwrap().get(name).cloned())
    }
    fn secret_set(&self, name: &str, value: &str) -> Result<(), IoError> {
        if self.no_keychain {
            return Err(unavailable(name));
        }
        self.secrets
            .lock()
            .unwrap()
            .insert(name.into(), value.into());
        Ok(())
    }
    fn secret_delete(&self, name: &str) -> Result<(), IoError> {
        self.secrets.lock().unwrap().remove(name);
        Ok(())
    }
    fn http_send(&self, r: &HttpRequest) -> Result<HttpResponse, IoError> {
        let body = r.body.as_ref().map_or(Value::Null, |b| {
            serde_json::from_slice(b).expect("corps JSON")
        });
        let headers = r
            .headers
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect();
        self.sent
            .lock()
            .unwrap()
            .push((r.url.clone(), headers, body));
        let (status, v) = self
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| unavailable(&r.url))?;
        Ok(HttpResponse {
            status,
            body: v.to_string().into_bytes(),
        })
    }
}

/// Assistant simulé : rejoue des réponses et garde ce qu'il reçoit.
#[derive(Default)]
struct Script {
    replies: Mutex<VecDeque<Reply>>,
    briefs: Mutex<Vec<Brief>>,
    results: Mutex<Vec<ToolResult>>,
}
struct Talk(Arc<Script>);
struct Provider(Arc<Script>);
impl AssistantProvider for Provider {
    fn start(&self, brief: Brief) -> Box<dyn Conversation> {
        self.0.briefs.lock().unwrap().push(brief);
        Box::new(Talk(self.0.clone()))
    }
}
impl Conversation for Talk {
    fn next(&mut self, _: &dyn Env, results: Vec<ToolResult>) -> Result<Reply, CommandError> {
        self.0.results.lock().unwrap().extend(results);
        Ok(self
            .0
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .expect("réponse prévue"))
    }
}

fn tool(name: &str, input: Value) -> Reply {
    Reply {
        text: String::new(),
        calls: vec![ToolCall {
            id: format!("appel-{name}"),
            name: name.to_owned(),
            input,
        }],
        usage: None,
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    host: Arc<Host>,
    doc: String,
    level: String,
}

impl T {
    fn new() -> Self {
        Self::on(Host::default())
    }

    fn on(host: Host) -> Self {
        let host = Arc::new(host);
        let reg = registry();
        let mut ws = Workspace::new(host.clone());
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            host,
            doc,
            level,
        }
    }

    fn script(&mut self, replies: Vec<Reply>) -> Arc<Script> {
        let s = Arc::new(Script {
            replies: Mutex::new(replies.into()),
            ..Default::default()
        });
        self.ws.set_assistant(Some(Arc::new(Provider(s.clone()))));
        s
    }

    fn run(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ask(&mut self, text: &str) -> Result<Value, CommandError> {
        let doc = self.doc.clone();
        self.run("assistant.ask", json!({"doc": doc, "text": text}))
    }

    /// Étape « cloison droite de `len` mm ».
    fn partition(&self, len: f64) -> Value {
        json!({"command": "partition.create", "input": {
            "level_id": self.level, "points": [[0, 0], [len, 0]]}})
    }

    fn proposal(&self, id: &Value) -> &plancraft_commands::proposal::Proposal {
        &self.ws.docs[&self.doc].proposals[id.as_str().unwrap()]
    }
}

/// REQ-07 : une demande rend une proposition ; projet et historique ne changent pas.
#[test]
fn req07_une_demande_rend_une_proposition() {
    let mut t = T::new();
    let steps = json!([t.partition(2570.0)]);
    let s = t.script(vec![
        tool(
            "describe_commands",
            json!({"names": ["partition.create", "project.save"]}),
        ),
        tool("read_project", json!({"command": "project.describe"})),
        tool(
            "create_proposal",
            json!({"title": "Cloison", "steps": steps}),
        ),
    ]);
    let before = t.ws.docs[&t.doc].clone();
    let out = t.ask("ajoute une cloison").unwrap();
    assert!(out.get("question").is_none());
    let after = &t.ws.docs[&t.doc];
    assert_eq!(after.project, before.project);
    assert_eq!(after.history.len(), before.history.len());
    assert_eq!(after.save_state, before.save_state);
    let p = t.proposal(&out["proposal_id"]);
    assert_eq!(p.source, ProposalSource::Assistant);
    assert_eq!(p.request.as_deref(), Some("ajoute une cloison"));
    assert_eq!(p.project.levels[0].walls.len(), 1);

    // Le modèle reçoit la demande, le niveau actif, et le catalogue comme seul moyen d'agir.
    let brief = s.briefs.lock().unwrap()[0].clone();
    assert!(brief.text.contains("ajoute une cloison") && brief.text.contains(&t.level));
    assert!(brief.system.contains("partition.create") && !brief.system.contains("project.save"));
    let results = s.results.lock().unwrap();
    assert!(results[0].content.contains("level_id"));
    assert!(
        results[0].content.contains("command_not_found"),
        "project.save"
    );
    assert!(results.iter().all(|r| !r.is_error));
}

/// REQ-07 : question de précision ; aucune proposition.
#[test]
fn req07_une_question_de_precision() {
    let mut t = T::new();
    t.script(vec![Reply {
        text: " Entre quelles pièces ? ".into(),
        ..Reply::default()
    }]);
    let out = t.ask("ajoute une cloison").unwrap();
    assert_eq!(out, json!({"question": "Entre quelles pièces ?"}));
    assert!(t.ws.docs[&t.doc].proposals.is_empty());
}

/// REQ-07 : l'assistant ne peut ni modifier directement, ni toucher aux fichiers ou au réseau,
/// même s'il le demande ; une étape refusée lui rend l'erreur, il se corrige.
#[test]
fn req07_les_appels_interdits_sont_refuses() {
    let mut t = T::new();
    let ok = json!([t.partition(1000.0)]);
    let bad = json!([t.partition(0.0)]);
    let hidden = json!([{"command": "command.sequence", "input": {"steps": [t.partition(500.0)]}}]);
    let s = t.script(vec![
        tool("read_project", json!({"command": "wall.create", "input": {}})),
        tool("read_project", json!({"command": "export.ifc", "input": {"path": "/tmp/x.ifc"}})),
        tool("read_project", json!({"command": "proposal.apply", "input": {}})),
        tool(
            "create_proposal",
            json!({"title": "Fichier", "steps": [{"command": "asset.add", "input": {"path": "/etc/hostname"}}]}),
        ),
        tool("create_proposal", json!({"title": "Suite", "steps": hidden})),
        tool("autre", json!({})),
        tool("create_proposal", json!({"title": "Trop court", "steps": bad})),
        tool("create_proposal", json!({"title": "Bon", "steps": ok})),
    ]);
    let before = t.ws.docs[&t.doc].project.clone();
    let out = t.ask("fais tout").unwrap();
    assert_eq!(t.proposal(&out["proposal_id"]).title, "Bon");
    assert_eq!(t.ws.docs[&t.doc].proposals.len(), 1);
    assert_eq!(t.ws.docs[&t.doc].project, before);
    let results = s.results.lock().unwrap();
    assert_eq!(results.len(), 7);
    assert!(results.iter().all(|r| r.is_error));
    assert!(results[6].content.contains("step_failed"));
}

/// INV-2 : tout ce qui est offert est une commande du registre, en lecture ou en écriture, sans
/// chemin de fichier ni commande longue.
#[test]
fn les_commandes_offertes_restent_dans_le_document() {
    let reg = registry();
    let names: Vec<_> = reg
        .names()
        .into_iter()
        .filter(|n| offered(&reg, n).is_some())
        .collect();
    assert!(names.len() > 200, "{}", names.len());
    for n in &names {
        assert_ne!(offered(&reg, n), Some(Kind::Session), "{n}");
        assert!(!reg.is_long_running(n), "{n}");
        let schema = reg.input_schema(n).unwrap()["properties"].to_string();
        assert!(!schema.contains("\"path\":"), "{n}");
    }
    for n in [
        "prefs.get",
        "recovery.list",
        "cadastre.search",
        "bcf.export",
    ] {
        assert_eq!(offered(&reg, n), None, "{n}");
    }
}

/// REQ-08 : aucun assistant réglé.
#[test]
fn req08_assistant_absent() {
    let mut t = T::new();
    assert_eq!(
        t.ask("ajoute une porte").unwrap_err().code,
        "assistant_not_configured"
    );
    // Réglé sans clé : toujours absent.
    let out = t
        .run("assistant.configure", json!({"provider": "anthropic"}))
        .unwrap();
    assert_eq!(out["configured"], false);
    assert_eq!(
        t.ask("ajoute une porte").unwrap_err().code,
        "assistant_not_configured"
    );
    let e = t
        .run("assistant.configure", json!({"provider": "inconnu"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-11 : clé au trousseau, absente du projet, des préférences, des journaux et des erreurs.
#[test]
fn req11_cle_au_trousseau_seulement() {
    let mut t = T::new();
    let out = t
        .run(
            "assistant.configure",
            json!({"provider": "anthropic", "api_key": KEY}),
        )
        .unwrap();
    assert_eq!(
        out,
        json!({"provider": "anthropic", "model": "auto", "configured": true})
    );
    assert_eq!(t.host.secrets.lock().unwrap()["assistant.anthropic"], KEY);
    for (k, v) in t.host.data.lock().unwrap().iter() {
        assert!(!String::from_utf8_lossy(v).contains(KEY), "{k}");
    }
    let d = &t.ws.docs[&t.doc];
    assert!(!serde_json::to_string(&d.project).unwrap().contains(KEY));
    let ops = d.history.ops(t.ws.env()).unwrap();
    assert!(!format!("{ops:?}").contains(KEY));
    // Modèle changé sans redonner la clé, puis clé retirée.
    let out = t
        .run(
            "assistant.configure",
            json!({"provider": "anthropic", "model": "choisi"}),
        )
        .unwrap();
    assert_eq!(
        (&out["model"], &out["configured"]),
        (&json!("choisi"), &json!(true))
    );
    let out = t
        .run(
            "assistant.configure",
            json!({"provider": "anthropic", "api_key": ""}),
        )
        .unwrap();
    assert_eq!(
        (&out["model"], &out["configured"]),
        (&json!("choisi"), &json!(false))
    );
    assert!(t.host.secrets.lock().unwrap().is_empty());
}

#[test]
fn req11_trousseau_indisponible() {
    let mut t = T::on(Host {
        no_keychain: true,
        ..Default::default()
    });
    let e = t
        .run(
            "assistant.configure",
            json!({"provider": "anthropic", "api_key": KEY}),
        )
        .unwrap_err();
    assert_eq!(e.code, "keychain_unavailable");
    assert!(!format!("{e:?}").contains(KEY));
    assert!(t.host.data.lock().unwrap().is_empty());
}

/// Connecteur : modèle automatique, clé en en-tête, réponses renvoyées telles quelles.
#[test]
fn connecteur_echange_complet() {
    let mut t = T::new();
    t.run(
        "assistant.configure",
        json!({"provider": "anthropic", "api_key": KEY}),
    )
    .unwrap();
    let thinking = json!({"type": "thinking", "thinking": "", "signature": "abc"});
    let read = json!({"type": "tool_use", "id": "t1", "name": "read_project",
        "input": {"command": "wall.list"}});
    let create = json!({"type": "tool_use", "id": "t2", "name": "create_proposal",
        "input": {"title": "Cloison", "steps": [t.partition(2000.0)]}});
    t.host.replies.lock().unwrap().extend([
        (
            200,
            json!({"data": [{"id": "autre-9"}, {"id": "gamme-opus-b"}, {"id": "gamme-opus-a"}]}),
        ),
        (
            200,
            json!({"stop_reason": "tool_use", "content": [thinking, read]}),
        ),
        (200, json!({"stop_reason": "tool_use", "content": [create]})),
    ]);
    let out = t.ask("ajoute une cloison").unwrap();
    assert!(out["proposal_id"].is_string());
    let sent = t.host.sent.lock().unwrap();
    assert_eq!(sent.len(), 3);
    for (url, headers, body) in sent.iter() {
        assert!(url.starts_with("https://api.anthropic.com/v1/"), "{url}");
        assert!(headers.contains(&("x-api-key".into(), KEY.into())));
        assert!(!url.contains(KEY) && !body.to_string().contains(KEY));
    }
    assert_eq!(sent[1].2["model"], "gamme-opus-b");
    assert_eq!(sent[1].2["tools"].as_array().unwrap().len(), 3);
    let messages = &sent[2].2["messages"];
    assert_eq!(messages[0], sent[1].2["messages"][0]);
    assert_eq!(messages[1]["content"], json!([thinking, read]));
    assert_eq!(messages[2]["content"][0]["tool_use_id"], "t1");
}

/// Erreurs du fournisseur : `assistant_failed`, sans la clé.
#[test]
fn connecteur_erreurs() {
    let error = |m: &str| json!({"error": {"type": "x", "message": m}});
    let cases = [
        (401, error("invalid key"), "auth"),
        (429, error("slow down"), "rate_limited"),
        (500, json!(null), "provider"),
        (400, error("Your credit balance is too low"), "billing"),
        (404, error("model: m"), "model"),
        (400, error("prompt is too long: 9 tokens"), "context"),
        (302, json!(null), "network"),
        (
            200,
            json!({"stop_reason": "refusal", "content": []}),
            "refused",
        ),
        (
            200,
            json!({"stop_reason": "max_tokens", "content": []}),
            "too_long",
        ),
        (
            200,
            json!({"stop_reason": "end_turn", "content": []}),
            "provider",
        ),
    ];
    for (status, body, reason) in cases {
        let mut t = T::new();
        t.run(
            "assistant.configure",
            json!({"provider": "anthropic", "api_key": KEY, "model": "m"}),
        )
        .unwrap();
        t.host.replies.lock().unwrap().push_back((status, body));
        let e = t.ask("ajoute une cloison").unwrap_err();
        assert_eq!(
            (e.code.as_str(), &e.params["reason"]),
            ("assistant_failed", &json!(reason))
        );
        assert!(!format!("{e:?}").contains(KEY));
        // Service injoignable.
        assert_eq!(t.ask("encore").unwrap_err().params["reason"], "network");
    }
}

/// La demande tourne hors du verrou : un fournisseur qui utilise l'espace de travail partagé
/// pendant l'échange n'est pas bloqué, et la proposition rejoint le document.
#[test]
fn demande_sans_bloquer_l_espace_de_travail() {
    struct Busy(Arc<Mutex<Workspace>>, Value);
    struct BusyTalk(Arc<Mutex<Workspace>>, Value);
    impl AssistantProvider for Busy {
        fn start(&self, _: Brief) -> Box<dyn Conversation> {
            Box::new(BusyTalk(self.0.clone(), self.1.clone()))
        }
    }
    impl Conversation for BusyTalk {
        fn next(&mut self, _: &dyn Env, _: Vec<ToolResult>) -> Result<Reply, CommandError> {
            assert!(self.0.try_lock().is_ok(), "espace de travail verrouillé");
            Ok(tool(
                "create_proposal",
                json!({"title": "P", "steps": [self.1]}),
            ))
        }
    }
    let t = T::new();
    let step = t.partition(1000.0);
    let shared = Arc::new(Mutex::new(t.ws));
    let provider = Arc::new(Busy(shared.clone(), step));
    shared.lock().unwrap().set_assistant(Some(provider));
    let input = json!({"doc": t.doc, "text": "une cloison"});
    let out = ask_shared(&t.reg, &shared, input, Origin::Ui, None).unwrap();
    let ws = shared.lock().unwrap();
    assert!(ws.docs[&t.doc]
        .proposals
        .contains_key(out["proposal_id"].as_str().unwrap()));
    ws.assistant().expect("fournisseur gardé");
}

/// REQ-04, REQ-12 : proposition d'un agent ou de l'assistant appliquée par un clic de
/// l'utilisateur : origine `mcp` dans l'historique ; celle de l'utilisateur garde la sienne.
#[test]
fn req04_origine_dans_l_historique() {
    for (from, expected, source) in [
        (Origin::Mcp, Origin::Mcp, ProposalSource::Agent),
        (Origin::Ui, Origin::Ui, ProposalSource::User),
    ] {
        let mut t = T::new();
        let input = json!({"doc": t.doc, "title": "Cloison", "steps": [t.partition(2570.0)]});
        let id = t
            .reg
            .execute_from("proposal.create", input, &mut t.ws, from)
            .unwrap()
            .output["proposal_id"]
            .clone();
        assert_eq!(t.proposal(&id).source, source);
        t.run("proposal.apply", json!({"doc": t.doc, "proposal_id": id}))
            .unwrap();
        let ops = t.ws.docs[&t.doc].history.ops(t.ws.env()).unwrap();
        assert_eq!(ops.last().unwrap().origin, expected);
    }
}

/// REQ-05 : longueur changée : proposition recréée, titre et origine gardés, ancienne retirée ;
/// une valeur refusée laisse la proposition d'avant.
#[test]
fn req05_recreee_avec_un_parametre_change() {
    let mut t = T::new();
    let steps = json!([t.partition(2570.0)]);
    t.script(vec![tool(
        "create_proposal",
        json!({"title": "Cloison", "steps": steps}),
    )]);
    let id = t.ask("une cloison").unwrap()["proposal_id"].clone();
    let old = t.proposal(&id).clone();
    let mut steps = old.steps.clone();
    steps[0].input["points"] = json!([[0, 0], [3000, 0]]);
    let new = recreate(
        &t.reg,
        &mut t.ws,
        &t.doc,
        id.as_str().unwrap(),
        steps.clone(),
    )
    .unwrap();
    let p = t.proposal(&json!(new));
    assert_eq!(
        (p.title.as_str(), p.source),
        ("Cloison", ProposalSource::Assistant)
    );
    assert_eq!(p.request.as_deref(), Some("une cloison"));
    let (a, b) = (
        &old.project.levels[0].walls[0],
        &p.project.levels[0].walls[0],
    );
    assert_eq!(a.id, b.id, "même objet");
    assert_eq!((b.end[0] - b.start[0]).abs(), 3000.0);
    assert_eq!(t.ws.docs[&t.doc].proposals.len(), 1);
    steps[0].input["points"] = json!([[0, 0], [0, 0]]);
    let e = recreate(&t.reg, &mut t.ws, &t.doc, &new, steps).unwrap_err();
    assert_eq!(e.code, "step_failed");
    assert!(t.ws.docs[&t.doc].proposals.contains_key(&new));
    assert!(
        t.ws.docs[&t.doc].project.levels[0].walls.is_empty(),
        "REQ-03"
    );
}

/// REQ-09 : mur supprimé pendant l'attente : conflit, proposition gardée, mur désigné.
#[test]
fn req09_conflit() {
    let mut t = T::new();
    let (doc, level) = (t.doc.clone(), t.level.clone());
    let walls = t
        .run(
            "wall.create",
            json!({"doc": doc, "level_id": level, "points": [[0, 0], [5000, 0]], "thickness": 200}),
        )
        .unwrap();
    let wall = walls["wall_ids"][0].clone();
    let id = t
        .run(
            "proposal.create",
            json!({"doc": doc, "title": "Porte", "steps": [{"command": "door.place", "input": {
                "wall_id": wall, "kind": "swing", "offset": 2000, "width": 830, "height": 2040}}]}),
        )
        .unwrap()["proposal_id"]
        .clone();
    assert!(conflicting(t.proposal(&id), &t.ws.docs[&doc].project).is_empty());
    t.run("wall.delete", json!({"doc": doc, "wall_id": wall}))
        .unwrap();
    let e = t
        .run("proposal.apply", json!({"doc": doc, "proposal_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "proposal_conflict");
    let ids = conflicting(t.proposal(&id), &t.ws.docs[&doc].project);
    assert!(ids.iter().any(|i| json!(i.to_string()) == wall), "{ids:?}");
}
