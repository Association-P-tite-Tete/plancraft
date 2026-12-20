//! Catalogues de messages de PlanCraft (S22.1) : tout texte montré à l'utilisateur (interface,
//! CLI, erreurs, documents) vient d'un catalogue Fluent, un dossier par langue
//! (`locales/<langue>/<domaine>.ftl`), embarqué dans le binaire et en wasm (INV-6).
//!
//! - Clés stables en anglais `domaine.objet.message` (REQ-02). Fluent n'admet pas le point dans
//!   un identifiant : dans les fichiers `.ftl`, les segments sont séparés par `-` et les mots d'un
//!   segment par `_` (`error.unknown_language` s'écrit `error-unknown_language`). [`dotted`]
//!   donne la forme pointée.
//! - Pluriels choisis par les règles CLDR de la langue (REQ-03), valeurs insérées par variables
//!   nommées `{ $nom }` (REQ-04).
//! - Clé absente dans la langue demandée : texte français (langue source), clé journalisée
//!   (REQ-05, [`missing_keys`]).

pub mod format;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock};

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use serde_json::{Map, Value};

include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

/// Langue source, utilisée quand une clé manque dans la langue demandée.
pub const DEFAULT_LANG: &str = "fr";

/// Catalogue chargé d'une langue.
struct Catalog {
    lang: &'static str,
    bundle: FluentBundle<FluentResource>,
    keys: BTreeSet<String>,
}

/// Erreur de lecture d'un catalogue : fichier, détail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogError {
    pub file: String,
    pub detail: String,
}

fn load(lang: &'static str, files: &[(&str, &str)]) -> Result<Catalog, CatalogError> {
    let id: unic_langid::LanguageIdentifier = lang.parse().map_err(|_| CatalogError {
        file: lang.to_owned(),
        detail: "langue invalide".to_owned(),
    })?;
    let mut bundle = FluentBundle::new_concurrent(vec![id]);
    // Pas de marques d'isolement bidirectionnel autour des valeurs : textes en ligne et fichiers.
    bundle.set_use_isolating(false);
    let mut keys = BTreeSet::new();
    for (name, text) in files {
        let file = format!("{lang}/{name}");
        let res =
            FluentResource::try_new((*text).to_owned()).map_err(|(_, errs)| CatalogError {
                file: file.clone(),
                detail: format!("{errs:?}"),
            })?;
        for entry in res.entries() {
            if let fluent_syntax::ast::Entry::Message(m) = entry {
                keys.insert(m.id.name.to_owned());
            }
        }
        bundle.add_resource(res).map_err(|errs| CatalogError {
            file,
            detail: format!("{errs:?}"),
        })?;
    }
    Ok(Catalog { lang, bundle, keys })
}

/// Lit tous les catalogues embarqués (utilisé par les tests pour un message d'erreur précis).
pub fn check() -> Result<(), CatalogError> {
    for (lang, files) in CATALOGS {
        load(lang, files)?;
    }
    Ok(())
}

fn catalogs() -> &'static [Catalog] {
    static C: OnceLock<Vec<Catalog>> = OnceLock::new();
    C.get_or_init(|| {
        CATALOGS
            .iter()
            .map(|(lang, files)| load(lang, files).expect("catalogues embarqués valides"))
            .collect()
    })
}

fn catalog(lang: &str) -> Option<&'static Catalog> {
    catalogs().iter().find(|c| c.lang == lang)
}

/// Langues qui ont un catalogue.
pub fn languages() -> impl Iterator<Item = &'static str> {
    catalogs().iter().map(|c| c.lang)
}

/// Fichiers `.ftl` embarqués `(langue, fichier, contenu)`.
pub fn files() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    CATALOGS
        .iter()
        .flat_map(|(lang, files)| files.iter().map(move |(n, t)| (*lang, *n, *t)))
}

/// Forme pointée d'une clé : `error-unknown_language` → `error.unknown_language`.
pub fn dotted(key: &str) -> String {
    key.replace('-', ".")
}

/// Clé au format `domaine-objet-message` : au moins deux segments en minuscules ASCII, mots d'un
/// segment liés par `_` (REQ-02).
pub fn valid_key(key: &str) -> bool {
    let mut n = 0;
    for (i, seg) in key.split('-').enumerate() {
        let ok = !seg.is_empty()
            && seg
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            && (i > 0 || seg.as_bytes()[0].is_ascii_lowercase());
        if !ok {
            return false;
        }
        n += 1;
    }
    n >= 2
}

fn args(params: &Map<String, Value>) -> FluentArgs<'static> {
    let mut a = FluentArgs::new();
    for (name, value) in params {
        let v: FluentValue<'static> = match value {
            Value::Number(n) => match (n.as_i64(), n.as_f64()) {
                (Some(i), _) => FluentValue::from(i),
                (None, Some(f)) => FluentValue::from(f),
                _ => FluentValue::from(n.to_string()),
            },
            Value::String(s) => FluentValue::from(s.clone()),
            other => FluentValue::from(other.to_string()),
        };
        a.set(name.clone(), v);
    }
    a
}

fn format(c: &Catalog, key: &str, params: &Map<String, Value>) -> Option<String> {
    let msg = c.bundle.get_message(key)?;
    let pattern = msg.value()?;
    let mut errors = Vec::new();
    let a = args(params);
    Some(
        c.bundle
            .format_pattern(pattern, Some(&a), &mut errors)
            .into_owned(),
    )
}

fn missing_journal() -> &'static Mutex<BTreeSet<(String, String)>> {
    static M: OnceLock<Mutex<BTreeSet<(String, String)>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

/// Clés demandées absentes de leur langue, `(langue, clé)` (REQ-05).
pub fn missing_keys() -> Vec<(String, String)> {
    missing_journal()
        .lock()
        .map(|m| m.iter().cloned().collect())
        .unwrap_or_default()
}

fn note_missing(lang: &str, key: &str) {
    if let Ok(mut m) = missing_journal().lock() {
        if m.insert((lang.to_owned(), key.to_owned())) {
            log::warn!("i18n : clé « {key} » absente du catalogue « {lang} »");
        }
    }
}

/// Texte de `key` dans `lang`, sinon en français (clé journalisée), sinon la clé elle-même ;
/// variables nommées remplacées, pluriel choisi selon la langue.
pub fn translate(lang: &str, key: &str, params: &Map<String, Value>) -> String {
    if let Some(t) = catalog(lang).and_then(|c| format(c, key, params)) {
        return t;
    }
    note_missing(lang, key);
    catalog(DEFAULT_LANG)
        .and_then(|c| format(c, key, params))
        .unwrap_or_else(|| key.to_owned())
}

/// Vrai si `key` a une traduction dans `lang` (sans repli).
pub fn has_key(lang: &str, key: &str) -> bool {
    catalog(lang).is_some_and(|c| c.keys.contains(key))
}

/// Clés d'une langue, triées.
pub fn keys(lang: &str) -> Vec<&'static str> {
    catalog(lang)
        .map(|c| c.keys.iter().map(String::as_str).collect())
        .unwrap_or_default()
}

/// Messages d'une langue, clé → texte sans valeurs (variables laissées `{ $nom }`) ; `None` :
/// langue sans catalogue.
pub fn messages(lang: &str) -> Option<BTreeMap<String, String>> {
    let c = catalog(lang)?;
    Some(
        c.keys
            .iter()
            .filter_map(|k| {
                let msg = c.bundle.get_message(k)?;
                let mut errors = Vec::new();
                let text = c
                    .bundle
                    .format_pattern(msg.value()?, None, &mut errors)
                    .into_owned();
                Some((k.clone(), text))
            })
            .collect(),
    )
}

/// Préfixe des clés réservées aux commandes et aux tests internes (domaine `test`), jamais
/// livrées à l'utilisateur : elles ne comptent pas dans la complétude.
pub const TEST_PREFIX: &str = "test-";

/// Part des clés livrées de la langue source traduites dans `lang`, entre 0 et 1 (S22.2/REQ-04 :
/// l'anglais doit être à 1). Les clés du domaine `test` ne comptent pas.
pub fn completeness(lang: &str) -> Option<f64> {
    let own = catalog(lang)?;
    let source = catalog(DEFAULT_LANG)?;
    let shipped: Vec<&String> = source
        .keys
        .iter()
        .filter(|k| !k.starts_with(TEST_PREFIX))
        .collect();
    if shipped.is_empty() {
        return Some(1.0);
    }
    let done = shipped.iter().filter(|k| own.keys.contains(**k)).count();
    Some(done as f64 / shipped.len() as f64)
}

/// Clés livrées de la langue source absentes de `lang` (S22.2/REQ-04), triées.
pub fn untranslated(lang: &str) -> Vec<&'static str> {
    let (Some(own), Some(source)) = (catalog(lang), catalog(DEFAULT_LANG)) else {
        return Vec::new();
    };
    source
        .keys
        .iter()
        .filter(|k| !k.starts_with(TEST_PREFIX) && !own.keys.contains(*k))
        .map(String::as_str)
        .collect()
}

/// Langue livrée la plus proche des langues demandées, dans l'ordre de préférence (S22.2/REQ-01) :
/// négociation `fluent-langneg` (`en-GB` → `en`), sinon le français. Accepte les formes système
/// `en_GB.UTF-8` ou `fr_CH@euro`.
pub fn negotiate(requested: &[&str]) -> &'static str {
    use fluent_langneg::{negotiate_languages, NegotiationStrategy};
    use unic_langid::LanguageIdentifier;
    let requested: Vec<LanguageIdentifier> = requested
        .iter()
        .filter_map(|r| {
            let tag = r
                .split(['.', '@'])
                .next()
                .unwrap_or_default()
                .replace('_', "-");
            tag.parse().ok()
        })
        .collect();
    let available: Vec<LanguageIdentifier> = languages().filter_map(|l| l.parse().ok()).collect();
    let default: LanguageIdentifier = DEFAULT_LANG.parse().expect("langue source valide");
    let chosen = negotiate_languages(
        &requested,
        &available,
        Some(&default),
        NegotiationStrategy::Lookup,
    );
    let tag = chosen
        .first()
        .map(|l| l.to_string())
        .unwrap_or_else(|| DEFAULT_LANG.to_owned());
    languages().find(|l| *l == tag).unwrap_or(DEFAULT_LANG)
}
