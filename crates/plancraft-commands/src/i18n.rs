//! Traduction des clés de message (S02.1/REQ-11, REQ-12 ; INV-6) : catalogues Fluent de la crate
//! `plancraft-i18n` (S22.1), repris ici pour les commandes, la CLI, le serveur MCP et le rendu.

pub use plancraft_i18n::{
    completeness, dotted, format, has_key, keys, languages, messages, missing_keys, translate,
    valid_key, DEFAULT_LANG,
};
