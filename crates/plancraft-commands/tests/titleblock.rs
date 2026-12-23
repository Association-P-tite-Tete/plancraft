//! S11.2 : cartouches des feuilles (`titleblock.*`) et indices (`sheet.revision.add`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::titleblock::{revision_index, templates, AUTO_FIELDS};
use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        // 2026-12-13 10:00 UTC.
        1_797_156_000_000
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
    fn new(language: &str) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison Martin", "language": language}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, doc }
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
        self.run(name, input).expect_err("erreur attendue")
    }

    fn sheet(&mut self, name: &str) -> String {
        self.ok(
            "sheet.create",
            json!({"name": name, "format": "A3", "orientation": "landscape"}),
        )["sheet_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn level(&self) -> String {
        self.ws.docs[&self.doc].project.levels[0].id.to_string()
    }

    fn view(&mut self, scale: &str) -> String {
        let l = self.level();
        self.ok(
            "view.save",
            json!({"name": format!("Plan {scale}"), "level_id": l, "scale": scale, "bbox": [0, 0, 5000, 5000]}),
        )["view_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// Champs du cartouche de la feuille `id` : nom → (libellé, valeur).
    fn fields(&mut self, id: &str) -> Vec<(String, String, String)> {
        let out = self.ok("sheet.list", json!({}));
        let s = out["sheets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["sheet_id"] == id)
            .unwrap()
            .clone();
        s["titleblock"]["fields"]
            .as_array()
            .unwrap_or(&Vec::new())
            .iter()
            .map(|f| {
                (
                    f["name"].as_str().unwrap().to_owned(),
                    f["label"].as_str().unwrap().to_owned(),
                    f["value"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }

    fn value(&mut self, id: &str, field: &str) -> String {
        self.fields(id)
            .into_iter()
            .find(|(n, _, _)| n == field)
            .unwrap_or_else(|| panic!("champ {field} absent"))
            .2
    }

    fn fill_info(&mut self) {
        self.ok(
            "project.set_info",
            json!({
                "client": {"name": "M. et Mme Martin"},
                "designer": {"company_name": "Atelier Exemple"},
                "site_address": {"lines": ["3 rue des Tilleuls"], "postal_code": "21000", "city": "Dijon"}
            }),
        );
    }
}

/// Modèles fournis cohérents : champs connus, zones dans le cadre, chaque champ libre a sa zone.
#[test]
fn modeles_coherents() {
    for t in templates() {
        for z in &t.zones {
            assert!(
                AUTO_FIELDS.contains(&z.field.as_str()) || t.is_free(&z.field),
                "{} : champ {} inconnu",
                t.id,
                z.field
            );
            let [x, y, w, h] = z.rect;
            assert!(x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0);
            assert!(x + w <= t.size_mm[0] + 1e-9 && y + h <= t.size_mm[1] + 1e-9);
        }
        for f in &t.free_fields {
            assert!(t.zones.iter().any(|z| &z.field == f), "{} : {f}", t.id);
            assert!(!AUTO_FIELDS.contains(&f.as_str()));
        }
        for f in AUTO_FIELDS {
            assert!(
                t.zones.iter().any(|z| z.field == f),
                "{} : {f} manque",
                t.id
            );
        }
    }
    assert_eq!(revision_index(0), "A");
    assert_eq!(revision_index(1), "B");
    assert_eq!(revision_index(25), "Z");
    assert_eq!(revision_index(26), "AA");
}

#[test]
fn req01_au_moins_deux_modeles() {
    let mut t = T::new("fr");
    let out = t.ok("titleblock.list", json!({}));
    let list = out["titleblocks"].as_array().unwrap();
    assert!(list.len() >= 2);
    for tb in list {
        assert!(!tb["name"].as_str().unwrap().is_empty());
        assert!(tb["fields"].as_array().unwrap().len() >= AUTO_FIELDS.len());
    }
    assert_eq!(list[0]["name"], "Bandeau compact");
}

#[test]
fn req02_application_a_trois_feuilles_et_annulation() {
    let mut t = T::new("fr");
    let ids: Vec<String> = ["RDC", "Étage", "Coupes"]
        .iter()
        .map(|n| t.sheet(n))
        .collect();
    let out = t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": ids}),
    );
    assert_eq!(out["count"], 3);
    let sheets = &t.ws.docs[&t.doc].project.sheets;
    assert!(sheets
        .iter()
        .all(|s| s.titleblock.as_ref().unwrap().template_id == "compact"));
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc]
        .project
        .sheets
        .iter()
        .all(|s| s.titleblock.is_none()));
    // Erreurs.
    let e = t.err(
        "titleblock.apply",
        json!({"titleblock_id": "inconnu", "sheet_ids": [ids[0]]}),
    );
    assert_eq!(e.code, "titleblock_not_found");
    let e = t.err(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [ids[0], "01900000-0000-7000-8000-0000000000ff"]}),
    );
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("sheet_not_found", "/sheet_ids/1")
    );
    assert!(t.ws.docs[&t.doc]
        .project
        .sheets
        .iter()
        .all(|s| s.titleblock.is_none()));
}

#[test]
fn req03_champs_automatiques() {
    let mut t = T::new("fr");
    t.fill_info();
    let a = t.sheet("Plan du rez-de-chaussée");
    let b = t.sheet("Plan de l'étage");
    let v = t.view("1:50");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a, "view_id": v, "rect_mm": [20, 20, 200, 150]}),
    );
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a, b]}),
    );
    assert_eq!(t.value(&a, "company"), "Atelier Exemple");
    assert_eq!(t.value(&a, "client"), "M. et Mme Martin");
    assert_eq!(
        t.value(&a, "site_address"),
        "3 rue des Tilleuls, 21000 Dijon"
    );
    assert_eq!(t.value(&a, "project"), "Maison Martin");
    assert_eq!(t.value(&a, "sheet_title"), "Plan du rez-de-chaussée");
    assert_eq!(t.value(&a, "sheet_number"), "1/2");
    assert_eq!(t.value(&b, "sheet_number"), "2/2");
    assert_eq!(t.value(&a, "scale"), "1:50");
    assert_eq!(t.value(&a, "date"), "2026-12-13");
    assert_eq!(t.value(&a, "revision"), "");
}

#[test]
fn req04_echelles_multiples() {
    let mut t = T::new("fr");
    let a = t.sheet("Plans");
    let v50 = t.view("1:50");
    let v100 = t.view("1:100");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a, "view_id": v100, "rect_mm": [20, 20, 150, 150]}),
    );
    t.ok(
        "viewport.add",
        json!({"sheet_id": a, "view_id": v50, "rect_mm": [200, 20, 150, 150]}),
    );
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a]}),
    );
    assert_eq!(t.value(&a, "scale"), "1:50, 1:100");
    for (i, s) in ["1:20", "1:200"].iter().enumerate() {
        let v = t.view(s);
        t.ok(
            "viewport.add",
            json!({"sheet_id": a, "view_id": v, "rect_mm": [20 + 60 * i, 200, 50, 50]}),
        );
    }
    assert_eq!(t.value(&a, "scale"), "Échelles multiples");
}

#[test]
fn req05_champs_libres() {
    let mut t = T::new("fr");
    let a = t.sheet("Plans");
    // Sans cartouche : aucun champ libre.
    let e = t.err(
        "titleblock.set_fields",
        json!({"sheet_id": a, "fields": {"phase": "APD"}}),
    );
    assert_eq!(e.code, "unknown_field");
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a]}),
    );
    t.ok(
        "titleblock.set_fields",
        json!({"sheet_id": a, "fields": {"phase": "APD", "drawn_by": "C. P."}}),
    );
    assert_eq!(t.value(&a, "phase"), "APD");
    assert_eq!(t.value(&a, "drawn_by"), "C. P.");
    let e = t.err(
        "titleblock.set_fields",
        json!({"sheet_id": a, "fields": {"client": "X"}}),
    );
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("unknown_field", "/fields/client")
    );
    let e = t.err(
        "titleblock.set_fields",
        json!({"sheet_id": "01900000-0000-7000-8000-0000000000ff", "fields": {}}),
    );
    assert_eq!(e.code, "sheet_not_found");
    // Valeur vide : champ effacé ; annulation : valeur précédente.
    t.ok(
        "titleblock.set_fields",
        json!({"sheet_id": a, "fields": {"phase": ""}}),
    );
    assert_eq!(t.value(&a, "phase"), "");
    t.ok("history.undo", json!({}));
    assert_eq!(t.value(&a, "phase"), "APD");
    // Changer de modèle garde les champs libres qu'il connaît.
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "column", "sheet_ids": [a]}),
    );
    assert_eq!(t.value(&a, "phase"), "APD");
    assert_eq!(t.value(&a, "checked_by"), "");
}

#[test]
fn req06_indices_a_puis_b() {
    let mut t = T::new("fr");
    let a = t.sheet("Plans");
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a]}),
    );
    let out = t.ok(
        "sheet.revision.add",
        json!({"sheet_ids": [a], "description": "Première diffusion", "date": "2026-12-01"}),
    );
    assert_eq!(out["revisions"][0]["index"], "A");
    let out = t.ok(
        "sheet.revision.add",
        json!({"sheet_ids": [a], "description": "Cuisine déplacée"}),
    );
    assert_eq!(out["revisions"][0]["index"], "B");
    assert_eq!(out["date"], "2026-12-13");
    let list = t.ok("sheet.list", json!({}));
    let revs = &list["sheets"][0]["revisions"];
    assert_eq!(revs[0]["index"], "A");
    assert_eq!(revs[0]["date"], "2026-12-01");
    assert_eq!(revs[1]["index"], "B");
    assert_eq!(revs[1]["description"], "Cuisine déplacée");
    assert_eq!(t.value(&a, "revision"), "B");
    assert_eq!(t.value(&a, "date"), "2026-12-13");
    // Annulation : retire l'indice.
    t.ok("history.undo", json!({}));
    assert_eq!(t.value(&a, "revision"), "A");
    assert_eq!(t.value(&a, "date"), "2026-12-01");
    // Erreurs.
    let e = t.err(
        "sheet.revision.add",
        json!({"sheet_ids": [a], "description": "x", "date": "13/12/2026"}),
    );
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/date")
    );
    let e = t.err(
        "sheet.revision.add",
        json!({"sheet_ids": ["01900000-0000-7000-8000-0000000000ff"], "description": "x"}),
    );
    assert_eq!(e.code, "sheet_not_found");
}

#[test]
fn req07_mise_a_jour_depuis_le_projet() {
    let mut t = T::new("fr");
    t.fill_info();
    let a = t.sheet("Plans");
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a]}),
    );
    assert_eq!(t.value(&a, "client"), "M. et Mme Martin");
    t.ok(
        "project.set_info",
        json!({"client": {"name": "Mme Durand"}}),
    );
    assert_eq!(t.value(&a, "client"), "Mme Durand");
    t.ok("sheet.update", json!({"sheet_id": a, "name": "Plan masse"}));
    assert_eq!(t.value(&a, "sheet_title"), "Plan masse");
    t.sheet("Façades");
    assert_eq!(t.value(&a, "sheet_number"), "1/2");
}

#[test]
fn req08_logo_absent_zone_vide() {
    let mut t = T::new("fr");
    let a = t.sheet("Plans");
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a]}),
    );
    assert_eq!(t.value(&a, "logo"), "");
    assert_eq!(t.value(&a, "company"), "");
}

#[test]
fn req09_libelles_dans_la_langue_du_projet() {
    for (lang, label, name) in [
        ("en", "Client", "Compact band"),
        ("fr", "Client", "Bandeau compact"),
    ] {
        let mut t = T::new(lang);
        let a = t.sheet("Plans");
        t.ok(
            "titleblock.apply",
            json!({"titleblock_id": "compact", "sheet_ids": [a]}),
        );
        let f = t.fields(&a);
        let get = |n: &str| f.iter().find(|x| x.0 == n).unwrap().1.clone();
        assert_eq!(get("client"), label);
        let list = t.ok("titleblock.list", json!({}));
        assert_eq!(list["titleblocks"][0]["name"], name);
        if lang == "en" {
            assert_eq!(get("site_address"), "Site address");
            assert_eq!(get("scale"), "Scale");
        } else {
            assert_eq!(get("site_address"), "Adresse du chantier");
            assert_eq!(get("scale"), "Échelle");
        }
    }
}
