//! Nombres, dates et montants selon la locale (S22.3), par ICU4X et ses données CLDR compilées
//! dans le binaire (natif et wasm).
//!
//! - Une locale est une étiquette BCP 47 (`fr-CH`) dont la langue a un catalogue de messages
//!   ([`crate::languages`]) ; la région choisit les séparateurs, l'ordre des dates et les symboles.
//! - Les valeurs restent neutres dans le projet (nombres JSON, dates ISO 8601, INV-9) : seul le
//!   texte montré dépend de la locale.
//! - Les séparateurs sont ceux de CLDR, octet pour octet : espace fine insécable U+202F en fr-FR,
//!   espace insécable U+00A0 en fr-CA, apostrophe en fr-CH, etc.

use fixed_decimal::{Decimal, FloatPrecision, SignedRoundingMode, UnsignedRoundingMode};
use icu_calendar::Date;
use icu_datetime::fieldsets::YMD;
use icu_datetime::options::YearStyle;
use icu_datetime::DateTimeFormatter;
use icu_decimal::DecimalFormatter;
use icu_experimental::dimension::currency::formatter::CurrencyFormatter;
use icu_experimental::dimension::currency::CurrencyType;
use icu_locale_core::Locale;
use writeable::Writeable;

/// Version de CLDR des données embarquées (celle des données ICU4X 2.4) : les textes attendus des tests en
/// dépendent.
pub const CLDR_VERSION: &str = "49";

/// Erreur de formatage ou de lecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    /// Étiquette invalide, ou langue sans catalogue de messages.
    UnknownLocale(String),
    /// Valeur illisible : nombre, date ISO ou code de devise. Le texte dit laquelle.
    InvalidValue(String),
}

/// Style d'une date : court (`05/12/2026`) ou long (`5 décembre 2026`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DateStyle {
    #[default]
    Short,
    Long,
}

/// Lit une locale livrée : étiquette BCP 47 valide dont la langue a un catalogue.
pub fn locale(tag: &str) -> Result<Locale, FormatError> {
    let unknown = || FormatError::UnknownLocale(tag.to_owned());
    let loc: Locale = tag.parse().map_err(|_| unknown())?;
    let lang = loc.id.language.as_str().to_owned();
    if !crate::languages().any(|l| l == lang) {
        return Err(unknown());
    }
    Ok(loc)
}

/// Lit un nombre neutre : forme décimale JSON (`1234.5`, `-3`, `1e3`).
pub fn decimal(value: &str) -> Result<Decimal, FormatError> {
    let invalid = || FormatError::InvalidValue(value.to_owned());
    if let Ok(d) = Decimal::try_from_str(value) {
        return Ok(d);
    }
    let f: f64 = value.parse().map_err(|_| invalid())?;
    Decimal::try_from_f64(f, FloatPrecision::RoundTrip).map_err(|_| invalid())
}

fn decimal_formatter(loc: &Locale) -> DecimalFormatter {
    DecimalFormatter::try_new(loc.into(), Default::default())
        .expect("données décimales compilées pour toute locale (repli racine)")
}

/// Nombre écrit dans la locale (REQ-01) : `1234.5` → `1 234,5` (fr-FR), `1,234.5` (en-US).
/// Les chiffres sont gardés tels quels, sans arrondi.
pub fn format_number(tag: &str, value: &str) -> Result<String, FormatError> {
    let loc = locale(tag)?;
    let d = decimal(value)?;
    Ok(decimal_formatter(&loc)
        .format(&d)
        .write_to_string()
        .into_owned())
}

/// Date ISO 8601 (`2026-12-05`) écrite dans la locale (REQ-02), année en entier.
pub fn format_date(tag: &str, iso: &str, style: DateStyle) -> Result<String, FormatError> {
    let loc = locale(tag)?;
    let invalid = || FormatError::InvalidValue(iso.to_owned());
    let mut parts = iso.splitn(3, '-');
    let (Some(y), Some(m), Some(d)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(invalid());
    };
    if y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return Err(invalid());
    }
    let (y, m, d): (i32, u8, u8) = (
        y.parse().map_err(|_| invalid())?,
        m.parse().map_err(|_| invalid())?,
        d.parse().map_err(|_| invalid())?,
    );
    let date = Date::try_new_iso(y, m, d).map_err(|_| invalid())?;
    let fields = match style {
        DateStyle::Short => YMD::short().with_year_style(YearStyle::Full),
        DateStyle::Long => YMD::long(),
    };
    let f = DateTimeFormatter::try_new((&loc).into(), fields)
        .expect("données de dates compilées pour toute locale (repli racine)");
    Ok(f.format(&date).write_to_string().into_owned())
}

/// Chiffres après la virgule d'une devise (ISO 4217, unité mineure) ; 2 par défaut.
pub fn currency_digits(code: &str) -> i16 {
    match code {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX"
        | "VND" | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

/// Montant écrit dans la locale avec le symbole de la devise à sa place (REQ-03) :
/// `1234.5 EUR` → `1 234,50 €` (fr-BE), `€1,234.50` (en-US). Arrondi à l'unité mineure de la
/// devise, demi loin de zéro.
pub fn format_currency(tag: &str, value: &str, currency: &str) -> Result<String, FormatError> {
    let loc = locale(tag)?;
    let code = currency.trim();
    let valid_code = code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase());
    let ty = valid_code
        .then(|| CurrencyType::try_from_str(&code.to_ascii_lowercase()).ok())
        .flatten()
        .ok_or_else(|| FormatError::InvalidValue(currency.to_owned()))?;
    let mut d = decimal(value)?;
    let digits = currency_digits(code);
    d.round_with_mode(
        -digits,
        SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfExpand),
    );
    d.absolute.pad_end(-digits);
    let f = CurrencyFormatter::try_new_symbol((&loc).into(), ty, Default::default())
        .map_err(|_| FormatError::InvalidValue(currency.to_owned()))?;
    let text = f.format_fixed_decimal(&d).write_to_string().into_owned();
    Ok(text)
}

/// Séparateurs de la locale : (décimal, milliers), tirés de CLDR.
pub fn separators(tag: &str) -> Result<(String, String), FormatError> {
    let loc = locale(tag)?;
    let d = Decimal::try_from_str("1000.5").expect("nombre fixe");
    let text = decimal_formatter(&loc)
        .format(&d)
        .write_to_string()
        .into_owned();
    // « 1<milliers>000<décimal>5 » : chiffres latins pour les langues livrées.
    let body = text
        .strip_prefix('1')
        .and_then(|t| t.strip_suffix('5'))
        .ok_or_else(|| FormatError::UnknownLocale(tag.to_owned()))?;
    let (group, dec) = body
        .split_once("000")
        .ok_or_else(|| FormatError::UnknownLocale(tag.to_owned()))?;
    Ok((dec.to_owned(), group.to_owned()))
}

fn is_space(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{a0}' | '\u{202f}' | '\u{2009}')
}

/// Lit un nombre saisi dans la locale (REQ-04) : `2,5` en fr-FR → `2.5`. Accepte le séparateur
/// décimal de la locale, les espaces et le séparateur de milliers de la locale entre groupes de
/// trois chiffres ; le point est aussi lu comme décimal quand il n'est pas le séparateur de
/// milliers (pavé numérique). Renvoie la forme neutre (`2.5`).
pub fn parse_number(tag: &str, text: &str) -> Result<String, FormatError> {
    let (dec, group) = separators(tag)?;
    let invalid = || FormatError::InvalidValue(text.to_owned());
    let t = text.trim();
    let (neg, t) = match t.strip_prefix(['-', '\u{2212}']) {
        Some(rest) => (true, rest.trim_start()),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let group_char = group.chars().next().filter(|_| group.chars().count() == 1);
    let group_is_space = group_char.is_some_and(is_space);
    // Séparateur décimal : celui de la locale, sinon le point s'il ne sert pas aux milliers.
    let dec_char = dec.chars().next().ok_or_else(invalid)?;
    let alt_dec = (dec_char != '.' && group_char != Some('.')).then_some('.');
    let (int_part, frac_part) = match t.find(|c| c == dec_char || Some(c) == alt_dec) {
        Some(i) => {
            let c = t[i..].chars().next().unwrap();
            (&t[..i], Some(&t[i + c.len_utf8()..]))
        }
        None => (t, None),
    };
    // Partie entière : chiffres, groupes de 3 après un séparateur de milliers ou une espace.
    let mut groups: Vec<String> = vec![String::new()];
    for c in int_part.chars() {
        if c.is_ascii_digit() {
            groups.last_mut().unwrap().push(c);
        } else if is_space(c) || Some(c) == group_char || (group_is_space && c == '\'') {
            groups.push(String::new());
        } else {
            return Err(invalid());
        }
    }
    if groups[0].is_empty() || groups[1..].iter().any(|g| g.len() != 3) {
        return Err(invalid());
    }
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    out.extend(groups);
    if let Some(f) = frac_part {
        if f.is_empty() || !f.chars().all(|c| c.is_ascii_digit()) {
            return Err(invalid());
        }
        out.push('.');
        out.push_str(f);
    }
    Ok(out)
}
