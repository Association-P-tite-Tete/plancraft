//! Tests de la story S22.1 : catalogues de messages (tableau « Vérification »).

use plancraft_i18n as i18n;
use serde_json::{json, Map, Value};

fn params(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

/// REQ-01 : catalogues Fluent valides, un dossier par langue, textes servis depuis eux.
#[test]
fn req01_catalogues_par_langue() {
    i18n::check().unwrap();
    let langs: Vec<&str> = i18n::languages().collect();
    assert_eq!(langs, ["en", "fr"]);
    for (lang, file, _) in i18n::files() {
        assert!(langs.contains(&lang));
        assert!(file.ends_with(".ftl"), "{file}");
    }
    assert!(i18n::files().any(|(l, f, _)| l == "fr" && f == "room.ftl"));
    assert_eq!(
        i18n::translate("fr", "room-default-name", &params(json!({"n": 3}))),
        "Pièce 3"
    );
    assert_eq!(
        i18n::translate("en", "room-default-name", &params(json!({"n": 3}))),
        "Room 3"
    );
}

/// REQ-02 : toutes les clés au format `domaine-objet-message`, chaque fichier ne porte que les
/// clés de son domaine.
#[test]
fn req02_cles_au_bon_format() {
    for lang in i18n::languages() {
        for k in i18n::keys(lang) {
            assert!(i18n::valid_key(k), "{lang} : clé mal formée {k}");
        }
    }
    for (lang, file, text) in i18n::files() {
        let domain = file.trim_end_matches(".ftl");
        for line in text.lines() {
            if let Some((k, _)) = line.split_once(" =") {
                if !k.starts_with([' ', '#']) && !k.is_empty() {
                    assert!(
                        k.split('-').next() == Some(domain),
                        "{lang}/{file} : clé {k} hors du domaine {domain}"
                    );
                }
            }
        }
    }
    assert_eq!(
        i18n::dotted("error-unknown_language"),
        "error.unknown_language"
    );
    assert!(!i18n::valid_key("Murs"));
    assert!(!i18n::valid_key("error"));
    assert!(!i18n::valid_key("error.unknown"));
    assert!(!i18n::valid_key("error--x"));
}

/// REQ-03 : pluriels CLDR, 0 singulier en français, pluriel en anglais.
#[test]
fn req03_pluriels() {
    let count =
        |lang: &str, n: i64| i18n::translate(lang, "room-count", &params(json!({"count": n})));
    assert_eq!(count("fr", 0), "0 pièce");
    assert_eq!(count("fr", 1), "1 pièce");
    assert_eq!(count("fr", 2), "2 pièces");
    assert_eq!(count("en", 0), "0 rooms");
    assert_eq!(count("en", 1), "1 room");
    assert_eq!(count("en", 2), "2 rooms");
}

/// REQ-04 : variables nommées, aucune marque d'isolement ajoutée.
#[test]
fn req04_variables_nommees() {
    let t = i18n::translate(
        "fr",
        "error-command-not-found",
        &params(json!({"name": "wall.fly"})),
    );
    assert_eq!(t, "La commande « wall.fly » n'existe pas.");
    assert!(!t.contains('\u{2068}'));
}

/// REQ-05 : clé absente en anglais → texte français, clé journalisée ; clé inconnue partout →
/// la clé elle-même.
#[test]
fn req05_repli_sur_le_francais_et_journal() {
    let missing = i18n::keys("fr")
        .into_iter()
        .find(|k| !i18n::has_key("en", k))
        .expect("au moins une clé non traduite en anglais");
    let text = i18n::translate("en", missing, &Map::new());
    assert_eq!(text, i18n::translate("fr", missing, &Map::new()));
    assert!(i18n::missing_keys().contains(&("en".to_owned(), missing.to_owned())));
    assert_eq!(
        i18n::translate("en", "nothing-here", &Map::new()),
        "nothing-here"
    );
    // Langue sans catalogue : français.
    assert_eq!(
        i18n::translate("de", "room-default-name", &params(json!({"n": 1}))),
        "Pièce 1"
    );
}

/// REQ-08 (fonction) : messages et taux de complétude.
#[test]
fn req08_messages_et_completude() {
    assert_eq!(i18n::completeness("fr"), Some(1.0));
    // S22.2/REQ-04 : anglais complet (les clés de test ne comptent pas).
    assert_eq!(
        i18n::completeness("en"),
        Some(1.0),
        "{:?}",
        i18n::untranslated("en")
    );
    let m = i18n::messages("fr").unwrap();
    assert_eq!(m["room-default-name"], "Pièce {$n}");
    assert!(i18n::messages("xx").is_none());
}

/// S22.2/REQ-01 : langue du système négociée parmi les langues livrées, sinon le français.
#[test]
fn s22_2_negociation_de_la_langue() {
    assert_eq!(i18n::negotiate(&["en-GB"]), "en");
    assert_eq!(i18n::negotiate(&["en_US.UTF-8"]), "en");
    assert_eq!(i18n::negotiate(&["fr_CH@euro"]), "fr");
    assert_eq!(i18n::negotiate(&["de-DE", "en"]), "en");
    assert_eq!(i18n::negotiate(&["de-DE"]), "fr");
    assert_eq!(i18n::negotiate(&[]), "fr");
    assert_eq!(i18n::negotiate(&["n'importe quoi"]), "fr");
}
