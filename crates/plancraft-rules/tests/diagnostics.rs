//! S18.14 : durées de validité des diagnostics immobiliers, cas chiffrés (REQ-05).
//!
//! Chaque cas calcule la fin de validité d'un diagnostic à partir des paramètres de la règle en
//! vigueur à la date de réalisation, comme le fera S21.1, puis vérifie qu'il est valable la veille
//! de cette fin et ne l'est plus le jour même (cas au seuil exact).

use plancraft_rules::{Referential, Status};

/// Date `AAAA-MM-JJ` + `months` mois ; un jour qui n'existe pas dans le mois d'arrivée devient le
/// dernier jour de ce mois.
fn add_months(date: &str, months: i64) -> String {
    let y: i64 = date[..4].parse().unwrap();
    let m: i64 = date[5..7].parse().unwrap();
    let d: i64 = date[8..].parse().unwrap();
    let total = y * 12 + (m - 1) + months;
    let (ny, nm) = (total / 12, total % 12 + 1);
    let leap = (ny % 4 == 0 && ny % 100 != 0) || ny % 400 == 0;
    let last = match nm {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    format!("{ny:04}-{nm:02}-{:02}", d.min(last))
}

/// Usage du bien.
#[derive(Clone, Copy)]
enum Usage {
    Sale,
    Rental,
}

/// Fin de validité (exclue) d'un diagnostic de la règle `id` fait le `made_on` : `None` pour une
/// durée illimitée, `Some("not_required")` quand le diagnostic n'est pas exigé pour cet usage.
fn valid_until(r: &Referential, id: &str, made_on: &str, usage: Usage) -> Option<String> {
    // Les bornes des anciens DPE sont portées par la version de 2021.
    let at = if id == "fr.diagnostics.dpe" {
        made_on.max("2021-07-01")
    } else {
        made_on
    };
    let rule = r.get(id, at).unwrap();
    assert_eq!(
        rule.version.status,
        Status::Verified,
        "{id} : relu le 19 décembre 2026"
    );
    let p = &rule.version.parameters;
    if let Usage::Rental = usage {
        if p.get("required_for_rental").map(|v| &v.value) == Some(&serde_json::json!(false)) {
            return Some("not_required".into());
        }
    }
    let key = match usage {
        Usage::Sale => "validity_months_sale",
        Usage::Rental => "validity_months_rental",
    };
    let months = p
        .get(key)
        .or_else(|| p.get("validity_months"))
        .unwrap_or_else(|| panic!("{id} : durée absente"));
    let months = months.value.as_i64()?;
    // DPE faits avant le 1er juillet 2021 : bornes fixes (D126-19).
    if id == "fr.diagnostics.dpe" && made_on < "2021-07-01" {
        let key = if made_on < "2018-01-01" {
            "legacy_made_2013_2017_valid_until"
        } else {
            "legacy_made_2018_to_2021_06_30_valid_until"
        };
        let until = p[key].value.as_str().unwrap();
        // La borne du texte est le dernier jour valable : fin exclue le lendemain.
        return Some(next_day(until));
    }
    Some(add_months(made_on, months))
}

fn next_day(date: &str) -> String {
    match &date[5..] {
        "12-31" => format!("{:04}-01-01", date[..4].parse::<i64>().unwrap() + 1),
        _ => unreachable!("bornes du 31 décembre seulement"),
    }
}

fn day_before(date: &str) -> String {
    let y: i64 = date[..4].parse().unwrap();
    let m: i64 = date[5..7].parse().unwrap();
    let d: i64 = date[8..].parse().unwrap();
    if d > 1 {
        return format!("{y:04}-{m:02}-{:02}", d - 1);
    }
    // Dernier jour du mois précédent : le 31 ramené à la fin de ce mois.
    let prev = add_months(&format!("{y:04}-{m:02}-01"), -1);
    add_months(&format!("{}-31", &prev[..7]), 0)
}

/// Valable à la date `on` ?
fn valid_on(until: &Option<String>, on: &str) -> bool {
    until.as_deref().is_none_or(|u| on < u)
}

/// Cas : fin attendue, puis valable la veille et plus le jour même.
fn case(r: &Referential, id: &str, made_on: &str, usage: Usage, expected: Option<&str>) {
    let got = valid_until(r, id, made_on, usage);
    assert_eq!(got.as_deref(), expected, "{id} fait le {made_on}");
    if let Some(end) = expected.filter(|e| *e != "not_required") {
        assert!(valid_on(&got, &day_before(end)), "{id} : valable la veille");
        assert!(!valid_on(&got, end), "{id} : expiré le jour même (seuil)");
    }
}

#[test]
fn dpe() {
    let r = Referential::builtin();
    let id = "fr.diagnostics.dpe";
    case(r, id, "2025-03-15", Usage::Sale, Some("2035-03-15"));
    case(r, id, "2021-07-01", Usage::Rental, Some("2031-07-01"));
    case(r, id, "2019-05-02", Usage::Sale, Some("2025-01-01"));
    case(r, id, "2016-02-29", Usage::Sale, Some("2023-01-01"));
}

#[test]
fn plomb() {
    let r = Referential::builtin();
    let id = "fr.diagnostics.lead";
    case(r, id, "2026-01-10", Usage::Sale, Some("2027-01-10"));
    case(r, id, "2024-02-29", Usage::Sale, Some("2025-02-28"));
    case(r, id, "2022-06-30", Usage::Rental, Some("2028-06-30"));
    let rule = r.get(id, "2026-12-19").unwrap();
    assert_eq!(
        rule.version.parameters["unlimited_if_below_threshold"].value,
        true
    );
}

#[test]
fn termites() {
    let r = Referential::builtin();
    let id = "fr.diagnostics.termites";
    case(r, id, "2026-01-31", Usage::Sale, Some("2026-07-31"));
    case(r, id, "2026-08-31", Usage::Sale, Some("2027-02-28"));
    case(r, id, "2026-03-01", Usage::Rental, Some("not_required"));
}

#[test]
fn gaz() {
    let r = Referential::builtin();
    let id = "fr.diagnostics.gas";
    case(r, id, "2025-01-10", Usage::Sale, Some("2028-01-10"));
    case(r, id, "2025-01-10", Usage::Rental, Some("2031-01-10"));
    case(r, id, "2018-01-01", Usage::Rental, Some("2024-01-01"));
    assert_eq!(
        r.get(id, "2026-12-19")
            .unwrap()
            .number("installation_age_over_years"),
        Some(15.0)
    );
}

#[test]
fn electricite() {
    let r = Referential::builtin();
    let id = "fr.diagnostics.electrical";
    // Cas de la story S21.1/REQ-03 : électricité du 2025-01-10 en vente, fin 2028-01-10.
    case(r, id, "2025-01-10", Usage::Sale, Some("2028-01-10"));
    case(r, id, "2025-01-10", Usage::Rental, Some("2031-01-10"));
    case(r, id, "2023-12-31", Usage::Sale, Some("2026-12-31"));
}

#[test]
fn amiante() {
    let r = Referential::builtin();
    let id = "fr.diagnostics.asbestos";
    case(r, id, "2015-04-01", Usage::Sale, None);
    case(r, id, "2026-12-19", Usage::Rental, None);
    let rule = r.get(id, "2026-12-19").unwrap();
    assert_eq!(rule.number("periodic_evaluation_months"), Some(36.0));
    // Pas de validité illimitée automatique : renouvellement en vente avant le 1er avril 2013,
    // permis délivré strictement avant le 1er juillet 1997.
    let p = &rule.version.parameters;
    assert_eq!(p["sale_renew_if_made_before"].value, "2013-04-01");
    assert_eq!(p["permit_issued_before"].value, "1997-07-01");
    assert!(!p.contains_key("built_before"));
    // Évaluation périodique (liste A) : au plus tard trois ans après le rapport.
    assert_eq!(add_months("2024-05-20", 36), "2027-05-20");
}

#[test]
fn etat_des_risques() {
    let r = Referential::builtin();
    let id = "fr.diagnostics.risks";
    case(r, id, "2026-06-15", Usage::Sale, Some("2026-12-15"));
    case(r, id, "2026-06-15", Usage::Rental, Some("2026-12-15"));
    case(r, id, "2023-01-01", Usage::Sale, Some("2023-07-01"));
}

#[test]
fn assainissement() {
    let r = Referential::builtin();
    let id = "fr.diagnostics.sanitation";
    case(r, id, "2024-09-01", Usage::Sale, Some("2027-09-01"));
    case(r, id, "2011-01-01", Usage::Sale, Some("2014-01-01"));
    case(r, id, "2024-09-01", Usage::Rental, Some("not_required"));
}

#[test]
fn mesurage() {
    let r = Referential::builtin();
    let id = "fr.diagnostics.measurement";
    case(r, id, "2015-01-01", Usage::Sale, None);
    case(r, id, "2020-01-01", Usage::Rental, None);
    case(r, id, "2026-12-19", Usage::Sale, None);
}

#[test]
fn neuf_types_couverts() {
    let r = Referential::builtin();
    let ids: Vec<String> = r
        .in_force("FR", None, "2026-12-19")
        .filter(|x| x.rule.domain == "diagnostics")
        .map(|x| x.rule.id.clone())
        .collect();
    assert_eq!(ids.len(), 9, "{ids:?}");
}
