//! Tests de la story S18.9 dans le référentiel : filtrage des règles par profil réglementaire
//! et lecture à la date de référence du projet. Règles fictives, pour les tests seulement.

use plancraft_model::{
    HingeSide, Opening, OpeningKind, Project, ProjectId, RegulatoryProfile, Timestamp, Wall,
    WallAlignment, WallSide,
};
use plancraft_rules::{check, profile_warning, Referential, PROFILE_MISSING};
use serde_json::{json, Value};

/// Règle de passage de porte : deux versions (770 mm jusqu'en 2023, 800 mm ensuite), limitée
/// aux profils donnés (vide : tous).
fn door_rule(id: &str, profiles: &[&str]) -> Value {
    let mut r = json!({
        "id": id,
        "country": "FR",
        "domain": "accessibility",
        "summary": {"fr": "Règle de test : passage libre des portes au moins égal au minimum."},
        "check": {"evaluator": "min", "object": "door", "property": "clear_width",
                  "parameter": "min_width", "severity": "error"},
        "versions": [
            {
                "valid_from": "2015-01-01",
                "valid_until": "2023-01-01",
                "parameters": {"min_width": {"value": 770, "unit": "mm"}},
                "source": {"text": "Texte de test", "article": "1", "version": "2015", "url": "https://example.org/test-2015"},
                "status": "verified",
                "verified_on": "2026-12-09",
                "verified_by": "Test"
            },
            {
                "valid_from": "2023-01-01",
                "parameters": {"min_width": {"value": 800, "unit": "mm"}},
                "source": {"text": "Texte de test", "article": "1", "version": "2023", "url": "https://example.org/test-2023"},
                "status": "verified",
                "verified_on": "2026-12-09",
                "verified_by": "Test"
            }
        ],
        "cases": [
            {"name": "avant 2023", "date": "2022-06-01", "parameters": {"min_width": 770},
             "measure": 760, "finding": true},
            {"name": "depuis 2023", "date": "2024-06-01", "parameters": {"min_width": 800},
             "measure": 800, "finding": false}
        ]
    });
    if !profiles.is_empty() {
        r["profiles"] = json!(profiles);
    }
    r
}

fn referential() -> Referential {
    let text = json!({"rules": [
        door_rule("fr.accessibility.door_all", &[]),
        door_rule("fr.accessibility.door_new_sale", &["new_sale"]),
    ]})
    .to_string();
    Referential::load(&[("profiles.json", &text)]).unwrap()
}

fn project(profile: Option<RegulatoryProfile>, reference_date: Option<&str>) -> Project {
    let mut p = Project::new(
        ProjectId::from_u128(1),
        ProjectId::from_u128(2),
        "Essai",
        "FR",
        None,
        Timestamp("2026-12-09T10:00:00Z".into()),
    );
    p.info.regulatory.profile = profile;
    p.info.regulatory.reference_date = reference_date.map(str::to_owned);
    p.levels[0].walls.push(Wall {
        id: ProjectId::from_u128(3),
        start: [0.0, 0.0],
        end: [4000.0, 0.0],
        thickness: 200.0,
        height: 2500.0,
        alignment: WallAlignment::Center,
        walltype_id: None,
        reference: None,
        category: Default::default(),
        linings: Vec::new(),
        openings: vec![Opening {
            id: ProjectId::from_u128(4),
            kind: OpeningKind::Swing,
            offset: 500.0,
            width: 730.0,
            height: 2040.0,
            hinge_side: HingeSide::Start,
            opens_to: WallSide::Left,
            frame: 0.0,
            sill: 0.0,
            shutter: None,
            setting: None,
            arch: None,
            lintel: None,
        }],
        shape: None,
        niches: Vec::new(),
        contact: Default::default(),
        photos: Vec::new(),
    });
    p
}

fn rules_hit(p: &Project) -> Vec<String> {
    check(&referential(), p, None, p.reference_date())
        .findings
        .into_iter()
        .map(|f| f.rule_id)
        .collect()
}

#[test]
fn req03_version_a_la_date_de_reference() {
    let p = project(Some(RegulatoryProfile::NewSale), Some("2022-06-01"));
    let report = check(&referential(), &p, None, p.reference_date());
    assert!(!report.findings.is_empty());
    for f in &report.findings {
        assert_eq!(f.values["limit"], json!(770.0), "ancienne version");
    }
    // Sans date fixée : jour de création du projet, version en vigueur.
    let p = project(Some(RegulatoryProfile::NewSale), None);
    assert_eq!(p.reference_date(), "2026-12-09");
    let report = check(&referential(), &p, None, p.reference_date());
    assert_eq!(report.findings[0].values["limit"], json!(800.0));
}

#[test]
fn req04_regle_hors_profil_non_appliquee() {
    let p = project(Some(RegulatoryProfile::Renovation), None);
    assert_eq!(rules_hit(&p), vec!["fr.accessibility.door_all"]);
    assert_eq!(profile_warning(&p), None);
}

#[test]
fn req05_sans_profil_toutes_les_regles() {
    let p = project(None, None);
    assert_eq!(
        rules_hit(&p),
        vec![
            "fr.accessibility.door_all",
            "fr.accessibility.door_new_sale"
        ]
    );
    let w = profile_warning(&p).unwrap();
    assert_eq!(w.code, PROFILE_MISSING);
    assert_eq!(
        serde_json::to_value(&w).unwrap(),
        json!({"code": "profile_missing"})
    );
}

#[test]
fn req06_changement_de_profil_nouveaux_ecarts() {
    let mut p = project(Some(RegulatoryProfile::Renovation), None);
    let before = rules_hit(&p);
    p.info.regulatory.profile = Some(RegulatoryProfile::NewSale);
    let after = rules_hit(&p);
    assert_eq!(before, vec!["fr.accessibility.door_all"]);
    assert_eq!(
        after,
        vec![
            "fr.accessibility.door_all",
            "fr.accessibility.door_new_sale"
        ]
    );
}

#[test]
fn profil_inconnu_refuse_dans_un_fichier_de_regles() {
    let text = json!({"rules": [door_rule("fr.accessibility.door_x", &["office"])]}).to_string();
    let e = Referential::load(&[("x.json", &text)]).unwrap_err();
    assert_eq!(e.code, "invalid_rule_file");
}

/// La liste des profils du schéma des fichiers de règles est celle du modèle.
#[test]
fn profils_du_schema_egaux_au_modele() {
    let schema: Value = serde_json::from_str(plancraft_rules::SCHEMA).unwrap();
    let listed = &schema["$defs"]["rule"]["properties"]["profiles"]["items"]["enum"];
    let model: Vec<&str> = RegulatoryProfile::ALL.iter().map(|p| p.as_str()).collect();
    assert_eq!(listed, &json!(model));
}
