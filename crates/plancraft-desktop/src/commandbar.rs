//! Barre de commande (S14.10) : outil actif, ses paramètres et le nom de sa commande.
//!
//! Les pastilles de paramètre viennent du schéma d'entrée de la commande de l'outil, comme les
//! champs de l'inspecteur (REQ-02) : aucun formulaire n'est écrit par outil. Sont montrées les
//! propriétés réglables d'avance (nombre, entier, booléen, choix), sans le document, les
//! identifiants ni les géométries que le tracé fournit ; le mode simple masque les propriétés
//! marquées avancées (S14.3/REQ-04).

use std::collections::BTreeMap;

use plancraft_commands::mode::{self, Mode, MARK};
use plancraft_model::LengthUnit;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::inspector::{self, Field, FieldKind};

/// État de la barre de commande.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CommandBar {
    /// Outil actif ; nom traduit : clé `tool-<id>`.
    pub tool: String,
    /// Pastille de l'outil (icône du manifeste) et métier (couleur `trade.<id>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trade: Option<String>,
    /// Commande de l'outil, nom du registre affiché sans traduction (REQ-09).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Pastilles de paramètre, dans l'ordre du schéma ; `value` : valeur retenue (mm).
    pub fields: Vec<Field>,
    /// Paramètres de longueur (mm) : saisis et affichés dans l'unité du projet (INV-8).
    pub lengths: Vec<String>,
    /// Valeurs affichées des longueurs, dans l'unité du projet.
    pub display: BTreeMap<String, String>,
    /// Paramètres masqués par le mode simple.
    pub hidden: usize,
    /// Tracé en cours : une longueur tapée s'applique au segment (REQ-05).
    pub drawing: bool,
    /// Longueur en cours de saisie.
    pub typed: String,
    /// Outil qui s'exécute d'un geste : `true`, bouton Appliquer (Entrée) ; `false`, un clic
    /// dans la vue pose ; absent pour les autres outils.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apply: Option<bool>,
    /// Indication du geste en cours (S24.1) : clé `gesture-hint-*`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Contrôle en cours, déjà traduit (S24.5 : marche, giron et confort de l'escalier).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Le contrôle en cours avertit (S24.5/REQ-09).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub warning: bool,
}

/// Le champ est une longueur en mm : nombre dont la description du schéma le dit. Un diamètre
/// se tape toujours en mm (« 40 » = Ø 40 mm), quelle que soit l'unité du projet (S24.9).
pub fn is_length(f: &Field) -> bool {
    f.kind == FieldKind::Number && f.description.contains("mm") && !f.name.starts_with("diameter")
}

/// Le champ est réglable d'avance par la barre : ni document, ni identifiant, ni géométrie.
fn is_parameter(f: &Field) -> bool {
    f.editable
        && f.kind != FieldKind::Point
        && f.name != "doc"
        && !f.name.ends_with("_id")
        && !f.name.ends_with("_ids")
}

/// Pastilles de la commande de schéma d'entrée `schema`, valeurs `params`, en mode `mode` ; et
/// nombre de paramètres masqués par le mode.
pub fn fields(schema: &Value, params: &Map<String, Value>, mode: Mode) -> (Vec<Field>, usize) {
    let values = Value::Object(params.clone());
    let mut hidden = 0;
    let out = inspector::fields(schema, &values)
        .into_iter()
        .flat_map(|f| match inspector::nested(schema, &f) {
            // Objet que l'outil remplit (section d'un coffrage, remplissage d'un garde-corps) :
            // ses propriétés deviennent des pastilles `objet.propriété` (S24.5).
            Some(subs) => subs,
            None => vec![f],
        })
        .filter(is_parameter)
        .filter(|f| {
            let mark = schema["properties"][&f.name][MARK]
                .as_str()
                .and_then(|m| serde_json::from_value::<Mode>(Value::from(m)).ok())
                .unwrap_or(Mode::Simple);
            let shown = mode::shows(mode, mark);
            if !shown {
                hidden += 1;
            }
            shown
        })
        .collect();
    (out, hidden)
}

/// Sépare un champ composé (`infill.type`) de son objet ; `None` : champ simple.
pub fn split(name: &str) -> Option<(&str, &str)> {
    name.split_once('.')
}

/// Change le sous-champ `name` (`section.width`) dans `params` ; sans valeur, celle de l'outil
/// (`defaults`) revient. Un entraxe et un nombre s'excluent : poser l'un retire l'autre.
pub fn set_nested(
    params: &mut Map<String, Value>,
    defaults: &Map<String, Value>,
    (parent, sub): (&str, &str),
    value: Option<Value>,
) {
    let default = |k: &str| defaults.get(parent).and_then(|d| d.get(k)).cloned();
    let entry = params
        .entry(parent)
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(o) = entry.as_object_mut() else {
        return;
    };
    let other = match sub {
        "count" => Some("spacing"),
        "spacing" => Some("count"),
        _ => None,
    };
    let cleared = value.is_none();
    match value.or_else(|| default(sub)) {
        Some(v) => {
            o.insert(sub.to_owned(), v);
            if let Some(k) = other {
                o.remove(k);
            }
        }
        None => {
            o.remove(sub);
            if let Some((k, v)) = other
                .filter(|_| cleared)
                .and_then(|k| Some((k, default(k)?)))
            {
                o.entry(k).or_insert(v);
            }
        }
    }
}

/// Longueur saisie, avec un signe moins permis devant une valeur simple (décalage d'un mur vers la
/// gauche, S03.11) ; le schéma ou la commande refuse une longueur négative là où elle n'a pas de
/// sens.
fn signed_length(text: &str, unit: LengthUnit) -> Option<f64> {
    use plancraft_render::tools::eval_length;
    match text.trim().strip_prefix(['-', '−']) {
        Some(rest) if !rest.contains(['+', '-', '−']) => eval_length(rest, unit).map(|v| -v),
        Some(_) => None,
        None => eval_length(text, unit),
    }
}

/// Valeur saisie dans une pastille, convertie d'après son champ : longueur lue dans l'unité du
/// projet (`2,57 m`, `10 cm`, `350-7`), nombre, entier ; sinon gardée telle quelle pour que le
/// schéma la refuse (REQ-04). `null` ou texte vide : retour à la valeur de l'outil.
pub fn convert(field: Option<&Field>, value: Value, unit: LengthUnit) -> Option<Value> {
    let text = match &value {
        Value::Null => return None,
        Value::String(s) if s.trim().is_empty() => return None,
        Value::String(s) => s.clone(),
        _ => return Some(value),
    };
    let Some(f) = field else {
        return Some(value);
    };
    let number = || text.trim().replace(',', ".").parse::<f64>().ok();
    let v = match f.kind {
        FieldKind::Number if is_length(f) => signed_length(&text, unit).map(Value::from),
        FieldKind::Number => number().map(Value::from),
        FieldKind::Integer => number()
            .filter(|n| n.fract() == 0.0)
            .map(|n| Value::from(n as i64)),
        FieldKind::Boolean => match text.as_str() {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            _ => None,
        },
        _ => None,
    };
    Some(v.unwrap_or(value))
}
