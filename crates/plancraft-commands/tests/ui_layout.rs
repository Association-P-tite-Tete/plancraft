//! Tests de la story S24.2 : panneaux déclarés (`data/ui/panels.json`) et disposition des
//! panneaux (`ui.panels.list`, `ui.layout.get`, `ui.layout.set`).

use std::path::PathBuf;
use std::sync::Arc;

use plancraft_commands::ui_layout::{self, Slot};
use plancraft_commands::{registry, SystemEnv, Workspace};
use serde_json::{json, Value};

/// Dossier de données temporaire, supprimé à la fin du test.
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("plancraft-s242-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    /// Espace de travail neuf sur ce dossier : un redémarrage de l'application.
    fn ws(&self) -> Workspace {
        Workspace::new(Arc::new(SystemEnv::with_data_dir(self.0.clone())))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(ws: &mut Workspace, name: &str, input: Value) -> Result<Value, (String, String)> {
    registry()
        .execute(name, input, ws)
        .map(|r| r.output)
        .map_err(|e| (e.code, e.path))
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| {
            p.as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| p["id"].as_str().unwrap().to_owned())
        })
        .collect()
}

#[test]
fn req01_panneaux_migres_declares_avec_emplacement_et_icone() {
    let decl = ui_layout::declared();
    for id in ["inspector", "journal", "library", "phases"] {
        let p = decl
            .iter()
            .find(|p| p.id == id)
            .unwrap_or_else(|| panic!("{id} déclaré"));
        assert!(!p.icon.is_empty() && !p.component.is_empty(), "{id}");
        assert!(
            !p.refresh.is_empty(),
            "{id} : commandes de rafraîchissement"
        );
    }
    // Chaque commande de rafraîchissement existe et ne fait que lire.
    let reg = registry();
    for p in decl {
        for c in &p.refresh {
            let mut ws = Workspace::new(Arc::new(SystemEnv::with_data_dir(std::env::temp_dir())));
            let d = reg
                .execute("command.describe", json!({ "name": c }), &mut ws)
                .unwrap_or_else(|e| panic!("{} : {c} inconnue ({e:?})", p.id));
            assert_eq!(d.output["kind"], "read", "{} : {c}", p.id);
        }
    }
    // Chaque icône existe dans le manifeste.
    let manifest: Value =
        serde_json::from_str(include_str!("../../../assets/icons/manifest.json")).unwrap();
    let icons: Vec<&str> = manifest["icons"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["id"].as_str())
        .collect();
    for p in decl {
        assert!(
            icons.contains(&p.icon.as_str()),
            "icône {} de {}",
            p.icon,
            p.id
        );
    }
}

#[test]
fn req02_liste_selon_le_mode_et_noms_traduits() {
    let dir = Dir::new("liste");
    let mut ws = dir.ws();
    let simple = run(&mut ws, "ui.panels.list", json!({ "mode": "simple" })).unwrap();
    let advanced = run(&mut ws, "ui.panels.list", json!({ "mode": "advanced" })).unwrap();
    assert!(!ids(&simple["panels"]).contains(&"phases".to_owned()));
    assert!(ids(&advanced["panels"]).contains(&"phases".to_owned()));
    assert_eq!(simple["panels"][0]["id"], "outline");
    let inspector = &simple["panels"][1];
    assert_eq!(inspector["id"], "inspector");
    assert_eq!(inspector["name"], "Propriétés");
    assert_eq!(inspector["slot"], "right");
    let en = run(
        &mut ws,
        "ui.panels.list",
        json!({ "mode": "simple", "lang": "en" }),
    )
    .unwrap();
    assert_eq!(en["panels"][1]["name"], "Properties");
    // Sans mode : celui choisi par `mode.set`.
    run(&mut ws, "mode.set", json!({ "mode": "simple" })).unwrap();
    let current = run(&mut ws, "ui.panels.list", json!({})).unwrap();
    assert_eq!(current, simple);
}

#[test]
fn req09_req10_fermer_un_panneau_et_redemarrer() {
    let dir = Dir::new("disposition");
    let mut ws = dir.ws();
    let initial = run(&mut ws, "ui.layout.get", json!({})).unwrap();
    assert_eq!(
        ids(&initial["slots"]["right"]),
        ["outline", "inspector", "library", "journal"]
    );
    assert_eq!(initial["active"]["right"], "outline");
    // Fermeture du Journal et déplacement de la Bibliothèque en bas.
    let set = run(
        &mut ws,
        "ui.layout.set",
        json!({ "slots": { "left": [], "right": ["inspector"], "bottom": ["library"] },
                "sizes": { "right": 320 } }),
    )
    .unwrap();
    assert_eq!(set["active"]["bottom"], "library");
    let got = run(&mut ws, "ui.layout.get", json!({})).unwrap();
    assert_eq!(got, set);
    assert!(!ids(&got["slots"]["right"]).contains(&"journal".to_owned()));
    // Redémarrage : nouvel environnement sur le même dossier de données.
    let mut again = dir.ws();
    assert_eq!(run(&mut again, "ui.layout.get", json!({})).unwrap(), set);
    // Préférence hors projet : aucune entrée d'historique, aucun document.
    assert!(again.docs.is_empty());
}

#[test]
fn req11_disposition_citant_un_panneau_inconnu() {
    let dir = Dir::new("inconnu");
    // Disposition enregistrée par une version précédente.
    std::fs::create_dir_all(dir.0.join("ui")).unwrap();
    std::fs::write(
        dir.0.join("ui/layout.json"),
        r#"{"slots":{"right":["ancien-panneau","inspector","journal"]},"active":{"right":"ancien-panneau"}}"#,
    )
    .unwrap();
    let mut ws = dir.ws();
    let got = run(&mut ws, "ui.layout.get", json!({})).unwrap();
    // S24.22 : le panneau Objets prend la première place d'une disposition plus ancienne.
    assert_eq!(
        ids(&got["slots"]["right"]),
        ["outline", "inspector", "journal"]
    );
    assert_eq!(got["active"]["right"], "outline");
    // Une fois la disposition enregistrée à nouveau, le fermer dure.
    let without = json!({ "slots": { "left": [], "right": ["inspector"], "bottom": [] } });
    run(&mut ws, "ui.layout.set", without).unwrap();
    let got = run(&mut dir.ws(), "ui.layout.get", json!({})).unwrap();
    assert_eq!(ids(&got["slots"]["right"]), ["inspector"]);
    // Écrire un panneau inconnu est refusé.
    let err = run(
        &mut ws,
        "ui.layout.set",
        json!({ "slots": { "right": ["ancien-panneau"] } }),
    )
    .unwrap_err();
    assert_eq!(err.0, "invalid_input");
    assert_eq!(err.1, "/slots/right");
    // La disposition par défaut couvre les trois emplacements.
    let d = ui_layout::default_layout();
    assert_eq!(d.slots.len(), Slot::ALL.len());
}
