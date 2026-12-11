//! Tests de la story S01.6 : gabarits de projet et fiche du projet (tableau « Vérification »).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

/// Environnement de test : stockage de l'application et fichiers en mémoire.
#[derive(Default)]
struct TestEnv {
    counter: AtomicU64,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
}

impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.counter.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data
            .lock()
            .unwrap()
            .insert(key.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.data
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| IoError::unsupported(key))
    }
    fn data_list(&self, prefix: &str) -> Result<Vec<(String, u64)>, IoError> {
        let dir = format!("{}/", prefix.trim_end_matches('/'));
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .filter(|(k, _)| k.starts_with(&dir) && !k[dir.len()..].contains('/'))
            .map(|(k, v)| (k.clone(), v.len() as u64))
            .collect())
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data_write(&format!("files/{}", path.trim_start_matches('/')), bytes)
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.data_read(&format!("files/{}", path.trim_start_matches('/')))
    }
}

/// PNG de 1 × 1 pixel.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
}

impl T {
    fn new() -> Self {
        Self {
            reg: registry(),
            ws: Workspace::new(Arc::new(TestEnv::default())),
        }
    }
    fn exec(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    fn new_doc(&mut self, input: Value) -> String {
        self.run("project.new", input)["doc"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn levels(&mut self, doc: &str) -> Vec<String> {
        self.run("level.list", json!({"doc": doc}))["levels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["name"].as_str().unwrap().to_owned())
            .collect()
    }
    fn describe(&mut self, doc: &str) -> Value {
        self.run("project.describe", json!({"doc": doc}))
    }
    fn layer_names(&mut self, doc: &str) -> Vec<String> {
        self.run("layer.list", json!({"doc": doc}))["layers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["name"].as_str().unwrap().to_owned())
            .collect()
    }
}

fn designer() -> Value {
    json!({"company_name": "Rénov Bourgogne", "company_id": "73282932000074",
           "address": {"lines": ["2 rue des Forges"], "postal_code": "21000", "city": "Dijon", "country": "FR"},
           "email": "contact@exemple.fr"})
}

fn client() -> Value {
    json!({"name": "Mme Martin", "phone": "03 80 00 00 00", "email": "martin@exemple.fr",
           "address": {"lines": ["5 place du Marché"], "postal_code": "21200", "city": "Beaune"}})
}

#[test]
fn req01_req02_gabarit_fourni() {
    let mut t = T::new();
    let list = t.run("template.list", json!({}))["templates"].clone();
    assert_eq!(list[0]["template_id"], "maison-individuelle");
    assert_eq!(list[0]["name"], "Maison individuelle");
    assert_eq!(list[0]["source"], "builtin");
    let doc = t.new_doc(json!({"name": "Dupont", "template_id": "maison-individuelle"}));
    assert_eq!(t.levels(&doc), ["RDC", "R+1"]);
    assert!(t.layer_names(&doc).contains(&"Murs".to_owned()));
}

#[test]
fn req09_gabarit_absent() {
    let mut t = T::new();
    for id in ["absent", "01a24f84-4c00-7000-8000-00000000ffff"] {
        let e = t
            .exec("project.new", json!({"name": "X", "template_id": id}))
            .unwrap_err();
        assert_eq!(e.code, "template_not_found");
        assert_eq!(e.path, "/template_id");
    }
}

#[test]
fn req05_req06_req07_fiche_du_projet() {
    let mut t = T::new();
    let doc = t.new_doc(json!({"name": "Martin"}));
    let logo = t.run(
        "asset.add",
        json!({"doc": doc, "base64": PNG, "media_type": "image/png", "name": "logo.png"}),
    )["asset_id"]
        .clone();
    let mut d = designer();
    d["logo_asset_id"] = logo.clone();
    let site =
        json!({"lines": ["Lieu-dit Les Vignes"], "postal_code": "21190", "city": "Meursault"});
    t.run(
        "project.set_info",
        json!({"doc": doc, "client": client(), "designer": d, "site_address": site}),
    );
    // Enregistrer, rouvrir : champs conservés (REQ-05), logo en ressource (REQ-06), deux
    // adresses distinctes (REQ-07).
    t.run("project.save", json!({"doc": doc, "path": "/m.plancraft"}));
    let doc2 = t.run("project.open", json!({"path": "/m.plancraft"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let info = t.ws.docs[&doc2].project.info.clone();
    let info = serde_json::to_value(info).unwrap();
    assert_eq!(info["client"], client());
    assert_eq!(info["designer"]["company_id"], "73282932000074");
    assert_eq!(info["designer"]["logo_asset_id"], logo);
    assert!(t.ws.docs[&doc2].assets.contains_key(logo.as_str().unwrap()));
    assert_eq!(info["site_address"]["city"], "Meursault");
    assert_ne!(info["site_address"], info["client"]["address"]);
    // Annulation : valeurs précédentes.
    t.run("project.set_info", json!({"doc": doc, "client": null}));
    assert!(t.ws.docs[&doc].project.info.client.is_none());
    assert!(t.ws.docs[&doc].project.info.designer.is_some());
    t.run("history.undo", json!({"doc": doc}));
    assert!(t.ws.docs[&doc].project.info.client.is_some());
    // Contrôles : SIRET, courriel, logo absent.
    let mut bad = designer();
    bad["company_id"] = json!("12345678900000");
    let e = t
        .exec("project.set_info", json!({"doc": doc, "designer": bad}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/designer/company_id")
    );
    let mut bad = client();
    bad["email"] = json!("martin");
    let e = t
        .exec("project.set_info", json!({"doc": doc, "client": bad}))
        .unwrap_err();
    assert_eq!(e.path, "/client/email");
    let mut bad = designer();
    bad["logo_asset_id"] = json!("00");
    let e = t
        .exec("project.set_info", json!({"doc": doc, "designer": bad}))
        .unwrap_err();
    assert_eq!(e.code, "asset_not_found");
}

#[test]
fn req03_req04_req10_enregistrer_comme_gabarit() {
    let mut t = T::new();
    let doc = t.new_doc(json!({"name": "Martin", "template_id": "maison-individuelle"}));
    t.run(
        "level.create",
        json!({"doc": doc, "name": "R+2", "kind": "storey", "storey_height": 2500, "floor_thickness": 200}),
    );
    let l0 = t.ws.docs[&doc].project.levels[0].id.to_string();
    t.run(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "points": [[0, 0], [6000, 0], [6000, 5000], [0, 5000]], "closed": true}),
    );
    t.run("layer.create", json!({"doc": doc, "name": "Relevé"}));
    let logo = t.run(
        "asset.add",
        json!({"doc": doc, "base64": PNG, "media_type": "image/png"}),
    )["asset_id"]
        .clone();
    let mut d = designer();
    d["logo_asset_id"] = logo.clone();
    t.run(
        "project.set_info",
        json!({"doc": doc, "client": client(), "designer": d, "site_address": {"city": "Beaune"}}),
    );
    // REQ-03 : sans objets.
    let bare = t.run(
        "template.save",
        json!({"doc": doc, "name": "Rénovation 3 niveaux"}),
    )["template_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let e = t
        .exec(
            "template.save",
            json!({"doc": doc, "name": "rénovation 3 NIVEAUX"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "template_name_taken");
    // REQ-04 : avec objets.
    let full = t.run(
        "template.save",
        json!({"doc": doc, "name": "Avec murs", "include_objects": true}),
    )["template_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let list = t.run("template.list", json!({}))["templates"].clone();
    let users: Vec<&Value> = list
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["source"] == "user")
        .collect();
    assert_eq!(users.len(), 2);
    // Projet depuis le gabarit sans objets : 3 niveaux, mêmes calques, même concepteur, pas de
    // client ni d'adresse de chantier, aucun mur.
    let a = t.new_doc(json!({"name": "Durand", "template_id": bare}));
    assert_eq!(t.levels(&a), ["RDC", "R+1", "R+2"]);
    assert!(t.layer_names(&a).contains(&"Relevé".to_owned()));
    let info = t.ws.docs[&a].project.info.clone();
    assert!(info.client.is_none() && info.site_address.is_none());
    assert_eq!(
        info.designer.as_ref().unwrap().company_name.as_deref(),
        Some("Rénov Bourgogne")
    );
    assert!(t.ws.docs[&a].assets.contains_key(logo.as_str().unwrap()));
    assert_eq!(t.describe(&a)["totals"]["objects"].as_u64().unwrap(), 3);
    assert_eq!(t.ws.docs[&a].project.name, "Durand");
    assert_ne!(
        t.ws.docs[&a].project.id.to_string(),
        bare,
        "nouvel identifiant de projet"
    );
    // Depuis le gabarit avec objets : les murs sont là, toujours sans client (REQ-10).
    let b = t.new_doc(json!({"name": "Leroy", "template_id": full}));
    let walls = t.run(
        "project.describe",
        json!({"doc": b, "categories": ["wall"]}),
    )["levels"][0]["counts"]["wall"]
        .clone();
    assert_eq!(walls, 4);
    assert!(t.ws.docs[&b].project.info.client.is_none());
}
