//! Tests de la story S23.1 : packs de règles par juridiction (tableau « Vérification »).

use std::path::{Path, PathBuf};

use plancraft_rules::{is_jurisdiction, Pack, Referential, RuleError, Status, PACK_SCHEMA};
use serde_json::{json, Value};

fn packs_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/packs")
}

/// Charge le pack du dossier `dir` depuis le disque.
fn load_dir(dir: &Path) -> Result<Pack, RuleError> {
    let base = dir.file_name().unwrap().to_string_lossy().into_owned();
    let manifest = std::fs::read_to_string(dir.join("pack.json")).unwrap();
    Pack::parse(&base, &manifest, &mut |name| {
        std::fs::read_to_string(dir.join(name))
            .map_err(|e| RuleError::invalid_pack(&format!("{base}/{name}"), "", e.to_string()))
    })
}

fn test_pack(name: &str) -> Pack {
    load_dir(&packs_dir().join(name)).unwrap_or_else(|e| panic!("{name} : {:?}", e.params))
}

fn referential(names: &[&str]) -> Referential {
    let mut r = Referential::default();
    for n in names {
        r.add(test_pack(n)).unwrap();
    }
    r
}

/// Pack en mémoire : manifeste et fichiers de domaine.
fn pack_from(manifest: &Value, files: &[(&str, Value)]) -> Result<Pack, RuleError> {
    Pack::parse("t", &manifest.to_string(), &mut |name| {
        files
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.to_string())
            .ok_or_else(|| RuleError::invalid_pack(name, "", "absent"))
    })
}

fn manifest() -> Value {
    json!({
        "jurisdiction": "XX",
        "version": "0.1.0",
        "published_on": "2026-12-12",
        "languages": ["en"],
        "domains": ["surface"]
    })
}

fn rule() -> Value {
    json!({
        "id": "xx.surface.test",
        "country": "XX",
        "domain": "surface",
        "summary": {"en": "Test rule."},
        "versions": [{
            "valid_from": "2020-01-01",
            "parameters": {"min_height": {"value": 1800, "unit": "mm"}},
            "source": {"text": "Text", "article": "1", "version": "2020"},
            "status": "unverified"
        }],
        "cases": [{"name": "value", "date": "2026-12-12", "parameters": {"min_height": 1800}}]
    })
}

fn one_rule(rule: Value) -> Result<Pack, RuleError> {
    pack_from(&manifest(), &[("surface.json", json!({ "rules": [rule] }))])
}

#[test]
fn req01_req02_manifeste_france_valide_et_complet() {
    let text = include_str!("../../../data/rules/fr/pack.json");
    let schema: Value = serde_json::from_str(PACK_SCHEMA).unwrap();
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    let value: Value = serde_json::from_str(text).unwrap();
    assert!(validator.is_valid(&value));
    let fr = Referential::builtin().pack("FR").expect("pack FR embarqué");
    let m = &fr.manifest;
    assert_eq!(m.jurisdiction, "FR");
    assert_eq!(m.parent, None);
    assert!(!m.version.is_empty());
    assert_eq!(m.published_on.len(), 10);
    assert!(m.languages.iter().any(|l| l == "fr"));
    for d in [
        "construction",
        "decence",
        "diagnostics",
        "dpe",
        "electrical",
        "plumbing",
        "safety",
        "stairs",
        "surface",
        "tax",
        "waste",
    ] {
        assert!(m.domains.iter().any(|x| x == d), "{d}");
    }
}

#[test]
fn req03_codes_de_juridiction() {
    for ok in ["FR", "BE", "BE-BRU", "CH-VD", "CA-QC", "US-CA", "FR-75"] {
        assert!(is_jurisdiction(ok), "{ok}");
    }
    for bad in ["fr", "FRA", "BE_BRU", "BE-BRUX", "CH-", "-VD", "be-bru", ""] {
        assert!(!is_jurisdiction(bad), "{bad}");
    }
    // Le manifeste refuse un code hors ISO 3166.
    let mut m = manifest();
    m["jurisdiction"] = json!("xx");
    let e = pack_from(&m, &[]).unwrap_err();
    assert_eq!(e.code, "invalid_pack");
    assert_eq!(e.params["pointer"], json!("/jurisdiction"));
    // Un pays n'a pas de parent ; une région a un parent du même pays.
    let mut m = manifest();
    m["parent"] = json!("FR");
    assert_eq!(
        pack_from(&m, &[]).unwrap_err().params["pointer"],
        json!("/parent")
    );
    let mut m = manifest();
    m["jurisdiction"] = json!("XX-AB");
    m["parent"] = json!("YY");
    assert_eq!(
        pack_from(&m, &[]).unwrap_err().params["pointer"],
        json!("/parent")
    );
    // Les quatre packs de test régionaux et nationaux se chargent.
    referential(&["be", "be-bru", "ch", "ch-vd"]);
}

#[test]
fn req04_heritage_du_parent() {
    let r = referential(&["ch", "ch-vd"]);
    let got = r
        .resolve("CH-VD", "ch.ventilation.window_area", "2026-12-12")
        .unwrap();
    assert_eq!(got.jurisdiction, "CH");
    assert_eq!(got.number("min_ratio"), Some(0.1));
    let found = r
        .find("CH-VD", "ventilation", "window_area", "2026-12-12")
        .unwrap();
    assert_eq!(found.jurisdiction, "CH");
    // Région sans pack chargé : les règles de son pays.
    let got = r
        .resolve("CH-GE", "ch.stairs.min_width", "2026-12-12")
        .unwrap();
    assert_eq!(got.jurisdiction, "CH");
    // Règle absente partout : jamais de valeur par défaut.
    assert_eq!(
        r.find("CH-VD", "ventilation", "absent", "2026-12-12")
            .unwrap_err()
            .code,
        "rule_missing_for_country"
    );
    let ids: Vec<_> = r
        .in_force("CH-VD", None, "2026-12-12")
        .map(|x| (x.rule.id.clone(), x.jurisdiction.to_owned()))
        .collect();
    assert_eq!(
        ids,
        [
            ("ch.stairs.min_width".to_owned(), "CH-VD".to_owned()),
            ("ch.ventilation.window_area".to_owned(), "CH".to_owned()),
        ]
    );
}

#[test]
fn req05_surcharge_regionale() {
    let r = referential(&["be", "be-bru"]);
    let id = "be.safety.sill_height";
    let bru = r.resolve("BE-BRU", id, "2026-12-12").unwrap();
    assert_eq!(bru.jurisdiction, "BE-BRU");
    assert_eq!(bru.number("min_height"), Some(1100.0));
    let be = r.resolve("BE", id, "2026-12-12").unwrap();
    assert_eq!(be.number("min_height"), Some(1000.0));
    // `get` sans juridiction : celle du préfixe de l'identifiant.
    assert_eq!(r.get(id, "2026-12-12").unwrap().jurisdiction, "BE");
    // La juridiction d'abord, la date ensuite : une règle régionale sans version à la date ne
    // retombe pas sur le parent.
    assert_eq!(
        r.resolve("BE-BRU", id, "2019-01-01").unwrap_err().code,
        "rule_missing_for_country"
    );
    assert_eq!(r.in_force("BE-BRU", None, "2026-12-12").count(), 1);
}

#[test]
fn req05_conflit_de_packs() {
    let mut r = referential(&["be"]);
    let e = r.add(test_pack("be")).unwrap_err();
    assert_eq!(e.code, "pack_conflict");
    assert_eq!(e.params["jurisdiction"], json!("BE"));
    let mut b = Referential::builtin().clone();
    let fr = b.pack("FR").unwrap().clone();
    assert_eq!(b.add(fr).unwrap_err().code, "pack_conflict");
}

#[test]
fn req06_migration_france_identifiants_inchanges() {
    let r = Referential::builtin();
    let got = r.get("fr.surface.habitable", "2026-12-12").unwrap();
    assert_eq!(got.jurisdiction, "FR");
    assert_eq!(got.number("min_height"), Some(1800.0));
    assert_eq!(got.version.source.article, "R156-1");
    assert_eq!(got.version.status, Status::Verified);
    let ids: Vec<&str> = r.rules().map(|r| r.id.as_str()).collect();
    for id in [
        "fr.construction.dtu_editions",
        "fr.construction.guardrail_gaps",
        "fr.decence.main_room",
        "fr.dpe.class_thresholds",
        "fr.dpe.input_data",
        "fr.dpe.primary_energy_factor",
        "fr.electrical.circuits",
        "fr.electrical.dedicated",
        "fr.electrical.installation",
        "fr.electrical.rooms",
        "fr.plumbing.waste_diameter",
        "fr.plumbing.waste_slope",
        "fr.diagnostics.asbestos",
        "fr.diagnostics.dpe",
        "fr.diagnostics.electrical",
        "fr.diagnostics.gas",
        "fr.diagnostics.lead",
        "fr.diagnostics.measurement",
        "fr.diagnostics.risks",
        "fr.diagnostics.sanitation",
        "fr.diagnostics.termites",
        "fr.safety.guardrail_height",
        "fr.safety.smoke_detector",
        "fr.safety.window_guard",
        "fr.stairs.blondel",
        "fr.stairs.headroom",
        "fr.stairs.new_dwelling",
        "fr.stairs.riser_height",
        "fr.surface.carrez",
        "fr.surface.carrez_tolerance",
        "fr.surface.floor_area",
        "fr.surface.footprint",
        "fr.surface.habitable",
        "fr.surface.habitable_minimum",
        "fr.tax.client_statement",
        "fr.tax.energy_renovation_rate",
        "fr.tax.renovation_rate",
        "fr.tax.standard_rate",
        "fr.ventilation.extract_rates",
        "fr.ventilation.gas_appliance_air",
        "fr.ventilation.principles",
        "fr.ventilation.reduced_h2_h3",
        "fr.ventilation.reduced_rates",
        "fr.waste.deposit_slip",
        "fr.waste.hazardous_tracking",
        "fr.waste.quote_content",
        "fr.waste.register",
        "fr.waste.sorting_exemptions",
        "fr.waste.sorting_streams",
        "fr.thermal_new.application_dates",
        "fr.thermal_new.extension_regime",
        "fr.thermal.climate_zone",
        "fr.thermal.glazing",
        "fr.thermal.opaque_min_r",
    ] {
        assert!(ids.contains(&id), "{id}");
    }
    assert_eq!(ids.iter().filter(|i| i.starts_with("fr.")).count(), 54);
}

#[test]
fn req07_pack_charge_a_chaud() {
    let mut r = Referential::builtin().clone();
    assert!(r.get("xx.surface.min_height", "2026-12-12").is_err());
    r.add(test_pack("xx")).unwrap();
    let got = r.get("xx.surface.min_height", "2026-12-12").unwrap();
    assert_eq!(got.number("min_height"), Some(2000.0));
    assert!(r.get("fr.surface.habitable", "2026-12-12").is_ok());
}

#[test]
fn req08_pack_invalide_chemin_de_l_erreur() {
    let mut no_source = rule();
    no_source["versions"][0]
        .as_object_mut()
        .unwrap()
        .remove("source");
    let e = one_rule(no_source).unwrap_err();
    assert_eq!(e.code, "invalid_pack");
    assert_eq!(e.params["file"], json!("t/surface.json"));
    assert_eq!(e.params["pointer"], json!("/rules/0/versions/0"));
    // Règle d'un autre pays ou d'un domaine non déclaré.
    let mut other = rule();
    other["id"] = json!("yy.surface.test");
    other["country"] = json!("YY");
    assert_eq!(
        one_rule(other).unwrap_err().params["pointer"],
        json!("/rules/0")
    );
    let mut domain = rule();
    domain["id"] = json!("xx.safety.test");
    domain["domain"] = json!("safety");
    assert_eq!(
        one_rule(domain).unwrap_err().params["pointer"],
        json!("/rules/0")
    );
    // Identifiant en double dans le pack.
    let e = pack_from(
        &manifest(),
        &[("surface.json", json!({ "rules": [rule(), rule()] }))],
    )
    .unwrap_err();
    assert_eq!(e.params["pointer"], json!("/rules/1"));
    // Résumé dans une langue que le manifeste ne déclare pas.
    let mut lang = rule();
    lang["summary"]["de"] = json!("Testregel.");
    assert_eq!(
        one_rule(lang).unwrap_err().params["pointer"],
        json!("/rules/0/summary")
    );
}

#[test]
fn req09_chaque_regle_a_un_cas_de_test() {
    let mut no_case = rule();
    no_case.as_object_mut().unwrap().remove("cases");
    let e = one_rule(no_case).unwrap_err();
    assert_eq!(e.code, "invalid_pack");
    assert_eq!(e.params["pointer"], json!("/rules/0"));
    let mut empty = rule();
    empty["cases"] = json!([]);
    assert!(one_rule(empty).is_err());
    // Cas faux : le pack est refusé.
    let mut wrong = rule();
    wrong["cases"][0]["parameters"]["min_height"] = json!(1900);
    let e = one_rule(wrong).unwrap_err();
    assert_eq!(e.params["pointer"], json!("/rules/0/cases/0"));
    // Cas à une date sans version.
    let mut early = rule();
    early["cases"][0]["date"] = json!("2019-01-01");
    assert!(one_rule(early).is_err());
    // Mesure sur une règle sans contrôle.
    let mut measure = rule();
    measure["cases"] = json!([{"name": "m", "date": "2026-12-12", "measure": 1, "finding": true}]);
    assert_eq!(
        one_rule(measure).unwrap_err().params["pointer"],
        json!("/rules/0/cases/0")
    );
    // Cas de contrôle : écart attendu au lieu de conforme.
    let mut checked = rule();
    checked["check"] = json!({"evaluator": "min", "object": "window", "property": "sill",
        "parameter": "min_height", "severity": "warning"});
    checked["cases"] =
        json!([{"name": "au seuil", "date": "2026-12-12", "measure": 1800, "finding": true}]);
    assert!(one_rule(checked.clone()).is_err());
    checked["cases"][0]["finding"] = json!(false);
    assert!(one_rule(checked).is_ok());
}

fn json_files(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

/// REQ-01, REQ-09 : chaque dossier de `data/rules/` est un pack valide, dont toutes les règles
/// ont des cas de test justes, et chacun de ses fichiers est embarqué (la CI échoue sinon).
#[test]
fn req09_packs_livres_valides_embarques_et_testes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/rules");
    let mut embedded = 0;
    for name in json_files(&root) {
        let dir = root.join(&name);
        if !dir.is_dir() {
            assert!(
                ["README.md", "schema.json", "pack.schema.json"].contains(&name.as_str()),
                "fichier inattendu : {name}"
            );
            continue;
        }
        let pack = load_dir(&dir).unwrap_or_else(|e| panic!("{name} : {:?}", e.params));
        assert!(pack.rules().iter().all(|r| !r.cases.is_empty()));
        if plancraft_rules::NOT_SHIPPED.contains(&name.as_str()) {
            // Gabarit et exemple (S23.10) : valides, jamais embarqués.
            assert!(plancraft_rules::BUILTIN_FILES
                .iter()
                .all(|(n, _)| !n.starts_with(&format!("{name}/"))));
            continue;
        }
        assert_eq!(name, pack.manifest.jurisdiction.to_lowercase());
        let mut expected: Vec<String> = pack
            .manifest
            .domains
            .iter()
            .map(|d| format!("{d}.json"))
            .collect();
        expected.push("pack.json".to_owned());
        expected.sort();
        assert_eq!(json_files(&dir), expected, "{name} : fichiers non déclarés");
        for file in &expected {
            let rel = format!("{name}/{file}");
            let text = std::fs::read_to_string(dir.join(file)).unwrap();
            let found = plancraft_rules::BUILTIN_FILES
                .iter()
                .find(|(n, _)| *n == rel);
            assert_eq!(
                found.map(|f| f.1),
                Some(text.as_str()),
                "{rel} non embarqué"
            );
            embedded += 1;
        }
        assert!(pack.rules().iter().all(|r| !r.cases.is_empty()));
    }
    assert_eq!(plancraft_rules::BUILTIN_FILES.len(), embedded);
}

#[test]
fn req10_nombre_de_regles_verifiees() {
    let fr = Referential::builtin().pack("FR").unwrap();
    assert_eq!(fr.rules().len(), 54);
    let verified = fr.verified("2026-12-12");
    assert!((1..54).contains(&verified), "{verified}");
    assert_eq!(test_pack("xx").verified("2026-12-12"), 0);
}

/// S18.10 : aération, gaz et détecteur de fumée saisis, sourcés et datés, au moins trois cas.
#[test]
fn s18_10_ventilation_gaz_detecteur() {
    let r = Referential::builtin();
    let fr = r.pack("FR").unwrap();
    for id in [
        "fr.ventilation.principles",
        "fr.ventilation.extract_rates",
        "fr.ventilation.reduced_rates",
        "fr.ventilation.reduced_h2_h3",
        "fr.ventilation.gas_appliance_air",
        "fr.safety.smoke_detector",
    ] {
        let rule = fr.rule(id).unwrap_or_else(|| panic!("{id}"));
        assert!(rule.cases.len() >= 3, "{id}");
        // Tableaux des articles 3 et 4 comparés de nouveau au texte officiel.
        let read = match id {
            "fr.ventilation.extract_rates" | "fr.ventilation.reduced_rates" => "2026-12-27",
            _ => "2026-12-19",
        };
        for v in &rule.versions {
            assert!(v.source.url.is_some(), "{id}");
            assert_eq!(v.source.consulted_on.as_deref(), Some(read), "{id}");
            assert_eq!(v.status, Status::Verified, "{id}");
        }
    }
    let t3 = r.get("fr.ventilation.extract_rates", "2026-12-19").unwrap();
    assert_eq!(t3.number("kitchen_3"), Some(105.0));
    assert_eq!(t3.number("bathroom_3"), Some(30.0));
    // Les 21 cases de l'article 4 (total, cuisine, total modulé), recopiées sans lire la règle ; le
    // texte s'arrête à 7 pièces, la règle aussi.
    let red = r.get("fr.ventilation.reduced_rates", "2026-12-19").unwrap();
    let table = [
        ("total_min", [35.0, 60.0, 75.0, 90.0, 105.0, 120.0, 135.0]),
        ("kitchen_min", [20.0, 30.0, 45.0, 45.0, 45.0, 45.0, 45.0]),
        (
            "modulated_total_min",
            [10.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0],
        ),
    ];
    for (name, values) in table {
        for (i, v) in values.into_iter().enumerate() {
            let key = format!("{name}_{}", i + 1);
            assert_eq!(red.number(&key), Some(v), "{key}");
        }
        for beyond in ["8", "7_plus"] {
            assert_eq!(red.number(&format!("{name}_{beyond}")), None);
        }
    }
    assert!(r.get("fr.safety.smoke_detector", "2015-03-07").is_err());
    let sd = r.get("fr.safety.smoke_detector", "2021-07-01").unwrap();
    assert_eq!(sd.version.source.article, "R142-2");
}

/// S18.13 : régime RE2020 des extensions et dates d'application, sourcés, datés, au moins trois
/// cas dont un au seuil exact ; RT 2012 en 2022, régimes alternatifs à partir de 2023 (REQ-01, REQ-02).
#[test]
fn s18_13_seuils_re2020_extensions() {
    let r = Referential::builtin();
    let fr = r.pack("FR").unwrap();
    for id in [
        "fr.thermal_new.extension_regime",
        "fr.thermal_new.application_dates",
    ] {
        let rule = fr.rule(id).unwrap_or_else(|| panic!("{id}"));
        assert!(rule.cases.len() >= 3, "{id}");
        for v in &rule.versions {
            assert!(v.source.url.is_some(), "{id}");
            assert!(!v.source.version.is_empty(), "{id}");
            assert_eq!(v.source.consulted_on.as_deref(), Some("2026-12-19"), "{id}");
        }
    }
    let now = r
        .get("fr.thermal_new.extension_regime", "2026-12-19")
        .unwrap();
    assert_eq!(now.number("small_max_m2"), Some(50.0));
    assert_eq!(now.number("house_intermediate_max_m2"), Some(80.0));
    assert_eq!(now.number("other_light_max_m2"), Some(150.0));
    assert_eq!(now.number("other_light_max_share"), Some(0.3));
    let s = |res: &plancraft_rules::Resolved, k: &str| {
        res.version.parameters[k].value.as_str().unwrap().to_owned()
    };
    assert_eq!(s(&now, "regime_house_mid"), "intermediate");
    assert_eq!(s(&now, "raise_regime_mid_high_share"), "intermediate");
    let y2022 = r
        .get("fr.thermal_new.extension_regime", "2022-12-31")
        .unwrap();
    assert_eq!(s(&y2022, "regime_small"), "rt2012");
    assert_eq!(s(&y2022, "regime_house_large"), "rt2012_code_only");
    assert_eq!(
        now.version.parameters["bounds_strict"].value.as_bool(),
        Some(true)
    );
    assert_eq!(s(&now, "regime_at_small_max"), "complete");
    let y2023 = r
        .get("fr.thermal_new.extension_regime", "2023-01-01")
        .unwrap();
    assert!(!y2023.version.parameters.contains_key("raise_light_max_m2"));
    assert!(r
        .get("fr.thermal_new.extension_regime", "2021-12-31")
        .is_err());
}

/// S18.11 : exigences thermiques par élément, menuiseries et zones climatiques, sourcées, datées,
/// au moins trois cas ; tous les départements métropolitains ont une zone (REQ-03).
#[test]
fn s18_11_thermique_existant() {
    let r = Referential::builtin();
    let fr = r.pack("FR").unwrap();
    for id in [
        "fr.thermal.opaque_min_r",
        "fr.thermal.glazing",
        "fr.thermal.climate_zone",
    ] {
        let rule = fr.rule(id).unwrap_or_else(|| panic!("{id}"));
        assert!(rule.cases.len() >= 3, "{id}");
        for v in &rule.versions {
            assert!(v.source.url.is_some(), "{id}");
            assert_eq!(v.source.consulted_on.as_deref(), Some("2026-12-19"), "{id}");
        }
    }
    let z = r.get("fr.thermal.climate_zone", "2026-12-19").unwrap();
    let mut depts: Vec<String> = (1..=95)
        .filter(|n| *n != 20)
        .map(|n| format!("{n:02}"))
        .collect();
    depts.extend(["2A".into(), "2B".into()]);
    assert_eq!(depts.len(), 96);
    for d in depts {
        let v = z.version.parameters[&format!("dept_{d}")]
            .value
            .as_str()
            .unwrap();
        assert!(
            ["H1a", "H1b", "H1c", "H2a", "H2b", "H2c", "H2d", "H3"].contains(&v),
            "{d} : {v}"
        );
    }
    let w = r.get("fr.thermal.opaque_min_r", "2026-12-19").unwrap();
    assert_eq!(w.number("wall_ext_h1"), Some(3.2));
    let old = r.get("fr.thermal.opaque_min_r", "2022-12-31").unwrap();
    assert_eq!(old.number("wall_ext_h1"), Some(2.9));
    let v2007 = r.get("fr.thermal.opaque_min_r", "2017-12-31").unwrap();
    assert_eq!(v2007.number("wall_ext_h1"), Some(2.3));
    assert_eq!(v2007.number("roof_flat_h1"), Some(2.5));
    assert!(r.get("fr.thermal.opaque_min_r", "2007-10-31").is_err());
    let g = r.get("fr.thermal.glazing", "2026-12-19").unwrap();
    assert!(!g.version.parameters.contains_key("solar_sw_max_north"));
    assert_eq!(g.number("nonres_window_sw_max"), Some(0.35));
}
