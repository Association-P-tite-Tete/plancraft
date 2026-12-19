//! Tests de la story S22.3 : nombres, dates et monnaies selon la locale (tableau « Vérification »).
//!
//! Textes attendus : données CLDR embarquées (`format::CLDR_VERSION`), comparés octet pour octet.
//! U+202F espace fine insécable, U+00A0 espace insécable.

use plancraft_i18n::format::{
    format_currency, format_date, format_number, parse_number, separators, DateStyle, FormatError,
    CLDR_VERSION,
};

/// REQ-05 : locales couvertes par la suite.
const LOCALES: [&str; 5] = ["fr-FR", "fr-BE", "fr-CH", "fr-CA", "en-US"];

#[test]
fn version_cldr_notee() {
    assert_eq!(CLDR_VERSION, "49");
}

/// REQ-01 : séparateurs décimal et de milliers de la locale.
#[test]
fn req01_nombres() {
    let got: Vec<String> = LOCALES
        .iter()
        .map(|l| format_number(l, "1234.5").unwrap())
        .collect();
    assert_eq!(
        got,
        [
            "1\u{202f}234,5",
            "1\u{202f}234,5",
            "1'234,5",
            "1\u{a0}234,5",
            "1,234.5"
        ]
    );
    assert_eq!(
        format_number("fr-FR", "-1234567.25").unwrap(),
        "-1\u{202f}234\u{202f}567,25"
    );
    assert_eq!(format_number("en-US", "0.5").unwrap(), "0.5");
    assert_eq!(format_number("fr-LU", "1234.5").unwrap(), "1.234,5");
    assert_eq!(format_number("en-US", "1e3").unwrap(), "1,000");
}

/// REQ-02 : dates courtes et longues.
#[test]
fn req02_dates() {
    let short: Vec<String> = LOCALES
        .iter()
        .map(|l| format_date(l, "2026-12-05", DateStyle::Short).unwrap())
        .collect();
    assert_eq!(
        short,
        [
            "05/12/2026",
            "5/12/2026",
            "05.12.2026",
            "2026-12-05",
            "12/5/2026"
        ]
    );
    assert_eq!(
        format_date("fr-FR", "2026-12-05", DateStyle::Long).unwrap(),
        "5 décembre 2026"
    );
    assert_eq!(
        format_date("en-US", "2026-12-05", DateStyle::Long).unwrap(),
        "December 5, 2026"
    );
    for bad in ["2026-13-01", "2026-02-30", "05/12/2026", "2026-1-5", ""] {
        assert_eq!(
            format_date("fr-FR", bad, DateStyle::Short),
            Err(FormatError::InvalidValue(bad.to_owned())),
            "{bad}"
        );
    }
}

/// REQ-03 : code et position du symbole, unité mineure de la devise.
#[test]
fn req03_monnaies() {
    assert_eq!(
        format_currency("fr-BE", "1234.5", "EUR").unwrap(),
        "1\u{202f}234,50\u{a0}€"
    );
    assert_eq!(
        format_currency("fr-CA", "1234.5", "CAD").unwrap(),
        "1\u{a0}234,50\u{a0}$"
    );
    assert_eq!(
        format_currency("fr-FR", "1234.5", "EUR").unwrap(),
        "1\u{202f}234,50\u{a0}€"
    );
    assert_eq!(
        format_currency("fr-CH", "1234.5", "CHF").unwrap(),
        "1'234,50\u{a0}CHF"
    );
    assert_eq!(
        format_currency("en-US", "1234.5", "USD").unwrap(),
        "$1,234.50"
    );
    assert_eq!(
        format_currency("en-US", "1234.5", "EUR").unwrap(),
        "€1,234.50"
    );
    // Arrondi à l'unité mineure, demi loin de zéro ; yen sans décimales.
    assert_eq!(format_currency("en-US", "0.125", "USD").unwrap(), "$0.13");
    assert_eq!(format_currency("en-US", "1234.5", "JPY").unwrap(), "¥1,235");
    for bad in ["eur", "EURO", "", "E1R"] {
        assert_eq!(
            format_currency("fr-FR", "1", bad),
            Err(FormatError::InvalidValue(bad.to_owned()))
        );
    }
}

/// REQ-04 : saisie avec le séparateur décimal de la locale.
#[test]
fn req04_saisie() {
    assert_eq!(parse_number("fr-FR", "2,5").unwrap(), "2.5");
    assert_eq!(parse_number("fr-FR", "2.5").unwrap(), "2.5");
    assert_eq!(parse_number("fr-FR", "1 234,5").unwrap(), "1234.5");
    assert_eq!(parse_number("fr-FR", "1\u{202f}234,5").unwrap(), "1234.5");
    assert_eq!(parse_number("fr-FR", "-12").unwrap(), "-12");
    assert_eq!(parse_number("fr-CH", "1'234,5").unwrap(), "1234.5");
    assert_eq!(parse_number("fr-CA", "1\u{a0}234,5").unwrap(), "1234.5");
    assert_eq!(parse_number("en-US", "1,234.5").unwrap(), "1234.5");
    assert_eq!(parse_number("fr-LU", "1.234,5").unwrap(), "1234.5");
    // Le séparateur de milliers n'est pas pris pour un décimal.
    for (l, bad) in [
        ("en-US", "2,5"),
        ("fr-LU", "2.5"),
        ("fr-FR", "abc"),
        ("fr-FR", "2,"),
        ("fr-FR", ""),
        ("fr-FR", "1 23,4"),
    ] {
        assert_eq!(
            parse_number(l, bad),
            Err(FormatError::InvalidValue(bad.to_owned())),
            "{l} {bad}"
        );
    }
}

/// REQ-05 : chaque locale testée a ses séparateurs et l'aller-retour est sans perte.
#[test]
fn req05_aller_retour() {
    for l in LOCALES {
        let (dec, _) = separators(l).unwrap();
        assert!(dec == "," || dec == ".", "{l}");
        let text = format_number(l, "-9876543.21").unwrap();
        assert_eq!(parse_number(l, &text).unwrap(), "-9876543.21", "{l}");
    }
}

#[test]
fn locale_inconnue() {
    for bad in ["de-DE", "xx", "", "fr_FR!"] {
        assert_eq!(
            format_number(bad, "1"),
            Err(FormatError::UnknownLocale(bad.to_owned()))
        );
    }
}
