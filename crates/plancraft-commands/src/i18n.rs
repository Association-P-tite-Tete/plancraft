//! Traduction des clés de message (S02.1/REQ-11, REQ-12 ; INV-6).
//!
//! Catalogues au format Fluent (`locales/<langue>.ftl`), limités ici à des messages simples
//! `clé = texte` avec des variables `{ $nom }`. Le mécanisme complet (pluriels, sélecteurs,
//! langues chargées à l'exécution) sera livré par S22.1 avec la bibliothèque `fluent` : les
//! catalogues resteront valides.

use serde_json::{Map, Value};

/// Langue de référence, utilisée quand une clé manque dans la langue demandée.
pub const DEFAULT_LANG: &str = "fr";

const CATALOGS: &[(&str, &str)] = &[
    ("fr", include_str!("../locales/fr.ftl")),
    ("en", include_str!("../locales/en.ftl")),
];

fn lookup(lang: &str, key: &str) -> Option<&'static str> {
    let (_, text) = CATALOGS.iter().find(|(l, _)| *l == lang)?;
    text.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (k.trim() == key && !line.starts_with('#')).then(|| v.trim())
    })
}

/// Texte de `key` dans `lang`, sinon en français, sinon la clé elle-même ; variables remplacées.
pub fn translate(lang: &str, key: &str, params: &Map<String, Value>) -> String {
    let template = lookup(lang, key)
        .or_else(|| lookup(DEFAULT_LANG, key))
        .unwrap_or(key);
    let mut out = template.to_owned();
    for (name, value) in params {
        let text = match value {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        out = out.replace(&format!("{{ ${name} }}"), &text);
    }
    out
}

/// Langues qui ont un catalogue.
pub fn languages() -> impl Iterator<Item = &'static str> {
    CATALOGS.iter().map(|(l, _)| *l)
}

/// Vrai si `key` a une traduction dans `lang` (sans repli).
pub fn has_key(lang: &str, key: &str) -> bool {
    lookup(lang, key).is_some()
}
