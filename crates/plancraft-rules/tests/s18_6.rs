//! S18.6 : règles garde-corps, escaliers et DTU recoupées sur des sources publiques.

use plancraft_rules::{Nature, Referential, Status};

const IDS: [&str; 10] = [
    "fr.construction.dtu_editions",
    "fr.construction.guardrail_gaps",
    "fr.plumbing.waste_diameter",
    "fr.plumbing.waste_slope",
    "fr.safety.guardrail_height",
    "fr.safety.window_guard",
    "fr.stairs.blondel",
    "fr.stairs.headroom",
    "fr.stairs.new_dwelling",
    "fr.stairs.riser_height",
];

/// Règles qui restent en attente après la relecture : clauses de normes sans texte intégral et
/// repère de conception à confirmer.
const UNVERIFIED: [&str; 4] = [
    "fr.construction.guardrail_gaps",
    "fr.plumbing.waste_diameter",
    "fr.plumbing.waste_slope",
    "fr.stairs.riser_height",
];

/// REQ-04, REQ-06 : chaque règle porte version, lien et date de consultation, et au moins trois
/// cas chiffrés qui passent.
#[test]
fn req04_req06_sources_et_cas() {
    let fr = Referential::builtin().pack("FR").unwrap();
    for id in IDS {
        let r = fr.rules().iter().find(|r| r.id == id).expect(id);
        assert!(r.cases.len() >= 3, "{id} : {} cas", r.cases.len());
        r.run_cases()
            .unwrap_or_else(|(k, d)| panic!("{id} cas {k} : {d}"));
        for v in &r.versions {
            let s = &v.source;
            assert!(!s.version.is_empty(), "{id}");
            assert!(
                s.url.as_deref().is_some_and(|u| u.starts_with("https://")),
                "{id}"
            );
            assert_eq!(s.consulted_on.as_deref(), Some("2026-12-19"), "{id}");
            // REQ-07 : après la relecture du 19 décembre 2026, les règles sur un texte officiel
            // ou un guide public sont vérifiées ; les clauses de normes sans texte intégral et le
            // repère de hauteur de marche restent en attente.
            let expected = if UNVERIFIED.contains(&id) {
                Status::Unverified
            } else {
                Status::Verified
            };
            assert_eq!(v.status, expected, "{id} {}", v.valid_from);
        }
    }
}

/// REQ-01 : la norme garde-corps change d'édition au 1er juin 2025 ; la hauteur réglementaire
/// vient du Code de la construction.
#[test]
fn req01_garde_corps() {
    let r = Referential::builtin();
    let old = r
        .get("fr.construction.guardrail_gaps", "2025-05-31")
        .unwrap();
    assert_eq!(old.number("small_gap_up_to"), None);
    assert_eq!(old.version.parameters["verdict"].value, "manual_review");
    let new = r
        .get("fr.construction.guardrail_gaps", "2025-06-01")
        .unwrap();
    assert_eq!(new.number("small_gap_up_to"), Some(800.0));
    assert_eq!(new.number("low_zone"), Some(600.0));
    let h = r.get("fr.safety.guardrail_height", "2026-12-19").unwrap();
    assert_eq!(h.number("min_height"), Some(1000.0));
    assert_eq!(h.number("reduced_min_height"), Some(800.0));
    assert_eq!(h.version.source.article, "R134-59");
    let before = r.get("fr.safety.guardrail_height", "2021-06-30").unwrap();
    assert_eq!(before.version.source.article, "R111-15");
}

/// REQ-02 : règles de l'art d'escalier et escalier de logement neuf (texte réglementaire).
#[test]
fn req02_escaliers() {
    let r = Referential::builtin();
    let fr = r.pack("FR").unwrap();
    for id in [
        "fr.stairs.blondel",
        "fr.stairs.riser_height",
        "fr.stairs.headroom",
    ] {
        let rule = fr.rules().iter().find(|x| x.id == id).unwrap();
        assert_eq!(rule.nature, Nature::Practice, "{id}");
    }
    let n = r.get("fr.stairs.new_dwelling", "2026-12-19").unwrap();
    assert_eq!(n.number("max_riser"), Some(180.0));
    assert_eq!(n.number("min_going"), Some(240.0));
    assert!(r.get("fr.stairs.new_dwelling", "2016-03-31").is_err());
}
