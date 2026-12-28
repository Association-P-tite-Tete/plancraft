//! Barre de commande (S14.10) : outil actif, ses paramètres et le nom de sa commande.
//!
//! Les pastilles de paramètre viennent du schéma d'entrée de la commande de l'outil, comme les
//! champs de l'inspecteur (REQ-02) : aucun formulaire n'est écrit par outil. Sont montrées les
//! propriétés réglables d'avance (nombre, entier, booléen, choix), sans le document, les
//! identifiants ni les géométries que le tracé fournit ; le mode simple masque les propriétés
//! marquées avancées (S14.3/REQ-04).

use std::collections::BTreeMap;

use plancraft_commands::i18n;
use plancraft_commands::mode::{self, Mode, MARK};
use plancraft_model::LengthUnit;
use serde::Serialize;
use serde_json::{json, Map, Value};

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
    /// Texte des champs vides : valeur par défaut avec son unité si elle est connue, sinon l'unité
    /// dans laquelle le nombre tapé sera lu.
    pub placeholders: BTreeMap<String, String>,
    /// Infobulles des longueurs, dans l'unité du projet (les descriptions comptent en mm).
    pub help: BTreeMap<String, String>,
    /// Paramètres masqués par le mode simple.
    pub hidden: usize,
    /// Tracé en cours : une longueur tapée s'applique au segment (REQ-05).
    pub drawing: bool,
    /// Longueur en cours de saisie.
    pub typed: String,
    /// Tracé point à point commencé (S14.15) : bouton Terminer, sans attendre la touche Entrée.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub finish: bool,
    /// Longueur proposée par l'outil Croquis (S14.16), dans l'unité du projet : à garder ou à
    /// remplacer, puis Valider ou Refaire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<String>,
    /// Outil Croquis : le trait se cale sur les angles du projet (`snap.set`, touche F10).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angles: Option<bool>,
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
/// se tape toujours en mm (« 40 » = Ø 40 mm), quelle que soit l'unité du projet (S24.9) ; de même
/// une taille sur le papier (« mm papier ») et une section en mm².
pub fn is_length(f: &Field) -> bool {
    f.kind == FieldKind::Number
        && f.description.contains("mm")
        && !f.description.contains("mm²")
        && !f.description.contains("mm papier")
        && !f.name.starts_with("diameter")
}

/// Valeur par défaut écrite dans la description (« défaut 50 », « 200 par défaut ») et sa place.
fn written_default(text: &str) -> Option<(std::ops::Range<usize>, f64)> {
    let digit = |c: char| c.is_ascii_digit() || c == ',';
    let after = text.match_indices("défaut").find_map(|(i, m)| {
        let start = i + m.len() + usize::from(text[i + m.len()..].starts_with(' '));
        let end = text[start..]
            .find(|c| !digit(c))
            .map_or(text.len(), |n| start + n);
        (end > start).then_some(start..end)
    });
    let range = after.or_else(|| {
        let end = text.find(" par défaut")?;
        let start = text[..end].rfind(|c| !digit(c)).map_or(0, |i| {
            i + text[i..].chars().next().map_or(1, char::len_utf8)
        });
        (end > start).then_some(start..end)
    })?;
    let value = text[range.clone()].replace(',', ".").parse().ok()?;
    Some((range, value))
}

/// Unité d'un nombre tapé seul dans la barre.
fn unit_suffix(unit: LengthUnit) -> &'static str {
    match unit {
        LengthUnit::Millimeter => "mm",
        LengthUnit::Centimeter => "cm",
        LengthUnit::Meter => "m",
        LengthUnit::FootInch => "ft",
    }
}

/// Texte du champ `f` tant qu'il est vide : `default` (mm) ou la valeur par défaut que donne sa
/// description, dans l'unité du projet ; sinon l'unité seule. `None` : champ sans unité connue.
pub fn placeholder(
    f: &Field,
    default: Option<f64>,
    unit: LengthUnit,
    lang: &str,
) -> Option<String> {
    if f.kind != FieldKind::Number {
        return None;
    }
    if is_length(f) {
        let mm = default.or_else(|| written_default(&f.description).map(|(_, v)| v));
        return Some(mm.map_or_else(
            || unit_suffix(unit).to_owned(),
            |mm| plancraft_commands::view::format_length(mm, unit, lang),
        ));
    }
    let fixed = ["mm²", "mm"];
    let found = fixed.into_iter().find(|u| f.description.contains(u))?;
    Some(found.to_owned())
}

/// Description d'une longueur pour l'infobulle : le schéma compte en mm, la barre dans l'unité du
/// projet. L'unité du schéma est retirée et la valeur par défaut convertie.
pub fn length_help(description: &str, unit: LengthUnit, lang: &str) -> String {
    let mut out = description.to_owned();
    if let Some((range, mm)) = written_default(description) {
        out.replace_range(
            range,
            &plancraft_commands::view::format_length(mm, unit, lang),
        );
    }
    for mark in [", en mm", " en mm", " (mm)"] {
        out = out.replace(mark, "");
    }
    out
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

/// Réglages que l'outil `tool` décide lui-même ou lit dans le clic : hors de la barre.
pub fn settled(tool: &str) -> &'static [&'static str] {
    match tool {
        "elevation" => &["kind", "direction", "all_facades", "side", "wall_offset"],
        "facade" => &["kind", "direction", "side", "room_id", "wall_offset"],
        "lining" => &["side"],
        // Côté haut : par son numéro, pour l'assistant ; sens : seulement contre une maison.
        "roof" => &["fall", "high_side"],
        "roof-annex" => &["high_side", "ridge_direction_deg"],
        "sketch" => &["snap"],
        _ => &[],
    }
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

/// Nom du réglage `field`, comme dans l'interface : le nom propre à la commande, sinon le nom
/// commun, sinon sa description.
pub fn field_name(command: &str, field: &str, description: &str, lang: &str) -> String {
    let own = format!("inspector-field-{}-{field}", command.replace('.', "-"));
    let common = format!("inspector-field-{}", field.replace('.', "-"));
    match [own, common].iter().find(|k| i18n::has_key(lang, k)) {
        Some(key) => i18n::translate(lang, key, &Map::new()),
        None => description.to_owned(),
    }
}

/// Nom de la catégorie `category` d'un objet à choisir ; une catégorie sans nom se dit « objet ».
pub fn object_name(category: &str, lang: &str) -> String {
    let own = format!("inspector-category-{category}");
    let key = match i18n::has_key(lang, &own) {
        true => own.as_str(),
        false => "inspector-category-object",
    };
    i18n::translate(lang, key, &Map::new())
}

/// Message d'une saisie refusée : clé et paramètres, avec le nom du réglage et ce qui est attendu
/// (« Épaisseur : tapez une longueur, comme 20 cm »). `value` : valeur lue ; `length` : le champ
/// est une longueur de l'unité du projet. `None` : le champ n'est pas un nombre.
pub fn refusal(
    command: &str,
    f: &Field,
    value: &Value,
    length: bool,
    unit: LengthUnit,
    lang: &str,
) -> Option<(&'static str, Value)> {
    if !matches!(f.kind, FieldKind::Number | FieldKind::Integer) {
        return None;
    }
    let mut name = field_name(command, &f.name, &f.description, lang);
    // La valeur montrée porte déjà son unité.
    if length {
        if let Some(short) = name.strip_suffix("(mm)") {
            name = short.trim_end().to_owned();
        }
    }
    let show = |v: f64| match length {
        // « 20 cm » plutôt que « 20,0 cm » : le message tient dans une barre étroite.
        true => plancraft_commands::view::format_length(v, unit, lang)
            .replacen(",0 ", " ", 1)
            .replacen(".0 ", " ", 1),
        false if lang == "fr" => v.to_string().replace('.', ","),
        false => v.to_string(),
    };
    let bound = value.as_f64().and_then(|v| {
        let low = f.minimum.filter(|m| match f.exclusive_minimum {
            true => v <= *m,
            false => v < *m,
        });
        match (low, f.maximum.filter(|m| v > *m)) {
            (Some(m), _) if f.exclusive_minimum => Some(("commandbar-refused-above", m)),
            (Some(m), _) => Some(("commandbar-refused-least", m)),
            (_, Some(m)) => Some(("commandbar-refused-most", m)),
            _ => None,
        }
    });
    Some(match bound {
        Some((key, m)) => (key, json!({ "field": name, "bound": show(m) })),
        None if length => (
            "commandbar-refused-length",
            json!({ "field": name, "example": show(200.0) }),
        ),
        None if f.kind == FieldKind::Integer => {
            ("commandbar-refused-integer", json!({ "field": name }))
        }
        None => ("commandbar-refused-number", json!({ "field": name })),
    })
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
