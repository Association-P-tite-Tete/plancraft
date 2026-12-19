//! S18.12 : tri des déchets de chantier et traçabilité, cas chiffrés (REQ-05).

use plancraft_rules::{Referential, Status};

/// Le chantier doit-il trier en flux ? (D543-280 : dispense sous 40 m² de stockage possible ou
/// sous 10 m³ de déchets sur tout le chantier.)
fn must_sort(r: &Referential, date: &str, storage_area_m2: f64, total_volume_m3: f64) -> bool {
    let rule = r.get("fr.waste.sorting_exemptions", date).unwrap();
    assert_eq!(rule.version.status, Status::Unverified);
    let area = rule.number("min_storage_area").unwrap();
    let volume = rule.number("min_total_volume").unwrap();
    storage_area_m2 >= area && total_volume_m3 >= volume
}

#[test]
fn dispense_de_tri_aux_seuils() {
    let r = Referential::builtin();
    // Seuils exacts : 40 m² disponibles et 10 m³ produits → tri obligatoire.
    assert!(must_sort(r, "2026-12-19", 40.0, 10.0));
    // Juste sous un seuil → dispensé.
    assert!(!must_sort(r, "2026-12-19", 39.99, 25.0));
    assert!(!must_sort(r, "2026-12-19", 120.0, 9.9));
    // Gros chantier.
    assert!(must_sort(r, "2025-06-01", 200.0, 80.0));
}

#[test]
fn seuil_du_service_public() {
    let r = Referential::builtin();
    let rule = r.get("fr.waste.sorting_exemptions", "2026-12-19").unwrap();
    let litres = rule.number("municipal_service_weekly_litres").unwrap();
    let subject = |weekly: f64| weekly > litres;
    assert!(!subject(1100.0), "1 100 L exactement : pas soumis");
    assert!(subject(1101.0));
    assert!(!subject(500.0));
}

#[test]
fn huit_flux_et_platre_a_part() {
    let r = Referential::builtin();
    let rule = r.get("fr.waste.sorting_streams", "2026-12-19").unwrap();
    let streams = rule.version.parameters["streams"].value.as_array().unwrap();
    let mixable = rule.version.parameters["mixable_streams"]
        .value
        .as_array()
        .unwrap();
    assert_eq!(streams.len(), 8);
    assert_eq!(mixable.len(), 7);
    assert!(!mixable.iter().any(|s| s == "plaster"));
}

#[test]
fn devis_bordereau_registre() {
    let r = Referential::builtin();
    let q = r.get("fr.waste.quote_content", "2021-01-01").unwrap();
    assert_eq!(
        q.version.parameters["required_items"]
            .value
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(q.number("max_fine_person_eur"), Some(3000.0));
    // Avant l'entrée en vigueur : pas de règle.
    assert!(r.get("fr.waste.deposit_slip", "2020-12-31").is_err());
    let reg = r.get("fr.waste.register", "2026-12-19").unwrap();
    assert_eq!(reg.number("retention_years"), Some(3.0));
    let bsd = r.get("fr.waste.hazardous_tracking", "2026-12-19").unwrap();
    assert_eq!(bsd.number("treatment_update_months"), Some(1.0));
}
