//! S07.3 : textes, repères fléchés et légendes des vues.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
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
}

impl T {
    fn with(input: Value) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg.execute("project.new", input, &mut ws).unwrap().output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            doc,
            level,
        }
    }

    fn new() -> Self {
        Self::with(json!({"name": "Maison Dupont"}))
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        match self.run(name, input) {
            Ok(v) => panic!("{name} aurait dû échouer : {v}"),
            Err(e) => e,
        }
    }

    fn place(&mut self, kind: &str, point: [f64; 2]) -> String {
        let level = self.level.clone();
        self.ok(
            "elec.place",
            json!({"level_id": level, "kind": kind, "point": point}),
        )["device_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn list(&mut self) -> Vec<Value> {
        self.ok("annotation.list", json!({"view_id": "plan"}))["annotations"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn get(&mut self, id: &Value) -> Value {
        self.list()
            .into_iter()
            .find(|a| a["annotation_id"] == *id)
            .unwrap_or_else(|| panic!("annotation {id} absente"))
    }

    fn entries(&mut self, id: &Value) -> Vec<(String, String, u64)> {
        self.get(id)["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["symbol"].as_str().unwrap().to_owned(),
                    e["label"].as_str().unwrap().to_owned(),
                    e["count"].as_u64().unwrap(),
                )
            })
            .collect()
    }
}

#[test]
fn req01_texte_multiligne_pose_et_annulable() {
    let mut t = T::new();
    let out = t.ok(
        "annotation.text",
        json!({"view_id": "plan", "point": [1000, 2000], "text": "Ligne 1\nLigne 2",
               "size_mm": 3.5, "align": "center", "rotation_deg": 15}),
    );
    let id = out["annotation_id"].clone();
    let a = t.get(&id);
    assert_eq!(a["kind"], "text");
    assert_eq!(a["text"], "Ligne 1\nLigne 2");
    assert_eq!(a["point"], json!([1000.0, 2000.0]));
    assert_eq!(a["size_mm"], 3.5);
    assert_eq!(a["view_key"], t.level.as_str());
    // Valeurs par défaut : 2,5 mm, aligné à gauche.
    let id2 = t.ok(
        "annotation.text",
        json!({"view_id": "plan", "point": [0, 0], "text": "Note"}),
    )["annotation_id"]
        .clone();
    assert_eq!(t.get(&id2)["size_mm"], 2.5);
    let p = &t.ws.docs[&t.doc].project;
    let va = p.annotations.values().next().unwrap();
    assert_eq!(va.texts[0].align, plancraft_model::TextAlign::Center);
    assert_eq!(va.texts[0].rotation_deg, 15.0);
    assert_eq!(va.texts[1].align, plancraft_model::TextAlign::Left);
    // Annulation : supprime.
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    assert!(t.list().is_empty());
    assert!(t.ws.docs[&t.doc].project.annotations.is_empty());
}

#[test]
fn erreurs_et_entrees_invalides() {
    let mut t = T::new();
    let e = t.err(
        "annotation.text",
        json!({"view_id": "inconnue", "point": [0, 0], "text": "x"}),
    );
    assert_eq!(e.code, "view_not_found");
    let e = t.err(
        "annotation.text",
        json!({"view_id": "plan", "point": [0, 0], "text": "  "}),
    );
    assert_eq!(e.code, "invalid_input");
    let e = t.err(
        "annotation.text",
        json!({"view_id": "plan", "point": [0, 0], "text": "x", "size_mm": 0.1}),
    );
    assert_eq!(e.code, "invalid_input");
    let ghost = "00000000-0000-0000-0000-00000000dead";
    let e = t.err(
        "annotation.leader",
        json!({"view_id": "plan", "target": {"object_id": ghost}, "text_point": [0, 0],
               "text": "x"}),
    );
    assert_eq!(e.code, "object_not_found");
    assert_eq!(e.path, "/target/object_id");
    let e = t.err(
        "annotation.leader",
        json!({"view_id": "plan", "target": {}, "text_point": [0, 0], "text": "x"}),
    );
    assert_eq!(e.code, "invalid_input");
    for name in ["annotation.update", "annotation.delete"] {
        let e = t.err(name, json!({"annotation_id": ghost}));
        assert_eq!(e.code, "annotation_not_found", "{name}");
        assert!(plancraft_commands::i18n::has_key("fr", &e.message_key));
        assert!(plancraft_commands::i18n::has_key("en", &e.message_key));
    }
    let e = t.err(
        "legend.create",
        json!({"view_id": "plan", "point": [0, 0], "categories": ["plomberie"]}),
    );
    assert_eq!(e.code, "invalid_input");
    let e = t.err("legend.create", json!({"view_id": "x", "point": [0, 0]}));
    assert_eq!(e.code, "view_not_found");
}

#[test]
fn req03_repere_vers_un_point() {
    let mut t = T::new();
    let id = t.ok(
        "annotation.leader",
        json!({"view_id": "plan", "target": {"point": [500, 500]}, "text_point": [2000, 1500],
               "text": "Poutre IPN"}),
    )["annotation_id"]
        .clone();
    let a = t.get(&id);
    assert_eq!(a["kind"], "leader");
    assert_eq!(a["tip"], json!([500.0, 500.0]));
    assert_eq!(a["point"], json!([2000.0, 1500.0]));
    assert_eq!(a["display"], "Poutre IPN");
    assert!(a.get("object_id").is_none());
}

#[test]
fn req04_la_pointe_suit_l_objet() {
    let mut t = T::new();
    let socket = t.place("socket", [1000.0, 1000.0]);
    let id = t.ok(
        "annotation.leader",
        json!({"view_id": "plan", "target": {"object_id": socket}, "text_point": [3000, 3000],
               "text": "Prise cuisine"}),
    )["annotation_id"]
        .clone();
    let before = t.get(&id)["tip"].clone();
    let b = [before[0].as_f64().unwrap(), before[1].as_f64().unwrap()];
    assert!(
        (b[0] - 1000.0).abs() < 200.0 && (b[1] - 1000.0).abs() < 200.0,
        "{before}"
    );
    assert_eq!(t.get(&id)["object_id"], socket.as_str());
    t.ok(
        "elec.update",
        json!({"device_id": socket, "point": [1800, 1400]}),
    );
    let after = t.get(&id)["tip"].clone();
    let a = [after[0].as_f64().unwrap(), after[1].as_f64().unwrap()];
    assert!((a[0] - b[0] - 800.0).abs() < 1e-6, "{before} → {after}");
    assert!((a[1] - b[1] - 400.0).abs() < 1e-6, "{before} → {after}");
    // Objet supprimé : la pointe reste au dernier point enregistré.
    t.ok("elec.delete", json!({"device_id": socket}));
    assert_eq!(t.get(&id)["tip"], before);
}

#[test]
fn req05_a_req07_legende_vivante_avec_comptage() {
    let mut t = T::new();
    for i in 0..12 {
        t.place("socket", [500.0 + 300.0 * f64::from(i), 1000.0]);
    }
    let sw = t.place("switch", [200.0, 2000.0]);
    let out = t.ok(
        "legend.create",
        json!({"view_id": "plan", "point": [6000, 4000], "count": true}),
    );
    let id = out["legend_id"].clone();
    assert_eq!(out["entries"].as_array().unwrap().len(), 2);
    // REQ-05 : une entrée par type présent, avec son libellé.
    let e = t.entries(&id);
    assert_eq!(
        e,
        vec![
            ("switch".into(), "Interrupteur simple".into(), 1),
            ("socket".into(), "Prise 16 A".into(), 12),
        ]
    );
    assert_eq!(t.get(&id)["count"], true);
    // REQ-06 : dernier interrupteur supprimé, une entrée.
    t.ok("elec.delete", json!({"device_id": sw}));
    assert_eq!(t.entries(&id).len(), 1);
    // Une prise ajoutée : le compte suit.
    t.place("socket", [100.0, 100.0]);
    assert_eq!(t.entries(&id)[0].2, 13);
    assert_eq!(t.entries(&id)[0].0, "socket");
    // Catégories filtrées et comptage désactivé par `annotation.update`.
    t.ok(
        "annotation.update",
        json!({"annotation_id": id, "count": false, "point": [0, 0]}),
    );
    let g = t.get(&id);
    assert_eq!(g["count"], false);
    assert_eq!(g["point"], json!([0.0, 0.0]));
    t.ok("history.undo", json!({}));
    assert_eq!(t.get(&id)["count"], true);
}

#[test]
fn req08_libelles_dans_la_langue_du_projet() {
    let mut t = T::with(json!({"name": "House", "country": "US", "language": "en-US"}));
    t.place("socket", [0.0, 0.0]);
    let id =
        t.ok("legend.create", json!({"view_id": "plan", "point": [0, 0]}))["legend_id"].clone();
    let e = t.entries(&id);
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].0, "socket");
    assert!(!e[0].1.starts_with("Prise"), "{}", e[0].1);
    assert!(!e[0].1.starts_with("elec-kind"), "{}", e[0].1);
}

#[test]
fn req09_champs_remplaces_par_leur_valeur() {
    let mut t = T::new();
    let id = t.ok(
        "annotation.text",
        json!({"view_id": "plan", "point": [0, 0],
               "text": "{project.name} – {level.name}\n{date}"}),
    )["annotation_id"]
        .clone();
    let a = t.get(&id);
    let level = t.ws.docs[&t.doc].project.levels[0].name.clone();
    let date: String = t.ws.docs[&t.doc]
        .project
        .modified_at
        .0
        .chars()
        .take(10)
        .collect();
    assert_eq!(a["text"], "{project.name} – {level.name}\n{date}");
    assert_eq!(a["display"], format!("Maison Dupont – {level}\n{date}"));
    // Valeur courante : le niveau renommé, le texte suit.
    let l = t.level.clone();
    t.ok("level.update", json!({"level_id": l, "name": "Étage"}));
    assert_eq!(
        t.get(&id)["display"],
        format!("Maison Dupont – Étage\n{date}")
    );
}

#[test]
fn modification_et_suppression() {
    let mut t = T::new();
    let id = t.ok(
        "annotation.text",
        json!({"view_id": "plan", "point": [0, 0], "text": "A"}),
    )["annotation_id"]
        .clone();
    t.ok(
        "annotation.update",
        json!({"annotation_id": id, "text": "B", "size_mm": 5, "rotation_deg": 90}),
    );
    let a = t.get(&id);
    assert_eq!(a["text"], "B");
    assert_eq!(a["size_mm"], 5.0);
    // Champ sans objet pour un texte.
    let e = t.err(
        "annotation.update",
        json!({"annotation_id": id, "count": true}),
    );
    assert_eq!(e.code, "invalid_input");
    // Valeurs précédentes à l'annulation.
    t.ok("history.undo", json!({}));
    assert_eq!(t.get(&id)["text"], "A");
    // Suppression, puis annulation qui recrée.
    t.ok("annotation.delete", json!({"annotation_id": id}));
    assert!(t.list().is_empty());
    t.ok("history.undo", json!({}));
    assert_eq!(t.get(&id)["text"], "A");
    // Repère : nouveau point visé.
    let l = t.ok(
        "annotation.leader",
        json!({"view_id": "plan", "target": {"point": [0, 0]}, "text_point": [100, 100],
               "text": "R"}),
    )["annotation_id"]
        .clone();
    t.ok(
        "annotation.update",
        json!({"annotation_id": l, "target": {"point": [50, 60]}, "text_point": [200, 200]}),
    );
    let a = t.get(&l);
    assert_eq!(a["tip"], json!([50.0, 60.0]));
    assert_eq!(a["point"], json!([200.0, 200.0]));
}

#[test]
fn annotations_d_une_elevation() {
    let mut t = T::new();
    let level = t.level.clone();
    t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]],
               "closed": true, "thickness": 200}),
    );
    let view = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south", "scale": 100}),
    )["view_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let id = t.ok(
        "annotation.text",
        json!({"view_id": view, "point": [0, 3500], "text": "Façade sud"}),
    )["annotation_id"]
        .clone();
    let listed = t.ok("annotation.list", json!({"view_id": view}))["annotations"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["annotation_id"], id);
    assert_ne!(listed[0]["view_key"], t.level.as_str());
    // La vue plan n'en a pas.
    assert!(t.list().is_empty());
    // Toutes les vues sans filtre.
    let all = t.ok("annotation.list", json!({}))["annotations"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(all, 1);
}

/// S01.5/REQ-06 : textes, repères et légendes d'un calque verrouillé.
#[test]
fn annotations_d_un_calque_verrouille() {
    let mut t = T::new();
    let text = json!({"view_id": "plan", "point": [0, 0], "text": "Note"});
    let id = t.ok("annotation.text", text.clone())["annotation_id"].clone();
    let layers = t.ok("layer.list", json!({}))["layers"].clone();
    let layer = layers
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == "Textes")
        .unwrap()["layer_id"]
        .clone();
    t.ok("layer.update", json!({"layer_id": layer, "locked": true}));
    let leader = json!({"view_id": "plan", "target": {"point": [0, 0]},
                        "text_point": [500, 500], "text": "Ici"});
    for (name, input) in [
        ("annotation.text", text),
        ("annotation.leader", leader),
        ("legend.create", json!({"view_id": "plan", "point": [0, 0]})),
        (
            "annotation.update",
            json!({"annotation_id": id, "text": "Autre"}),
        ),
        ("annotation.delete", json!({"annotation_id": id})),
        ("annotation.restore", json!({"annotations": {}})),
    ] {
        assert_eq!(
            t.run(name, input).unwrap_err().code,
            "layer_locked",
            "{name}"
        );
    }
    assert_eq!(t.get(&id)["text"], "Note");
}
