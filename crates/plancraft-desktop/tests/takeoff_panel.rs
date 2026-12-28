//! S24.12 : appels du panneau Métrés et estimation par `ui_call`, comme les fait le composant
//! (apps/shared/ui/takeoff) : marge sans écriture (REQ-04), figer en une opération (REQ-07,
//! REQ-08), export (REQ-11), objets d'une ligne sélectionnés (REQ-12).

use std::sync::Arc;

use plancraft_commands::SystemEnv;
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("plancraft-metres-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn app(&self) -> Desktop {
        let env = Arc::new(SystemEnv::with_data_dir(self.0.join("donnees")));
        let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
        d.resize(800, 600);
        d
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Projet avec une cloison de 4 m et un prix de bibliothèque pour les cloisons.
fn project(d: &mut Desktop) -> String {
    d.new_project("Métrés").unwrap();
    let level = d.status().level_id.unwrap().to_string();
    let wall = d
        .ui_call(
            "partition.create",
            json!({ "level_id": level, "points": [[0, 0], [4000, 0]], "closed": false, "height": 2500 }),
        )
        .unwrap()["wall_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    d.ui_call(
        "pricebook.set",
        json!({ "scope": "user", "code": "CLO-BA13", "label": "Placo BA13", "unit": "m2",
                "unit_price_cents": 2500, "vat_rate": 10, "category": "partition" }),
    )
    .unwrap();
    wall
}

fn history(d: &mut Desktop) -> usize {
    d.ui_call("history.list", json!({})).unwrap()["ops"]
        .as_array()
        .unwrap()
        .len()
}

/// REQ-04 : la marge change les totaux sans écrire dans le projet.
#[test]
fn req04_marge_sans_ecriture() {
    let dir = Dir::new("marge");
    let mut d = dir.app();
    project(&mut d);
    let n = history(&mut d);
    let plain = d.ui_call("estimate.build", json!({})).unwrap();
    let margin = d
        .ui_call("estimate.build", json!({ "margin_pct": 15 }))
        .unwrap();
    let ht = |v: &Value| v["totals"]["ht_cents"].as_i64().unwrap();
    assert!(ht(&margin) > ht(&plain));
    assert_eq!(history(&mut d), n);
}

/// REQ-07, REQ-08 : figer copie le prix dans le projet en une opération ; annuler le retire.
#[test]
fn req07_req08_figer_et_annuler() {
    let dir = Dir::new("figer");
    let mut d = dir.app();
    project(&mut d);
    let n = history(&mut d);
    let out = d.ui_call("pricebook.freeze", json!({})).unwrap();
    assert_eq!(out["frozen"][0]["code"], "CLO-BA13");
    assert_eq!(history(&mut d), n + 1);
    let listed = d
        .ui_call("pricebook.list", json!({ "scope": "project" }))
        .unwrap();
    assert_eq!(listed["items"].as_array().unwrap().len(), 1);
    d.ui_call("history.undo", json!({})).unwrap();
    let listed = d
        .ui_call("pricebook.list", json!({ "scope": "project" }))
        .unwrap();
    assert_eq!(listed["items"], json!([]));
}

/// REQ-11 : export ODS de l'estimation et XLSX du métré, fichiers écrits.
#[test]
fn req11_export() {
    let dir = Dir::new("export");
    let mut d = dir.app();
    project(&mut d);
    let ods = dir.0.join("estimation.ods");
    let out = d
        .ui_call(
            "estimate.export",
            json!({ "path": ods.to_str().unwrap(), "format": "ods" }),
        )
        .unwrap();
    assert!(out["rows"].as_u64().unwrap() >= 1);
    assert!(std::fs::metadata(&ods).unwrap().len() > 0);
    let xlsx = dir.0.join("metres.xlsx");
    d.ui_call(
        "takeoff.export",
        json!({ "path": xlsx.to_str().unwrap(), "format": "xlsx", "group_by": ["lot"] }),
    )
    .unwrap();
    assert!(std::fs::metadata(&xlsx).unwrap().len() > 0);
}

/// REQ-12 : les objets d'une ligne de métré deviennent la sélection et la vue les cadre.
#[test]
fn req12_aller_aux_objets() {
    let dir = Dir::new("objets");
    let mut d = dir.app();
    let wall = project(&mut d);
    let takeoff = d
        .ui_call("takeoff.compute", json!({ "group_by": ["lot"] }))
        .unwrap();
    let row = takeoff["totals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["category"] == "partition")
        .unwrap()
        .clone();
    assert_eq!(row["object_ids"], json!([wall]));
    let sel = d
        .ui_call("selection.set", json!({ "object_ids": row["object_ids"] }))
        .unwrap();
    assert_eq!(sel["object_ids"], json!([wall]));
    d.ui_call(
        "view.fit",
        json!({ "view_id": "plan", "object_ids": row["object_ids"] }),
    )
    .unwrap();
}

/// Un tableau donné sans dossier va à côté du projet, sinon dans les documents ; le chemin rendu
/// est entier, et seuls les fichiers écrits ici se montrent dans le système.
#[test]
fn tableau_sans_dossier() {
    let dir = Dir::new("dossier");
    let (documents, beside) = (dir.0.join("documents"), dir.0.join("projets"));
    std::fs::create_dir_all(&documents).unwrap();
    std::fs::create_dir_all(&beside).unwrap();
    let mut d = dir.app();
    d.set_files_dir(documents.clone());
    project(&mut d);
    let export = |d: &mut Desktop| {
        let out = d.ui_call(
            "takeoff.export",
            json!({ "path": "metres.csv", "format": "csv" }),
        );
        out.unwrap()["path"].as_str().unwrap().to_owned()
    };
    let path = export(&mut d);
    assert_eq!(std::path::Path::new(&path), documents.join("metres.csv"));
    assert!(std::path::Path::new(&path).exists());
    assert!(d.wrote(&path));
    assert!(!d.wrote(&documents.join("autre.csv").to_string_lossy()));

    // Un tableau du même nom, peut-être retouché, n'est jamais remplacé.
    std::fs::write(&path, "retouché").unwrap();
    let second = export(&mut d);
    assert_eq!(
        std::path::Path::new(&second),
        documents.join("metres 2.csv")
    );
    assert!(std::fs::metadata(&second).unwrap().len() > 0);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "retouché");
    assert!(export(&mut d).ends_with("metres 3.csv"));
    // Un chemin entier est un choix : il est remplacé.
    d.ui_call("takeoff.export", json!({ "path": second, "format": "csv" }))
        .unwrap();
    assert!(!documents.join("metres 4.csv").exists());
    // Export refusé : la place prise est rendue.
    d.ui_call(
        "takeoff.export",
        json!({ "path": "refus.csv", "format": "csv", "group_by": ["inconnu"] }),
    )
    .unwrap_err();
    assert!(!documents.join("refus.csv").exists());

    let saved = beside.join("maison.plancraft");
    d.ui_call("project.save", json!({ "path": saved.to_string_lossy() }))
        .unwrap();
    let path = export(&mut d);
    assert_eq!(std::path::Path::new(&path), beside.join("metres.csv"));
}
