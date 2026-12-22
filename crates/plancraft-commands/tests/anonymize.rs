//! S11.9 : données personnelles marquées dans le schéma, copie anonymisée du projet et aperçu
//! (`export.anonymize_preview`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::anonymize::{anonymize, ExportAnonymizePreview};
use plancraft_commands::{registry, Env, Registry, Workspace};
use plancraft_model::PERSONAL_FIELDS;
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_674_400_000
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
        let mut reg = registry();
        reg.register_query(ExportAnonymizePreview).unwrap();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Rénovation"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, doc }
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn fill(&mut self) {
        self.ok(
            "project.set_info",
            json!({
                "client": {
                    "name": "M. Dupont",
                    "address": {"lines": ["5 allée des Roses"], "postal_code": "21000", "city": "Dijon"},
                    "phone": "06 12 34 56 78",
                    "email": "dupont@example.org"
                },
                "site_address": {"lines": ["12 rue des Tilleuls"], "postal_code": "21121", "city": "Fontaine"},
                "cadastral_refs": ["AB 123", " "]
            }),
        );
    }
}

/// Chemins JSON des propriétés marquées `x-plancraft-personal` dans un schéma.
fn marked(schema: &Value) -> Vec<String> {
    fn resolve<'a>(root: &'a Value, v: &'a Value) -> &'a Value {
        match v.get("$ref").and_then(Value::as_str) {
            Some(r) => root.pointer(r.trim_start_matches('#')).unwrap_or(v),
            None => v,
        }
    }
    fn walk(root: &Value, v: &Value, path: &str, out: &mut Vec<String>, depth: usize) {
        if depth > 4 {
            return;
        }
        let v = resolve(root, v);
        for alt in ["anyOf", "oneOf", "allOf"] {
            for x in v.get(alt).and_then(Value::as_array).into_iter().flatten() {
                walk(root, x, path, out, depth);
            }
        }
        for (k, p) in v
            .get("properties")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let child = format!("{path}/{k}");
            if p.get("x-plancraft-personal").is_some() {
                out.push(child.clone());
            }
            walk(root, p, &child, out, depth + 1);
        }
    }
    let mut out = Vec::new();
    walk(schema, schema, "", &mut out, 0);
    out.sort();
    out.dedup();
    out
}

/// REQ-02 : nom, adresses, téléphone, courriel et références cadastrales sont marqués
/// personnels dans le schéma du projet, et la liste du code les suit.
#[test]
fn req02_champs_marques() {
    let schema = serde_json::to_value(schemars::schema_for!(plancraft_model::Project)).unwrap();
    let mut expected: Vec<String> = PERSONAL_FIELDS
        .iter()
        .map(|(_, p)| (*p).to_owned())
        .collect();
    expected.sort();
    assert_eq!(marked(&schema), expected);
    let keys: Vec<&str> = PERSONAL_FIELDS.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        keys,
        [
            "client_name",
            "client_address",
            "phone",
            "email",
            "site_address",
            "cadastral_refs"
        ]
    );
}

/// REQ-01, REQ-03 : la copie remplace chaque champ par un libellé neutre traduit ; le projet
/// reste intact.
#[test]
fn req01_req03_copie_anonymisee() {
    let mut t = T::new();
    t.fill();
    let p = t.ws.docs[&t.doc].project.clone();
    assert_eq!(p.info.cadastral_refs, ["AB 123"]);
    let (q, removed) = anonymize(&p);
    assert_eq!(
        removed,
        [
            "client_name",
            "client_address",
            "phone",
            "email",
            "site_address",
            "cadastral_refs"
        ]
    );
    let c = q.info.client.as_ref().unwrap();
    assert_eq!(c.name.as_deref(), Some("Client"));
    assert_eq!(c.phone, None);
    assert_eq!(c.email, None);
    assert_eq!(
        c.address.as_ref().unwrap().lines,
        ["Adresse du client non communiquée"]
    );
    let site = q.info.site_address.as_ref().unwrap();
    assert_eq!(site.lines, ["Adresse du chantier non communiquée"]);
    assert_eq!(site.city, None);
    assert!(q.info.cadastral_refs.is_empty());
    assert_eq!(t.ws.docs[&t.doc].project, p);
    let text = serde_json::to_string(&q).unwrap();
    for secret in ["Dupont", "Roses", "Tilleuls", "06 12", "AB 123", "Fontaine"] {
        assert!(!text.contains(secret), "{secret}");
    }
    // Anglais.
    let mut en = p.clone();
    en.language = "en".into();
    let (q, _) = anonymize(&en);
    assert_eq!(
        q.info.site_address.unwrap().lines,
        ["Site address withheld"]
    );
}

/// REQ-05 : l'aperçu liste les champs retirés, sans répéter les valeurs entières.
#[test]
fn req05_apercu() {
    let mut t = T::new();
    let empty = t.ok("export.anonymize_preview", json!({}));
    assert_eq!(empty["fields"], json!([]));
    t.fill();
    let out = t.ok("export.anonymize_preview", json!({}));
    let fields = out["fields"].as_array().unwrap();
    let keys: Vec<&str> = fields.iter().map(|f| f["key"].as_str().unwrap()).collect();
    assert_eq!(
        keys,
        [
            "client_name",
            "client_address",
            "client_address",
            "phone",
            "email",
            "site_address",
            "site_address",
            "cadastral_refs"
        ]
    );
    assert_eq!(fields[0]["value_preview"], "M. …");
    assert_eq!(fields[0]["replacement"], "Client");
    assert!(!out.to_string().contains("Dupont"));
}

/// REQ-06 : un texte libre qui cite le client est signalé, et la reprise exacte d'une valeur est
/// remplacée dans la copie.
#[test]
fn req06_textes_libres() {
    let mut t = T::new();
    t.fill();
    let note = t.ok(
        "annotation.text",
        json!({"view_id": "plan", "point": [0, 0], "text": "Chez M. Dupont"}),
    );
    let out = t.ok("export.anonymize_preview", json!({}));
    let hits = out["free_text_hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0]["text"], "Chez M. Dupont");
    assert_eq!(hits[0]["keys"], json!(["client_name"]));
    assert_eq!(hits[0]["object_id"], note["annotation_id"]);
    let (q, _) = anonymize(&t.ws.docs[&t.doc].project);
    let text = serde_json::to_string(&q).unwrap();
    assert!(!text.contains("Dupont"));
    assert!(text.contains("Chez Client"));
    // Un mot du nom seul est signalé aussi.
    let sheet = t.ok(
        "sheet.create",
        json!({"name": "Plans maison DUPONT", "format": "A3", "orientation": "landscape"}),
    );
    let out = t.ok("export.anonymize_preview", json!({}));
    let hit = out["free_text_hits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["path"] == "/sheets/0/name")
        .cloned()
        .expect("nom de feuille signalé");
    assert_eq!(hit["object_id"], sheet["sheet_id"]);
}
