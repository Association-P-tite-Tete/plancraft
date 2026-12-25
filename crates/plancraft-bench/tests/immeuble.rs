//! S26.1 : immeuble de 20 logements (REQ-01, REQ-02).

use plancraft_bench::immeuble::{
    depassements, empreintes, rapport, Mesure, Seuils, LEVELS, OPERATIONS, SHEETS,
};
use plancraft_bench::{immeuble, work_dir};
use serde_json::json;

/// REQ-01 : 4 niveaux, 20 lots de logement, toutes les catégories d'objets.
#[test]
fn req01_quatre_niveaux_vingt_logements() {
    let mut b = immeuble();
    assert_eq!(b.project().levels.len(), LEVELS);
    let lots = b.ok("lot.report", json!({}));
    let dwellings = lots["lots"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "dwelling")
        .inspect(|l| {
            // Chaque logement a au moins deux pièces (jour et nuit) sur un seul niveau.
            let levels = l["levels"].as_array().unwrap();
            assert_eq!(levels.len(), 1, "{l}");
            assert!(levels[0]["rooms"].as_array().unwrap().len() >= 2, "{l}");
        })
        .count();
    assert_eq!(dwellings, 20, "{lots}");
    assert!(
        lots["unassigned_rooms"].as_array().unwrap().is_empty(),
        "{lots}"
    );
    let d = b.ok("project.describe", json!({"detail": "summary"}));
    let mut counts = std::collections::BTreeMap::<String, u64>::new();
    for level in d["levels"].as_array().unwrap() {
        for (k, v) in level["counts"].as_object().unwrap() {
            *counts.entry(k.clone()).or_default() += v.as_u64().unwrap();
        }
    }
    for category in [
        "wall",
        "door",
        "window",
        "room",
        "stair",
        "electrical",
        "plumbing",
        "pipe",
        "cabinet",
    ] {
        assert!(
            counts.get(category).copied().unwrap_or(0) > 0,
            "{category} : {counts:?}"
        );
    }
    let sheets = b.ok("sheet.list", json!({}))["sheets"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(sheets, SHEETS);
}

/// REQ-02 : deux générations donnent le même fichier, octet pour octet.
#[test]
fn req02_reproductible() {
    let dir = work_dir();
    let (a, b) = (
        dir.join("immeuble-a.plancraft"),
        dir.join("immeuble-b.plancraft"),
    );
    immeuble().save(&a);
    immeuble().save(&b);
    let (a, b) = (std::fs::read(a).unwrap(), std::fs::read(b).unwrap());
    assert!(a == b, "fichiers différents");
}

/// REQ-09 : un seuil abaissé à 1 ms fait échouer le verdict en nommant l'opération.
#[test]
fn req09_seuil_depasse_nomme_l_operation() {
    let text =
        include_str!("../seuils.toml").replace("\"wall.update\" = 50", "\"wall.update\" = 0.001");
    let seuils = Seuils::parse(&text).unwrap();
    let mesures = vec![Mesure {
        operation: "wall.update".into(),
        runs: 20,
        median_ms: 0.8,
        max_ms: 1.0,
    }];
    let over = depassements(&mesures, &seuils);
    assert_eq!(over.len(), 1);
    assert_eq!(over[0].operation, "wall.update");
    assert!(rapport(&mesures, &seuils).contains("| `wall.update` | 20 | 0.8 | 1.0 | 0 | dépassé |"));
    // Seuils du dépôt : les sept opérations, rien d'autre.
    assert_eq!(Seuils::depot().0.len(), OPERATIONS.len());
    assert!(
        Seuils::parse("\"wall.update\" = 50").is_err(),
        "seuils manquants"
    );
    assert!(
        Seuils::parse("\"autre\" = 50").is_err(),
        "opération inconnue"
    );
}

/// REQ-10 : le profil d'une opération est écrit en piles repliées.
#[cfg(unix)]
#[test]
fn req10_profil_ecrit() {
    use plancraft_bench::immeuble::profil;
    let mut b = immeuble();
    let path = profil(&mut b, "surface.report").expect("profil");
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.lines().all(|l| l
        .rsplit_once(' ')
        .is_some_and(|(_, n)| n.parse::<u64>().is_ok())));
}

/// REQ-11 : les sorties des commandes mesurées ne changent pas (empreintes de référence). Après
/// un changement voulu des résultats : `PLANCRAFT_UPDATE_FIXTURES=1 cargo test -p plancraft-bench`.
#[test]
fn req11_empreintes_inchangees() {
    let got = empreintes(&mut immeuble());
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("empreintes.json");
    if std::env::var_os("PLANCRAFT_UPDATE_FIXTURES").is_some() {
        std::fs::write(&path, serde_json::to_string_pretty(&got).unwrap() + "\n").unwrap();
    }
    let want: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(got, want);
}
