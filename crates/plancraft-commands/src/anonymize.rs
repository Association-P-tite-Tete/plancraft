//! Export anonymisé (S11.9) : retire du fichier produit les données personnelles du client.
//!
//! Les champs personnels sont marqués `x-plancraft-personal` dans le schéma du projet et listés
//! dans [`plancraft_model::PERSONAL_FIELDS`] (REQ-02). L'anonymisation travaille sur une copie
//! du projet, jamais sur le projet lui-même : chaque champ retiré est remplacé par un libellé
//! neutre traduit (REQ-03), et chaque reprise exacte d'une valeur personnelle dans un texte libre
//! est remplacée de même. L'aperçu (REQ-05) liste les champs retirés et signale les textes
//! libres qui citent un client, même partiellement (REQ-06).

use plancraft_model::{Address, Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query};

/// Mots trop courants pour signaler un texte libre (civilités).
const CIVILITIES: [&str; 8] = ["m", "mme", "mlle", "mr", "mrs", "ms", "monsieur", "madame"];

/// Valeur personnelle présente dans le projet : clé de [`plancraft_model::PERSONAL_FIELDS`] et
/// texte.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonalValue {
    pub key: &'static str,
    pub value: String,
}

fn tr(lang: &str, key: &str) -> String {
    crate::i18n::translate(lang, key, &Map::new())
}

/// Libellé neutre qui remplace un champ retiré, dans la langue du projet (REQ-03).
pub fn neutral_label(lang: &str, key: &str) -> String {
    tr(lang, &format!("export-anonymize-{}", key.replace('_', "-")))
}

fn address_parts(a: &Address) -> Vec<String> {
    let town = [a.postal_code.as_deref(), a.city.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    a.lines
        .iter()
        .cloned()
        .chain((!town.is_empty()).then_some(town))
        .filter(|s| !s.trim().is_empty())
        .collect()
}

/// Valeurs personnelles présentes, dans l'ordre de [`plancraft_model::PERSONAL_FIELDS`]. Une
/// adresse donne une valeur par ligne.
pub fn personal_values(p: &Project) -> Vec<PersonalValue> {
    let mut out = Vec::new();
    let mut push = |key: &'static str, v: &str| {
        let v = v.trim();
        if !v.is_empty() {
            out.push(PersonalValue {
                key,
                value: v.to_owned(),
            });
        }
    };
    let client = p.info.client.as_ref();
    if let Some(n) = client.and_then(|c| c.name.as_deref()) {
        push("client_name", n);
    }
    for part in client
        .and_then(|c| c.address.as_ref())
        .map(address_parts)
        .unwrap_or_default()
    {
        push("client_address", &part);
    }
    if let Some(v) = client.and_then(|c| c.phone.as_deref()) {
        push("phone", v);
    }
    if let Some(v) = client.and_then(|c| c.email.as_deref()) {
        push("email", v);
    }
    for part in p
        .info
        .site_address
        .as_ref()
        .map(address_parts)
        .unwrap_or_default()
    {
        push("site_address", &part);
    }
    for r in &p.info.cadastral_refs {
        push("cadastral_refs", r);
    }
    out
}

/// Clés des champs personnels remplis, sans doublon, dans l'ordre du schéma.
pub fn removed_fields(p: &Project) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for v in personal_values(p) {
        if !keys.iter().any(|k| k == v.key) {
            keys.push(v.key.to_owned());
        }
    }
    keys
}

fn replace_ci(text: &str, needle: &str, by: &str) -> String {
    if needle.chars().count() < 3 {
        return text.to_owned();
    }
    let lower = text.to_lowercase();
    let n = needle.to_lowercase();
    // Les minuscules peuvent changer la longueur en octets : on ne remplace que si elle est
    // conservée, sinon par comparaison exacte.
    if lower.len() != text.len() {
        return text.replace(needle, by);
    }
    let mut out = String::new();
    let mut last = 0;
    for (i, _) in lower.match_indices(&n) {
        if i < last {
            continue;
        }
        out.push_str(&text[last..i]);
        out.push_str(by);
        last = i + n.len();
    }
    out.push_str(&text[last..]);
    out
}

/// Parcourt les chaînes de `v` hors de la fiche du projet (`/info`).
fn walk_strings(v: &mut Value, path: &str, f: &mut dyn FnMut(&str, &mut String)) {
    match v {
        Value::String(s) => f(path, s),
        Value::Array(a) => {
            for (i, x) in a.iter_mut().enumerate() {
                walk_strings(x, &format!("{path}/{i}"), f);
            }
        }
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                if path.is_empty() && k == "info" {
                    continue;
                }
                walk_strings(x, &format!("{path}/{k}"), f);
            }
        }
        _ => {}
    }
}

/// Copie anonymisée du projet (REQ-01, REQ-03) et clés des champs retirés.
pub fn anonymize(p: &Project) -> (Project, Vec<String>) {
    let lang = p.language.clone();
    let values = personal_values(p);
    let removed = removed_fields(p);
    let mut q = p.clone();
    if let Some(c) = q.info.client.as_mut() {
        if c.name.is_some() {
            c.name = Some(neutral_label(&lang, "client_name"));
        }
        if c.address.is_some() {
            c.address = Some(Address {
                lines: vec![neutral_label(&lang, "client_address")],
                ..Address::default()
            });
        }
        c.phone = None;
        c.email = None;
    }
    if q.info.site_address.is_some() {
        q.info.site_address = Some(Address {
            lines: vec![neutral_label(&lang, "site_address")],
            ..Address::default()
        });
    }
    q.info.cadastral_refs.clear();
    if values.is_empty() {
        return (q, removed);
    }
    // Textes libres : les reprises exactes d'une valeur personnelle sont remplacées, les plus
    // longues d'abord.
    let mut sorted = values;
    sorted.sort_by_key(|v| std::cmp::Reverse(v.value.len()));
    let labels: Vec<(String, String)> = sorted
        .iter()
        .map(|v| (v.value.clone(), neutral_label(&lang, v.key)))
        .collect();
    let Ok(mut json) = serde_json::to_value(&q) else {
        return (q, removed);
    };
    walk_strings(&mut json, "", &mut |_, s| {
        for (needle, by) in &labels {
            *s = replace_ci(s, needle, by);
        }
    });
    let q = serde_json::from_value(json).unwrap_or(q);
    (q, removed)
}

/// Mots d'au moins trois lettres d'une valeur, hors civilités, en minuscules.
fn tokens(v: &str) -> Vec<String> {
    v.split(|c: char| !c.is_alphanumeric() && c != '-')
        .map(|w| w.trim_matches('-').to_lowercase())
        .filter(|w| w.chars().count() >= 3 && w.chars().any(char::is_alphabetic))
        .filter(|w| !CIVILITIES.contains(&w.as_str()))
        .collect()
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '-')
        .map(|w| w.trim_matches('-').to_lowercase())
        .collect()
}

/// Texte libre qui cite une donnée personnelle.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct FreeTextHit {
    /// Objet qui porte le texte ; absent : champ du projet lui-même (nom…).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
    /// Chemin JSON du texte dans `project.json`.
    pub path: String,
    pub text: String,
    /// Champs personnels cités.
    pub keys: Vec<String>,
}

fn object_id_at(json: &Value, path: &str) -> Option<ProjectId> {
    let segs: Vec<&str> = path.split('/').skip(1).collect();
    (0..segs.len()).rev().find_map(|n| {
        let ptr: String = segs[..n].iter().map(|s| format!("/{s}")).collect();
        json.pointer(&ptr)?
            .get("id")?
            .as_str()?
            .parse::<ProjectId>()
            .ok()
    })
}

/// Textes libres (hors fiche du projet) qui citent une valeur personnelle, entière ou par un
/// mot du nom du client ou d'une ligne d'adresse (REQ-06).
pub fn free_text_hits(p: &Project) -> Vec<FreeTextHit> {
    let values = personal_values(p);
    if values.is_empty() {
        return Vec::new();
    }
    let token_keys = ["client_name", "client_address", "site_address"];
    let mut json = serde_json::to_value(p).unwrap_or(Value::Null);
    let snapshot = json.clone();
    let mut hits = Vec::new();
    walk_strings(&mut json, "", &mut |path, s| {
        // Identifiants et codes ne sont pas des textes libres.
        if s.parse::<ProjectId>().is_ok() || path.ends_with("/id") {
            return;
        }
        let lower = s.to_lowercase();
        let ws = words(s);
        let mut keys: Vec<String> = Vec::new();
        for v in &values {
            let full = v.value.chars().count() >= 3 && lower.contains(&v.value.to_lowercase());
            let partial =
                token_keys.contains(&v.key) && tokens(&v.value).iter().any(|t| ws.contains(t));
            if (full || partial) && !keys.iter().any(|k| k == v.key) {
                keys.push(v.key.to_owned());
            }
        }
        if !keys.is_empty() {
            hits.push(FreeTextHit {
                object_id: object_id_at(&snapshot, path),
                path: path.to_owned(),
                text: s.clone(),
                keys,
            });
        }
    });
    hits
}

/// Aperçu d'une valeur : début seulement, pour ne pas la répéter en entier.
fn preview(v: &str) -> String {
    let head: String = v.chars().take(3).collect();
    if v.chars().count() > 3 {
        format!("{head}…")
    } else {
        head
    }
}

// --- export.anonymize_preview ------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PreviewField {
    /// Clé du champ personnel (`client_name`, `client_address`, `phone`, `email`,
    /// `site_address`, `cadastral_refs`).
    pub key: String,
    /// Début de la valeur retirée.
    pub value_preview: String,
    /// Libellé qui la remplace dans le fichier produit.
    pub replacement: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PreviewOutput {
    /// Champs retirés par un export anonymisé.
    pub fields: Vec<PreviewField>,
    /// Textes libres qui citent une donnée personnelle, à relire avant d'exporter.
    pub free_text_hits: Vec<FreeTextHit>,
}

/// `export.anonymize_preview` : ce qu'un export anonymisé retirera (REQ-05) et les textes
/// libres qui citent le client (REQ-06).
pub struct ExportAnonymizePreview;
impl CommandInfo for ExportAnonymizePreview {
    type Input = PreviewInput;
    type Output = PreviewOutput;
    const NAME: &'static str = "export.anonymize_preview";
    const SUMMARY_KEY: &'static str = "export-anonymize-preview-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"fields": [], "free_text_hits": []}"#,
    }];
}
impl Query<Workspace> for ExportAnonymizePreview {
    fn run(&self, input: PreviewInput, ws: &Workspace) -> Result<PreviewOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(PreviewOutput {
            fields: personal_values(p)
                .into_iter()
                .map(|v| PreviewField {
                    key: v.key.to_owned(),
                    value_preview: preview(&v.value),
                    replacement: neutral_label(&p.language, v.key),
                })
                .collect(),
            free_text_hits: free_text_hits(p),
        })
    }
}
