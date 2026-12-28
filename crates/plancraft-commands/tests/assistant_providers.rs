//! Tests de la story S14.25 : choix du fournisseur de l'assistant. Aucun vrai service : de vrais
//! serveurs HTTP simulés sur la boucle locale, ou un hôte qui répond à la place du réseau.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{
    interface_only, registry, CommandError, Env, HttpRequest, HttpResponse, IoError, Registry,
    SystemEnv, Workspace,
};
use serde_json::{json, Value};

const KEYS: [(&str, &str); 4] = [
    ("anthropic", "cle-anthropic-0001"),
    ("openai", "cle-openai-000002"),
    ("mistral", "cle-mistral-00003"),
    ("google", "cle-google-000004"),
];
const CUSTOM_KEY: &str = "cle-adresse-00005";

/// Requête reçue par un serveur ou par l'hôte simulé.
#[derive(Debug, Clone)]
struct Got {
    url: String,
    /// En-têtes, noms en minuscules.
    headers: BTreeMap<String, String>,
    body: Value,
}

impl Got {
    fn text(&self) -> String {
        format!("{} {:?} {}", self.url, self.headers, self.body)
    }
}

type Answer = dyn Fn(&Got) -> (u16, Vec<(String, String)>, Value) + Send + Sync;

/// Serveur HTTP simulé sur la boucle locale.
struct Server {
    port: u16,
    got: Arc<Mutex<Vec<Got>>>,
}

impl Server {
    fn new(answer: Box<Answer>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let got = Arc::new(Mutex::new(Vec::new()));
        let log = got.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    continue;
                }
                let url = line.split(' ').nth(1).unwrap_or_default().to_owned();
                let mut headers = BTreeMap::new();
                loop {
                    let mut h = String::new();
                    reader.read_line(&mut h).unwrap();
                    let Some((k, v)) = h.trim().split_once(':') else {
                        break;
                    };
                    headers.insert(k.to_lowercase(), v.trim().to_owned());
                }
                let n = headers
                    .get("content-length")
                    .map_or(0, |n| n.parse().unwrap());
                let mut body = vec![0; n];
                reader.read_exact(&mut body).unwrap();
                let g = Got {
                    url,
                    headers,
                    body: serde_json::from_slice(&body).unwrap_or(Value::Null),
                };
                let (status, extra, out) = answer(&g);
                log.lock().unwrap().push(g);
                let out = out.to_string();
                let mut head = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n",
                    out.len()
                );
                for (k, v) in extra {
                    head += &format!("{k}: {v}\r\n");
                }
                let _ = stream.write_all(format!("{head}\r\n{out}").as_bytes());
            }
        });
        Self { port, got }
    }

    fn chat() -> Self {
        Self::new(Box::new(|g| {
            let (status, body) = service(g);
            (status, vec![], body)
        }))
    }

    fn url(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
    }

    fn got(&self) -> Vec<Got> {
        self.got.lock().unwrap().clone()
    }
}

/// Étape créée par le modèle simulé, fixée par chaque test dans le texte de la demande.
fn arguments(g: &Got) -> Value {
    let all = g
        .body
        .to_string()
        .replace("\\\"", "\"")
        .replace("\\\\", "\\");
    let level = all
        .rsplit("active_level_id")
        .next()
        .and_then(|s| {
            s.split(|c: char| !c.is_ascii_hexdigit() && c != '-')
                .find(|s| s.len() == 36)
        })
        .unwrap_or_default()
        .to_owned();
    let command = if all.contains("commande interdite") && !all.contains("command_not_found") {
        "export.ifc"
    } else {
        "partition.create"
    };
    json!({"title": "Cloison", "steps": [{"command": command, "input": {
        "level_id": level, "points": [[0, 0], [2000, 0]]}}]})
}

/// Service simulé : répond au format du chemin demandé, par un essai réussi ou une proposition.
fn service(g: &Got) -> (u16, Value) {
    let path = g.url.split('?').next().unwrap();
    let (name, args) = if g.body.to_string().contains("Connection test") {
        ("describe_commands", json!({"names": ["wall.create"]}))
    } else {
        ("create_proposal", arguments(g))
    };
    if path.ends_with("/models") {
        let ids = [
            "embed-1",
            "claude-opus-5-6",
            "gpt-6.2-sol",
            "mistral-large-latest",
            "models/gemini-4-hydrogen",
        ];
        let data: Vec<Value> = ids.iter().map(|i| json!({"id": i})).collect();
        return (200, json!({ "data": data }));
    }
    if path.ends_with("/messages") {
        return (
            200,
            json!({"stop_reason": "tool_use",
            "content": [{"type": "tool_use", "id": "t1", "name": name, "input": args}],
            "usage": {"input_tokens": 1000, "cache_read_input_tokens": 200, "output_tokens": 80}}),
        );
    }
    if path.ends_with("/responses") {
        return (
            200,
            json!({"status": "completed", "output": [
            {"type": "reasoning", "id": "r1", "encrypted_content": "scelle"},
            {"type": "function_call", "id": "f1", "call_id": "c1", "name": name,
             "arguments": args.to_string()}],
            "usage": {"input_tokens": 1200, "output_tokens": 80}}),
        );
    }
    if path.ends_with("/chat/completions") {
        return (
            200,
            json!({"choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null, "tool_calls": [{"id": "c1", "type": "function",
                "extra_content": {"signature": "scelle"},
                "function": {"name": name, "arguments": args.to_string()}}]}}],
            "usage": {"prompt_tokens": 1200, "completion_tokens": 80}}),
        );
    }
    (404, json!({"error": "inconnu"}))
}

type Remote = dyn Fn(&HttpRequest, &Got) -> Result<(u16, Value), IoError> + Send + Sync;

/// Hôte simulé : stockage et trousseau en mémoire. `remote` répond à la place du réseau ; sans
/// lui, les requêtes partent vraiment (vers les serveurs de la boucle locale).
#[derive(Default)]
struct Host {
    counter: AtomicU64,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
    secrets: Mutex<BTreeMap<String, String>>,
    remote: Option<Box<Remote>>,
    sent: Mutex<Vec<Got>>,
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
        data.get(key).cloned().ok_or_else(|| closed(key))
    }
    fn secret_get(&self, name: &str) -> Result<Option<String>, IoError> {
        Ok(self.secrets.lock().unwrap().get(name).cloned())
    }
    fn secret_set(&self, name: &str, value: &str) -> Result<(), IoError> {
        let mut secrets = self.secrets.lock().unwrap();
        secrets.insert(name.into(), value.into());
        Ok(())
    }
    fn secret_delete(&self, name: &str) -> Result<(), IoError> {
        self.secrets.lock().unwrap().remove(name);
        Ok(())
    }
    fn http_send(&self, r: &HttpRequest) -> Result<HttpResponse, IoError> {
        let got = Got {
            url: r.url.clone(),
            headers: r
                .headers
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
            body: r.body.as_ref().map_or(Value::Null, |b| {
                serde_json::from_slice(b).expect("corps JSON")
            }),
        };
        self.sent.lock().unwrap().push(got.clone());
        match &self.remote {
            // Un texte est rendu tel quel : page web, corps vide ou JSON abîmé.
            Some(answer) => answer(r, &got).map(|(status, v)| HttpResponse {
                status,
                body: match v {
                    Value::String(s) => s.into_bytes(),
                    v => v.to_string().into_bytes(),
                },
            }),
            None => SystemEnv::default().http_send(r),
        }
    }
}

fn closed(name: &str) -> IoError {
    IoError {
        code: "io_error",
        path: name.to_owned(),
        detail: "connexion refusée".to_owned(),
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    host: Arc<Host>,
    doc: String,
}

impl T {
    /// Requêtes réelles, vers les serveurs simulés.
    fn new() -> Self {
        Self::on(Host::default())
    }

    /// Réseau simulé : `answer` répond à toute adresse.
    fn remote(
        answer: impl Fn(&HttpRequest, &Got) -> Result<(u16, Value), IoError> + Send + Sync + 'static,
    ) -> Self {
        Self::on(Host {
            remote: Some(Box::new(answer)),
            ..Host::default()
        })
    }

    fn on(host: Host) -> Self {
        let host = Arc::new(host);
        let reg = registry();
        let mut ws = Workspace::new(host.clone());
        let new = reg
            .execute("project.new", json!({"name": "Maison repère"}), &mut ws)
            .unwrap();
        let doc = new.output["doc"].as_str().unwrap().to_owned();
        Self { reg, ws, host, doc }
    }

    fn run(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn configure(&mut self, input: Value) -> Value {
        self.run("assistant.configure", input).unwrap()
    }

    fn ask(&mut self, text: &str) -> Result<Value, CommandError> {
        let doc = self.doc.clone();
        self.run("assistant.ask", json!({"doc": doc, "text": text}))
    }

    fn sent(&self) -> Vec<Got> {
        self.host.sent.lock().unwrap().clone()
    }

    fn preferences(&self) -> String {
        let data = self.host.data.lock().unwrap();
        String::from_utf8(data["preferences/assistant.json"].clone()).unwrap()
    }
}

fn reason(e: &CommandError) -> &str {
    assert_eq!(e.code, "assistant_failed", "{e:?}");
    e.params["reason"].as_str().unwrap()
}

/// REQ-01 : quatre services en ligne, deux logiciels locaux, une adresse libre.
#[test]
fn req01_catalogue() {
    let mut t = T::remote(|r, _| Err(closed(&r.url)));
    let out = t.run("assistant.providers", json!({})).unwrap();
    let list = out["providers"].as_array().unwrap();
    let of = |kind: &str| -> Vec<&str> {
        list.iter()
            .filter(|p| p["kind"] == kind)
            .map(|p| p["id"].as_str().unwrap())
            .collect()
    };
    assert_eq!(of("online"), ["mistral", "google", "openai", "anthropic"]);
    assert_eq!(of("local"), ["ollama", "lmstudio"]);
    assert_eq!(of("custom"), ["custom"]);
    for p in list {
        assert_eq!(p["configured"], false, "{p}");
        assert_eq!(p["available"], p["kind"] != "local", "{p}");
        let links = ["key_url", "pricing_url", "billing_url", "download_url"];
        for url in links.iter().filter_map(|k| p[*k].as_str()) {
            assert!(url.starts_with("https://"), "{url}");
            assert!(plancraft_commands::assistant::is_link(url));
        }
        if p["kind"] == "online" {
            assert!(p["key_url"].is_string() && p["pricing_url"].is_string());
            assert_eq!(p["estimated_on"].as_str().unwrap().len(), 10);
            let cost = &p["cost_estimate"];
            assert!(cost["min_cents"].as_u64() < cost["max_cents"].as_u64());
        }
    }
    assert!(!plancraft_commands::assistant::is_link(
        "https://exemple.org/"
    ));
    // Seuls les logiciels de l'ordinateur sont interrogés.
    let sent = t.sent();
    assert!(sent.iter().all(|g| g.url.starts_with("http://127.0.0.1:")));
}

/// REQ-02, REQ-06, REQ-13, REQ-14 : une proposition avec chacun, chacun ne reçoit que sa clé.
#[test]
fn req02_req06_chaque_fournisseur_avec_sa_seule_cle() {
    let mut t = T::remote(|_, g| Ok(service(g)));
    for (id, key) in KEYS {
        t.configure(json!({"provider": id, "api_key": key}));
    }
    let hosts = [
        "https://api.anthropic.com/v1/",
        "https://api.openai.com/v1/",
        "https://api.mistral.ai/v1/",
        "https://generativelanguage.googleapis.com/v1beta/openai/",
    ];
    let models = [
        "claude-opus-5-6",
        "gpt-6.2-sol",
        "mistral-large-latest",
        "gemini-4-hydrogen",
    ];
    for (i, (id, key)) in KEYS.into_iter().enumerate() {
        // Clé déjà rangée : revenir à un fournisseur ne la redemande pas.
        let out = t.configure(json!({"provider": id}));
        assert_eq!(out["configured"], true, "{id}");
        t.host.sent.lock().unwrap().clear();
        let out = t.ask("ajoute une cloison").unwrap();
        assert!(out["proposal_id"].is_string(), "{id}");
        assert_eq!(
            (
                &out["usage"]["input_tokens"],
                &out["usage"]["output_tokens"]
            ),
            (&json!(1200), &json!(80)),
            "{id}"
        );
        assert!(out["usage"]["cost_cents"].as_f64().unwrap() > 0.0, "{id}");
        let sent = t.sent();
        assert_eq!(sent.len(), 2, "{id}");
        assert_eq!(sent[1].body["model"], models[i]);
        for g in &sent {
            assert!(g.url.starts_with(hosts[i]), "{}", g.url);
            let headers = format!("{:?}", g.headers);
            assert!(headers.contains(key), "{id}");
            assert!(!g.url.contains(key) && !g.body.to_string().contains(key));
            for (other, k) in KEYS.iter().filter(|(o, _)| *o != id) {
                assert!(!g.text().contains(k), "clé {other} chez {id}");
            }
        }
    }
    let out = t.run("assistant.providers", json!({})).unwrap();
    let ready = out["providers"].as_array().unwrap().iter();
    assert_eq!(ready.filter(|p| p["configured"] == true).count(), 4);
}

/// L'historique repart tel quel : raisonnement scellé et signatures compris.
#[test]
fn historique_renvoye_tel_quel() {
    for id in ["openai", "google"] {
        let mut t = T::remote(|_, g| Ok(service(g)));
        t.configure(json!({"provider": id, "api_key": "cle-de-test-01"}));
        t.ask("une commande interdite").unwrap();
        let sent = t.sent();
        let last = &sent.last().unwrap().body;
        assert!(last.to_string().contains("scelle"), "{id}");
        if id == "openai" {
            assert_eq!(last["store"], false);
            assert_eq!(last["tools"][0]["strict"], false);
            let input = last["input"].as_array().unwrap();
            assert_eq!(input[2]["type"], "function_call");
            assert_eq!(
                (&input[3]["type"], &input[3]["call_id"]),
                (&json!("function_call_output"), &json!("c1"))
            );
        } else {
            let m = last["messages"].as_array().unwrap();
            assert_eq!(m[3]["role"], "tool");
            assert_eq!(m[3]["tool_call_id"], m[2]["tool_calls"][0]["id"]);
        }
    }
}

/// REQ-15 : mêmes refus, quel que soit le fournisseur.
#[test]
fn req15_memes_refus() {
    for (id, key) in KEYS {
        let mut t = T::remote(|_, g| Ok(service(g)));
        t.configure(json!({"provider": id, "api_key": key}));
        t.ask("une commande interdite").unwrap();
        let sent = t.sent();
        assert_eq!(sent.len(), 3, "{id}");
        assert!(
            sent[2].body.to_string().contains("command_not_found"),
            "{id}"
        );
        assert_eq!(t.ws.docs[&t.doc].proposals.len(), 1);
    }
}

fn ollama(g: &Got) -> Option<(u16, Value)> {
    let path = g.url.strip_prefix("http://127.0.0.1:11434")?;
    Some(match path {
        "/api/tags" => (
            200,
            json!({"models": [
                {"name": "distant:cloud", "remote_host": "https://exemple.org", "remote_model": "x"},
                {"name": "vecteurs:latest", "size": 1},
                {"name": "sans-outil:latest", "size": 2},
                {"name": "avec-outil:latest", "size": 3},
            ]}),
        ),
        "/api/show" => {
            let can = match g.body["model"].as_str().unwrap() {
                "vecteurs:latest" => json!(["embedding"]),
                "sans-outil:latest" => json!(["completion"]),
                _ => json!(["completion", "tools"]),
            };
            (200, json!({ "capabilities": can }))
        }
        "/api/ps" => (
            200,
            json!({"models": [
                {"name": "avec-outil:latest", "context_length": 64000},
                {"name": "sans-outil:latest", "context_length": 4096},
            ]}),
        ),
        _ => service(g),
    })
}

/// REQ-03, REQ-04 : modèles installés ; ni clé, ni requête hors de la boucle locale, ni modèle
/// exécuté à distance.
#[test]
fn req03_req04_sur_l_ordinateur() {
    let mut t = T::remote(|r, g| ollama(g).ok_or_else(|| closed(&r.url)));
    t.configure(json!({"provider": "mistral", "api_key": KEYS[2].1}));
    let out = t.run("assistant.providers", json!({})).unwrap();
    let local = |id: &str| {
        let list = out["providers"].as_array().unwrap();
        list.iter().find(|p| p["id"] == id).unwrap().clone()
    };
    assert_eq!(
        local("ollama")["models"],
        json!([
            {"id": "sans-outil:latest", "tools": false, "size_bytes": 2},
            {"id": "avec-outil:latest", "tools": true, "size_bytes": 3},
        ])
    );
    assert_eq!(local("lmstudio")["available"], false);

    let e = t
        .run(
            "assistant.configure",
            json!({"provider": "ollama", "api_key": "cle-inutile"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let out = t.configure(json!({"provider": "ollama"}));
    assert_eq!(out["configured"], true);
    let test = t
        .run("assistant.test", json!({"provider": "ollama"}))
        .unwrap();
    assert_eq!(
        test,
        json!({"ok": true, "model": "avec-outil:latest", "tools": true})
    );
    assert!(t.ask("ajoute une cloison").unwrap()["proposal_id"].is_string());
    for g in t.sent() {
        assert!(g.url.starts_with("http://127.0.0.1:"), "{}", g.url);
        assert!(!g.headers.contains_key("authorization"));
        assert!(!g.text().contains(KEYS[2].1));
    }

    // Modèle distant demandé par son nom : refusé avant tout envoi.
    t.host.sent.lock().unwrap().clear();
    t.configure(json!({"provider": "ollama", "model": "distant:cloud"}));
    assert_eq!(reason(&t.ask("ajoute une cloison").unwrap_err()), "model");
    assert!(t.sent().iter().all(|g| !g.url.contains("completions")));
}

/// REQ-11 : mémoire de travail trop courte, nommée même quand le modèle a répondu.
#[test]
fn req11_memoire_de_travail() {
    let mut t = T::remote(|r, g| ollama(g).ok_or_else(|| closed(&r.url)));
    let e = t
        .run(
            "assistant.test",
            json!({"provider": "ollama", "model": "sans-outil"}),
        )
        .unwrap_err();
    assert_eq!(
        (reason(&e), &e.params["detail"]),
        ("context", &json!("4096"))
    );
}

/// LM Studio : modèles de conversation seulement.
#[test]
fn req03_lm_studio() {
    let mut t = T::remote(|r, g| match g.url.strip_prefix("http://127.0.0.1:1234") {
        Some("/api/v1/models") => Ok((
            200,
            json!({"models": [
                {"type": "embedding", "key": "vecteurs"},
                {"type": "llm", "key": "a/b", "size_bytes": 5,
                 "capabilities": {"trained_for_tool_use": true},
                 "loaded_instances": [{"id": "a/b", "config": {"context_length": 32000}}]},
            ]}),
        )),
        Some(_) => Ok(service(g)),
        None => Err(closed(&r.url)),
    });
    let out = t
        .run("assistant.test", json!({"provider": "lmstudio"}))
        .unwrap();
    assert_eq!(out["model"], "a/b");
}

/// REQ-05, REQ-07 : la clé saisie va à l'adresse saisie, et ne suit pas un changement de port.
#[test]
fn req05_req07_autre_adresse() {
    let (first, second) = (Server::chat(), Server::chat());
    let mut t = T::new();
    t.configure(json!({"provider": "openai", "api_key": KEYS[1].1}));
    let out = t.configure(json!({
        "provider": "custom", "base_url": first.url(), "api_key": CUSTOM_KEY, "model": "m"}));
    assert_eq!(
        out,
        json!({"provider": "custom", "base_url": first.url(), "model": "m", "configured": true})
    );
    assert!(t.ask("ajoute une cloison").unwrap()["proposal_id"].is_string());
    let got = first.got();
    assert_eq!(got.len(), 1);
    assert_eq!(
        got[0].headers["authorization"],
        format!("Bearer {CUSTOM_KEY}")
    );
    assert!(!got[0].text().contains(KEYS[1].1));

    // Autre port : réglage repris de zéro, ancienne clé retirée, rien n'est envoyé avec elle.
    let out = t.configure(json!({"provider": "custom", "base_url": second.url()}));
    assert_eq!(out["model"], "auto");
    t.run(
        "assistant.test",
        json!({"provider": "custom", "model": "m"}),
    )
    .unwrap();
    for g in second.got() {
        assert!(!g.headers.contains_key("authorization"), "{g:?}");
        assert!(!g.text().contains(CUSTOM_KEY));
    }
    let secrets = t.host.secrets.lock().unwrap().clone();
    assert_eq!(secrets.len(), 1, "{:?}", secrets.keys());
}

/// REQ-07 : adresse en ligne changée : plus de clé, donc plus rien d'envoyé.
#[test]
fn req07_nouvelle_cle_exigee() {
    let mut t = T::remote(|_, g| Ok(service(g)));
    let at = |port: u16| format!("https://exemple.org:{port}/v1");
    t.configure(json!({"provider": "custom", "base_url": at(8001), "api_key": CUSTOM_KEY}));
    // Même hôte et même port, autre chemin : même clé.
    let out = t.configure(json!({"provider": "custom", "base_url": "https://exemple.org:8001/v2"}));
    assert_eq!(out["configured"], true);
    t.host.sent.lock().unwrap().clear();
    let e = t
        .run(
            "assistant.test",
            json!({"provider": "custom", "base_url": at(8002)}),
        )
        .unwrap_err();
    assert_eq!(e.code, "assistant_not_configured");
    let out = t.configure(json!({"provider": "custom", "base_url": at(8002)}));
    assert_eq!(out["configured"], false);
    let e = t.ask("ajoute une cloison").unwrap_err();
    assert_eq!(e.code, "assistant_not_configured");
    assert!(t.sent().is_empty());
}

/// REQ-08 : `http` hors de l'ordinateur : refusé, réglage inchangé.
#[test]
fn req08_adresse_refusee() {
    let mut t = T::remote(|_, g| Ok(service(g)));
    t.configure(json!({"provider": "mistral", "api_key": KEYS[2].1}));
    let before = t.preferences();
    for command in ["assistant.configure", "assistant.test"] {
        for url in ["http://exemple.org/v1", "http://localhost@exemple.org/v1"] {
            let input = json!({"provider": "custom", "base_url": url, "api_key": CUSTOM_KEY});
            let e = t.run(command, input).unwrap_err();
            assert_eq!(e.code, "assistant_address_refused");
            assert!(!format!("{e:?}").contains(CUSTOM_KEY));
        }
    }
    for input in [
        json!({"provider": "mistral", "base_url": "https://exemple.org/v1"}),
        json!({"provider": "custom"}),
        json!({"provider": "mistral", "api_key": "clé avec\nretour"}),
    ] {
        let e = t.run("assistant.configure", input).unwrap_err();
        assert_eq!(e.code, "invalid_input");
    }
    assert_eq!(t.preferences(), before);
    assert!(t.sent().is_empty());
}

/// REQ-09 : redirection refusée, second serveur jamais joint.
#[test]
fn req09_redirection_non_suivie() {
    let second = Server::chat();
    for status in [301, 302, 307, 308] {
        let to = second.url();
        let first = Server::new(Box::new(move |_| {
            let to = format!("{to}/chat/completions");
            (status, vec![("location".to_owned(), to)], json!({}))
        }));
        let mut t = T::new();
        for model in ["m", "auto"] {
            t.configure(json!({"provider": "custom", "base_url": first.url(),
                "api_key": CUSTOM_KEY, "model": model}));
            let e = t.ask("ajoute une cloison").unwrap_err();
            assert_eq!(reason(&e), "network", "{status}");
        }
        assert_eq!(first.got().len(), 2);
    }
    assert!(second.got().is_empty());
}

/// REQ-10 : l'essai n'envoie rien du projet, n'enregistre rien et ne propose rien.
#[test]
fn req10_essai_sans_donnee_du_projet() {
    let server = Server::chat();
    let mut t = T::new();
    let out = t
        .run(
            "assistant.test",
            json!({"provider": "custom", "base_url": server.url(), "api_key": CUSTOM_KEY,
                "model": "m"}),
        )
        .unwrap();
    assert_eq!(out, json!({"ok": true, "model": "m", "tools": true}));
    let got = server.got();
    assert_eq!(got.len(), 1);
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    for text in ["repère", &t.doc, &level, "Maison"] {
        assert!(!got[0].body.to_string().contains(text), "{text}");
    }
    assert!(t.host.secrets.lock().unwrap().is_empty());
    assert!(t.host.data.lock().unwrap().is_empty());
    assert!(t.ws.docs[&t.doc].proposals.is_empty());
}

/// REQ-11 : une cause différente par panne.
#[test]
fn req11_causes() {
    let error = |code: &str, m: &str| json!({"error": {"code": code, "message": m}});
    let text = json!({"choices": [{"finish_reason": "stop", "message": {"content": "Bonjour"}}]});
    let cases = [
        (401, error("invalid_api_key", "Incorrect API key"), "auth"),
        (400, json!([error("400", "API key not valid.")]), "auth"),
        // Texte rendu aujourd'hui par Google.
        (400, error("400", "Please pass a valid API key"), "auth"),
        (402, json!({"message": "payment required"}), "billing"),
        (429, error("credit_balance_exhausted", "…"), "billing"),
        (429, error("rate_limit_exceeded", "…"), "rate_limited"),
        (404, error("model_not_found", "…"), "model"),
        (400, json!({"error": "m does not support tools"}), "model"),
        (200, text, "model"),
        (400, error("context_length_exceeded", "…"), "context"),
        (500, json!(null), "provider"),
    ];
    for (status, body, expected) in cases {
        let reply = body.clone();
        let mut t = T::remote(move |_, _| Ok((status, reply.clone())));
        let input = json!({"provider": "mistral", "api_key": KEYS[2].1, "model": "m"});
        let e = t.run("assistant.test", input).unwrap_err();
        assert_eq!(reason(&e), expected, "{status} {body}");
    }
    let mut t = T::remote(|r, _| Err(closed(&r.url)));
    let input = json!({"provider": "mistral", "api_key": KEYS[2].1});
    let e = t.run("assistant.test", input).unwrap_err();
    assert_eq!(reason(&e), "network");
}

/// REQ-11 : une réponse de forme inattendue est une erreur nommée, jamais une panique.
#[test]
fn req11_reponse_mal_formee() {
    let bodies = [
        json!("<!DOCTYPE html><html><body>Bienvenue</body></html>"),
        json!(""),
        json!("\"texte\""),
        json!("[1, 2]"),
        json!("null"),
        json!({}),
        json!({"error": {"message": "indisponible"}}),
        json!({"error": "indisponible"}),
        json!({"choices": []}),
        json!({"choices": {}}),
        json!({"choices": ["x"]}),
        json!({"choices": [null]}),
        json!({"choices": [{"message": "x"}]}),
        json!({"choices": [{"finish_reason": "tool_calls", "message": {"tool_calls": ["x"]}}]}),
        json!({"choices": [{"finish_reason": "tool_calls", "message": {"tool_calls": [null]}}]}),
        json!({"choices": [{"finish_reason": "tool_calls", "message": {"tool_calls": "x"}}]}),
        json!({"status": "completed"}),
        json!({"status": "completed", "output": "x"}),
        json!({"status": "completed", "output": ["x", null]}),
        json!({"stop_reason": "tool_use", "content": "x"}),
        json!({"stop_reason": "tool_use", "content": ["x"]}),
        json!({"stop_reason": "end_turn", "content": null}),
    ];
    for (id, key) in KEYS {
        for body in &bodies {
            let reply = body.clone();
            let mut t = T::remote(move |_, _| Ok((200, reply.clone())));
            t.configure(json!({"provider": id, "api_key": key, "model": "m"}));
            let e = t.ask("une cloison").unwrap_err();
            assert_eq!(reason(&e), "provider", "{id} {body}");
            // Liste des modèles : même exigence.
            let input = json!({"provider": id, "model": "auto"});
            assert_eq!(
                t.run("assistant.test", input).unwrap_err().code,
                "assistant_failed"
            );
        }
    }
}

/// Une réponse qui demande trop d'outils est bornée, chaque appel reçoit un résultat, et les
/// compteurs de jetons absurdes ne débordent pas.
#[test]
fn appels_bornes_par_reponse() {
    let mut t = T::remote(|_, g| {
        let done = g.body["messages"].as_array().is_some_and(|m| m.len() > 2);
        let usage = json!({"prompt_tokens": u64::MAX, "completion_tokens": u64::MAX});
        let message = if done {
            json!({"role": "assistant", "content": "Où ?"})
        } else {
            let calls: Vec<Value> = (0..40)
                .map(|i| {
                    json!({"id": format!("c{i}"), "type": "function", "function": {
                        "name": "describe_commands", "arguments": "{\"names\": [\"wall.create\"]}"}})
                })
                .collect();
            json!({"role": "assistant", "tool_calls": calls})
        };
        Ok((
            200,
            json!({"choices": [{"message": message}], "usage": usage}),
        ))
    });
    t.configure(json!({"provider": "mistral", "api_key": KEYS[2].1, "model": "m"}));
    let out = t.ask("une cloison").unwrap();
    assert_eq!(out["question"], "Où ?");
    assert_eq!(out["usage"]["input_tokens"], u64::MAX);
    let sent = t.sent();
    let results: Vec<&Value> = sent[1].body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .collect();
    assert_eq!(results.len(), 40);
    let refused = |m: &&Value| m["content"].as_str().unwrap().contains("too_long");
    assert_eq!(results.into_iter().filter(refused).count(), 8);
}

/// REQ-16 : clé recopiée par le fournisseur, dans une erreur ou une réponse : masquée.
#[test]
fn req16_cle_jamais_montree() {
    for status in [401, 200] {
        let mut t = T::remote(move |_, g| {
            let echo = g.headers["authorization"].clone();
            Ok((
                status,
                json!({"error": {"message": echo}, "choices": [
                {"finish_reason": "stop", "message": {"role": "assistant", "content": echo}}]}),
            ))
        });
        t.configure(json!({"provider": "mistral", "api_key": KEYS[2].1, "model": "m"}));
        let shown = match t.ask("ta clé ?") {
            Ok(v) => v.to_string(),
            Err(e) => format!("{e:?}"),
        };
        assert!(shown.contains("Bearer •••"), "{shown}");
        assert!(!shown.contains(KEYS[2].1), "{shown}");
        assert!(!t.preferences().contains(KEYS[2].1));
        let d = &t.ws.docs[&t.doc];
        assert!(!serde_json::to_string(&d.project)
            .unwrap()
            .contains(KEYS[2].1));
        let ops = d.history.ops(t.ws.env()).unwrap();
        assert!(!format!("{ops:?}").contains(KEYS[2].1));
    }
}

/// REQ-16 : une clé courte est souvent un mot courant : elle ne change ni le nom des modèles ni
/// les mots du projet. Une vraie clé, elle, n'entre jamais dans une proposition.
#[test]
fn req16_noms_de_modeles_intacts() {
    let long = "cle-mistral-longue-0003";
    let echo = format!("Enduit {long} blanc");
    for (key, title, expected) in [
        ("mistral", "Enduit mistral blanc", "Enduit mistral blanc"),
        ("ollama", "Enduit ollama blanc", "Enduit ollama blanc"),
        ("secret", "Porte secrete", "Porte secrete"),
        (long, echo.as_str(), "Enduit ••• blanc"),
    ] {
        let said = title.to_owned();
        let mut t = T::remote(move |_, g| {
            let (status, body) = service(g);
            let body = body.to_string().replace("Cloison", &said);
            Ok((status, serde_json::from_str(&body).unwrap()))
        });
        t.configure(json!({"provider": "mistral", "api_key": key}));
        let out = t.run("assistant.test", json!({"provider": "mistral"}));
        assert_eq!(out.unwrap()["model"], "mistral-large-latest");
        let id = t.ask("un enduit").unwrap()["proposal_id"].clone();
        let p = &t.ws.docs[&t.doc].proposals[id.as_str().unwrap()];
        assert_eq!(p.title, expected, "{key}");
    }
}

/// REQ-17 : réglage de S14.13 : fournisseur, modèle et clé gardés.
#[test]
fn req17_reglage_de_version_1() {
    let mut t = T::remote(|_, g| Ok(service(g)));
    let v1 = json!({"version": 1, "provider": "anthropic", "model": "choisi", "configured": true});
    let key = "preferences/assistant.json".to_owned();
    let mut data = t.host.data.lock().unwrap();
    data.insert(key, v1.to_string().into_bytes());
    drop(data);
    let mut secrets = t.host.secrets.lock().unwrap();
    secrets.insert("assistant.anthropic".into(), KEYS[0].1.into());
    drop(secrets);
    assert!(t.ask("ajoute une cloison").unwrap()["proposal_id"].is_string());
    let sent = t.sent();
    assert_eq!(sent[0].headers["x-api-key"], KEYS[0].1);
    assert_eq!(sent[0].body["model"], "choisi");
    // Passé par un autre fournisseur puis revenu : la clé d'origine sert toujours.
    t.configure(json!({"provider": "mistral", "api_key": KEYS[2].1}));
    let out = t.configure(json!({"provider": "anthropic"}));
    assert_eq!(out["configured"], true);
}

/// Aucune commande qui porte une clé ou parle à un service n'est ouverte à un agent.
#[test]
fn commandes_reservees_a_l_interface() {
    for name in [
        "assistant.configure",
        "assistant.providers",
        "assistant.test",
    ] {
        assert!(interface_only(name), "{name}");
    }
}
