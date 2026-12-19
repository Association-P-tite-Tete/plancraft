//! S18.7 : taux de TVA des travaux et données du DPE, cas chiffrés (REQ-04, REQ-06).

use plancraft_rules::{Referential, Status};
use serde_json::Value;

fn list(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect()
}

/// Travaux décrits pour le choix du taux.
struct Works {
    age_years: f64,
    housing: bool,
    floor_area_increase_pct: f64,
    energy_renovation: bool,
    fossil_boiler: bool,
}

/// Taux de TVA applicable aux travaux (en %), d'après les règles du pack.
fn vat_rate(r: &Referential, date: &str, w: &Works) -> f64 {
    let standard = r.get("fr.tax.standard_rate", date).unwrap();
    let reduced = r.get("fr.tax.renovation_rate", date).unwrap();
    let energy = r.get("fr.tax.energy_renovation_rate", date).unwrap();
    let normal = standard.number("rate").unwrap();
    // 279-0 bis : achevés « depuis plus de deux ans » (strict) ; 278-0 bis A : « au moins ».
    let increase_ok =
        w.floor_area_increase_pct <= reduced.number("max_floor_area_increase_pct").unwrap();
    if !w.housing || !increase_ok || w.fossil_boiler {
        return normal;
    }
    if w.energy_renovation && w.age_years >= energy.number("min_building_age_years").unwrap() {
        return energy.number("rate").unwrap();
    }
    if w.age_years > reduced.number("min_building_age_years").unwrap() {
        return reduced.number("rate").unwrap();
    }
    normal
}

#[test]
fn taux_de_tva_aux_seuils() {
    let r = Referential::builtin();
    let d = "2026-12-19";
    let base = Works {
        age_years: 15.0,
        housing: true,
        floor_area_increase_pct: 0.0,
        energy_renovation: false,
        fossil_boiler: false,
    };
    assert_eq!(vat_rate(r, d, &base), 10.0);
    // Surface augmentée de 10 % exactement : taux réduit ; au-delà : taux normal.
    assert_eq!(
        vat_rate(
            r,
            d,
            &Works {
                floor_area_increase_pct: 10.0,
                ..base
            }
        ),
        10.0
    );
    assert_eq!(
        vat_rate(
            r,
            d,
            &Works {
                floor_area_increase_pct: 10.5,
                ..base
            }
        ),
        20.0
    );
    // Deux ans pile : pas « plus de deux ans » pour 10 %, mais « au moins deux ans » pour 5,5 %.
    assert_eq!(
        vat_rate(
            r,
            d,
            &Works {
                age_years: 2.0,
                ..base
            }
        ),
        20.0
    );
    let energy = Works {
        energy_renovation: true,
        ..base
    };
    assert_eq!(
        vat_rate(
            r,
            d,
            &Works {
                age_years: 2.0,
                ..energy
            }
        ),
        5.5
    );
    // Chaudière à combustible fossile : taux normal.
    assert_eq!(
        vat_rate(
            r,
            d,
            &Works {
                fossil_boiler: true,
                ..energy
            }
        ),
        20.0
    );
    // Local qui n'est pas d'habitation.
    assert_eq!(
        vat_rate(
            r,
            d,
            &Works {
                housing: false,
                ..base
            }
        ),
        20.0
    );
}

#[test]
fn regles_tva_datees_et_non_verifiees() {
    let r = Referential::builtin();
    for id in [
        "fr.tax.standard_rate",
        "fr.tax.renovation_rate",
        "fr.tax.energy_renovation_rate",
        "fr.tax.client_statement",
    ] {
        let rule = r.get(id, "2026-12-19").unwrap();
        assert_eq!(rule.version.status, Status::Unverified, "{id}");
        assert!(
            rule.version
                .source
                .url
                .as_deref()
                .unwrap()
                .starts_with("https://"),
            "{id}"
        );
        assert_eq!(
            rule.version.source.consulted_on.as_deref(),
            Some("2026-12-19"),
            "{id}"
        );
    }
    // Avant la version saisie (exclusion des chaudières), pas de règle de taux réduit.
    assert!(r.get("fr.tax.renovation_rate", "2025-02-28").is_err());
    assert!(r.get("fr.tax.renovation_rate", "2025-03-01").is_ok());
}

#[test]
fn mention_du_client() {
    let r = Referential::builtin();
    let m = r.get("fr.tax.client_statement", "2025-03-01").unwrap();
    let p = &m.version.parameters;
    assert_eq!(list(&p["carriers"].value), ["quote", "invoice"]);
    let ten = list(&p["items_reduced_10"].value);
    let five = list(&p["items_reduced_5_5"].value);
    assert_eq!(ten.len(), 4);
    assert_eq!(five.len(), 5);
    assert!(ten.iter().all(|i| five.contains(i)));
    assert!(five.contains(&"energy_renovation_works"));
    assert_eq!(m.number("retention_years"), Some(5.0));
}

#[test]
fn facteur_electricite_date() {
    let r = Referential::builtin();
    let f = |d: &str| {
        r.get("fr.dpe.primary_energy_factor", d)
            .unwrap()
            .number("electricity")
            .unwrap()
    };
    assert_eq!(f("2021-07-01"), 2.3);
    assert_eq!(f("2025-12-31"), 2.3);
    assert_eq!(f("2026-01-01"), 1.9);
    assert_eq!(f("2026-12-31"), 1.9);
    assert_eq!(f("2027-01-01"), 1.7);
    let other = r.get("fr.dpe.primary_energy_factor", "2026-06-01").unwrap();
    assert_eq!(other.number("other_energies"), Some(1.0));
    // La valeur 2027 est marquée à confirmer dans sa source.
    let v2027 = r.get("fr.dpe.primary_energy_factor", "2027-01-01").unwrap();
    assert!(v2027.version.source.version.contains("à confirmer"));
}

/// Bornes (CEP, EGES) de A à F pour une surface de référence, avec interpolation linéaire
/// entre deux lignes du tableau des petites surfaces.
fn bounds(r: &Referential, date: &str, sref: f64) -> (Vec<f64>, Vec<f64>) {
    let rule = r.get("fr.dpe.class_thresholds", date).unwrap();
    let p = &rule.version.parameters;
    let nums = |v: &Value| -> Vec<f64> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect()
    };
    let large = (nums(&p["cep_limits"].value), nums(&p["eges_limits"].value));
    let Some(max) = rule.number("small_surface_max_m2") else {
        return large;
    };
    if sref > max {
        return large;
    }
    let rows: Vec<Vec<f64>> = p["small_surface_table"]
        .value
        .as_array()
        .unwrap()
        .iter()
        .map(nums)
        .collect();
    let s = sref.max(rows[0][0]);
    let i = rows.iter().rposition(|row| row[0] <= s).unwrap();
    let row = if rows[i][0] == s || i + 1 == rows.len() {
        rows[i].clone()
    } else {
        let (a, b) = (&rows[i], &rows[i + 1]);
        let t = (s - a[0]) / (b[0] - a[0]);
        a.iter().zip(b).map(|(x, y)| x + t * (y - x)).collect()
    };
    let cep = (0..6).map(|k| row[1 + 2 * k]).collect();
    let eges = (0..6).map(|k| row[2 + 2 * k]).collect();
    (cep, eges)
}

/// Classe A à G : la plus mauvaise des deux échelles, bornes hautes exclues.
fn class(r: &Referential, date: &str, sref: f64, cep: f64, eges: f64) -> char {
    let (bc, be) = bounds(r, date, sref);
    let rank = |v: f64, b: &[f64]| b.iter().position(|x| v.floor() < *x).unwrap_or(6);
    let k = rank(cep, &bc).max(rank(eges, &be));
    (b'A' + k as u8) as char
}

#[test]
fn etiquettes_aux_seuils() {
    let r = Referential::builtin();
    let d = "2026-12-19";
    // Grand logement : 70 est déjà B, 69,9 reste A (arrondi à l'entier inférieur).
    assert_eq!(class(r, d, 80.0, 69.9, 5.0), 'A');
    assert_eq!(class(r, d, 80.0, 70.0, 5.0), 'B');
    assert_eq!(class(r, d, 80.0, 419.0, 20.0), 'F');
    assert_eq!(class(r, d, 80.0, 420.0, 20.0), 'G');
    // La plus mauvaise des deux : CEP en B mais EGES en D.
    assert_eq!(class(r, d, 80.0, 100.0, 45.0), 'D');
    // 40 m² : même grille que les grands logements.
    assert_eq!(class(r, d, 40.0, 420.0, 20.0), 'G');
    // 20 m² : borne F/G à 476.
    assert_eq!(class(r, d, 20.0, 475.0, 20.0), 'F');
    assert_eq!(class(r, d, 20.0, 476.0, 20.0), 'G');
    // 8 m² et moins : bornes de 8 m².
    assert_eq!(class(r, d, 6.0, 145.0, 10.0), 'A');
    // Interpolation à 8,5 m² : borne A entre 146 et 134, soit 140.
    assert_eq!(class(r, d, 8.5, 139.0, 10.0), 'A');
    assert_eq!(class(r, d, 8.5, 140.0, 10.0), 'B');
    // Avant le 1er juillet 2024, un 20 m² suit la grille générale.
    assert_eq!(class(r, "2024-06-30", 20.0, 430.0, 20.0), 'G');
    assert_eq!(class(r, "2024-07-01", 20.0, 430.0, 20.0), 'F');
}

#[test]
fn tableau_des_petites_surfaces_complet() {
    let r = Referential::builtin();
    let rule = r.get("fr.dpe.class_thresholds", "2026-12-19").unwrap();
    let p = &rule.version.parameters;
    for (name, width) in [
        ("small_surface_table", 13),
        ("small_surface_altitude_table", 5),
    ] {
        let rows = p[name].value.as_array().unwrap();
        assert_eq!(rows.len(), 33, "{name} : de 8 à 40 m²");
        for (i, row) in rows.iter().enumerate() {
            let row = row.as_array().unwrap();
            assert_eq!(row.len(), width, "{name}");
            assert_eq!(row[0].as_f64(), Some(8.0 + i as f64), "{name}");
        }
    }
    // La ligne 40 m² rejoint la grille générale.
    let last: Vec<f64> = p["small_surface_table"].value.as_array().unwrap()[32]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect();
    assert_eq!(
        last,
        [40.0, 70.0, 6.0, 110.0, 11.0, 180.0, 30.0, 250.0, 50.0, 330.0, 70.0, 420.0, 100.0]
    );
}

#[test]
fn donnees_d_entree_du_dpe() {
    let r = Referential::builtin();
    let rule = r.get("fr.dpe.input_data", "2026-12-19").unwrap();
    let p = &rule.version.parameters;
    assert!(list(&p["general"].value).contains(&"reference_area"));
    assert_eq!(list(&p["envelope"].value).len(), 6);
    assert_eq!(list(&p["systems"].value).len(), 5);
    assert_eq!(
        p["owner_statement_alone_accepted"].value,
        Value::Bool(false)
    );
    assert!(r.get("fr.dpe.input_data", "2021-06-30").is_err());
}
