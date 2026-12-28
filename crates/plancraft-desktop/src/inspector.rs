//! Inspecteur générique (S14.1/REQ-05, REQ-06) : les champs viennent du schéma d'entrée de la
//! commande `*.update` du type de l'objet, les valeurs de `object.get`. Aucun formulaire n'est
//! écrit par type : un nouveau champ de `*.update` apparaît seul dans l'inspecteur.

use plancraft_model::{FloorType, Level};
use serde::Serialize;
use serde_json::{Map, Value};

/// Nature d'un champ, qui choisit le contrôle affiché.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    /// Nombre (longueurs en mm, angles en degrés).
    Number,
    Integer,
    Text,
    Boolean,
    /// Choix dans une liste fermée.
    Choice,
    /// Point `[x, y]` en mm.
    Point,
    /// Valeur composée (contour, objet) : montrée, modifiable par commande seulement.
    Complex,
}

/// Choix d'une liste fermée.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Choice {
    pub value: Value,
    /// Description du schéma (texte de repli si la clé `inspector-value-<valeur>` manque).
    pub description: String,
}

/// Champ de l'inspecteur.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Field {
    /// Nom de la propriété dans l'entrée de `*.update`.
    pub name: String,
    pub kind: FieldKind,
    /// Valeur actuelle de l'objet (`null` si l'objet ne l'enregistre pas).
    pub value: Value,
    /// Description du schéma (texte de repli si la clé `inspector-field-<nom>` manque).
    pub description: String,
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    /// La borne basse est exclue (épaisseur > 0).
    pub exclusive_minimum: bool,
    pub choices: Vec<Choice>,
    /// Clé d'une phrase sous le champ : d'où vient sa valeur, comment en changer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<&'static str>,
    /// `false` : valeur composée, montrée seulement.
    pub editable: bool,
}

/// Réglages d'un objet portés par une autre commande que son `*.update` (S24.20) : données
/// thermiques, passage d'air.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Section {
    /// Identifiant dans le formulaire : `<commande>`, suivi de `#<matériau>` pour une couche.
    pub id: String,
    pub command: String,
    /// Clé de traduction du titre.
    pub title: &'static str,
    /// Nom montré après le titre (matériau d'une couche).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Clé d'une phrase sous le titre : portée de la saisie.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<&'static str>,
    /// Entrée de la commande, sans le document ni la valeur modifiée.
    pub input: Map<String, Value>,
    pub fields: Vec<Field>,
}

/// Formulaire d'un objet.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Form {
    pub object_id: String,
    pub category: String,
    /// Commande appelée à chaque modification.
    pub command: String,
    /// Propriété de l'entrée qui désigne l'objet (`wall_id`…).
    pub id_field: String,
    pub fields: Vec<Field>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<Section>,
    /// Une propriété avancée, masquée en mode simple, a une valeur particulière (S14.3/REQ-09).
    pub advanced_hint: bool,
    /// État de phase de l'objet (`kept`, `demolished`, `new`) ; absent pour un objet sans
    /// phase (S14.12/REQ-06).
    pub phase: Option<&'static str>,
}

/// Propriété d'identification : le champ obligatoire autre que `doc`.
pub fn id_field(schema: &Value) -> Option<String> {
    schema["required"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .find(|n| *n != "doc")
        .map(str::to_owned)
}

/// Champs de l'entrée `schema` d'une commande `*.update`, avec les valeurs de `properties`.
pub fn fields(schema: &Value, properties: &Value) -> Vec<Field> {
    // Une commande de création n'a pas forcément d'identifiant : sa première propriété
    // obligatoire peut être un réglage (hauteur d'un faux plafond).
    let id = id_field(schema).filter(|n| n.ends_with("id"));
    let mut out = all_fields(schema, properties);
    out.retain(|f| Some(&f.name) != id.as_ref());
    out
}

/// Champs de l'entrée `schema` d'une commande quelconque, sans le document, avec les valeurs
/// de `properties`.
pub fn all_fields(schema: &Value, properties: &Value) -> Vec<Field> {
    let defs = schema.get("$defs").cloned().unwrap_or(Value::Null);
    let Some(props) = schema["properties"].as_object() else {
        return Vec::new();
    };
    let mut out: Vec<Field> = props
        .iter()
        .filter(|(name, _)| name.as_str() != "doc")
        .map(|(name, prop)| field(name, prop, &defs, properties.get(name)))
        .collect();
    // Champs simples d'abord, dans l'ordre du schéma (alphabétique) ; composés à la fin.
    out.sort_by_key(|f| !f.editable);
    out
}

/// Sous-champs `objet.propriété` d'un champ composé dont la valeur est un objet, d'après son
/// schéma ; `None` : champ simple, ou objet que rien ne remplit.
pub fn nested(schema: &Value, f: &Field) -> Option<Vec<Field>> {
    if f.kind != FieldKind::Complex {
        return None;
    }
    let values = f.value.as_object()?;
    let defs = schema.get("$defs").cloned().unwrap_or(Value::Null);
    let prop = resolve(&schema["properties"][&f.name], &defs);
    let props = prop["properties"].as_object()?;
    Some(
        props
            .iter()
            .map(|(k, p)| field(&format!("{}.{k}", f.name), p, &defs, values.get(k)))
            .collect(),
    )
}

/// Description lisible par tous : sans les renvois aux exigences du projet (« (REQ-02) »,
/// « (S24.9) »).
fn readable(description: &str) -> String {
    let reference = |group: &str| {
        group.contains("REQ-")
            || group
                .strip_prefix('S')
                .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()) && r.contains('.'))
    };
    let mut out = String::new();
    let mut rest = description;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open..].find(')').map(|i| open + i) else {
            break;
        };
        if reference(&rest[open + 1..close]) {
            out.push_str(rest[..open].trim_end());
        } else {
            out.push_str(&rest[..=close]);
        }
        rest = &rest[close + 1..];
    }
    out + rest
}

fn field(name: &str, prop: &Value, defs: &Value, value: Option<&Value>) -> Field {
    let prop = resolve(prop, defs);
    let description = readable(prop["description"].as_str().unwrap_or_default());
    let choices = choices(&prop, defs);
    let types = types(&prop, defs);
    let kind = if !choices.is_empty() {
        FieldKind::Choice
    } else if types.iter().any(|t| t == "number") {
        FieldKind::Number
    } else if types.iter().any(|t| t == "integer") {
        FieldKind::Integer
    } else if types.iter().any(|t| t == "boolean") {
        FieldKind::Boolean
    } else if types.iter().any(|t| t == "string") {
        FieldKind::Text
    } else if is_point(&prop) {
        FieldKind::Point
    } else {
        FieldKind::Complex
    };
    let num = |k: &str| prop.get(k).and_then(Value::as_f64);
    let exclusive = num("exclusiveMinimum");
    Field {
        name: name.to_owned(),
        editable: kind != FieldKind::Complex,
        kind,
        value: value.cloned().unwrap_or(Value::Null),
        description,
        minimum: num("minimum").or(exclusive),
        maximum: num("maximum"),
        exclusive_minimum: exclusive.is_some(),
        choices,
        note: None,
    }
}

/// Suit une référence `#/$defs/...` ; un `anyOf` [X, null] devient X avec la description
/// d'origine.
fn resolve(prop: &Value, defs: &Value) -> Value {
    let deref = |v: &Value| -> Value {
        match v["$ref"].as_str().and_then(|r| r.strip_prefix("#/$defs/")) {
            Some(name) => defs[name].clone(),
            None => v.clone(),
        }
    };
    let mut p = deref(prop);
    if let Some(alts) = p["anyOf"].as_array().cloned() {
        let non_null: Vec<&Value> = alts.iter().filter(|a| a["type"] != "null").collect();
        if non_null.len() == 1 {
            let mut inner = deref(non_null[0]);
            if let (Some(obj), Some(d)) = (inner.as_object_mut(), prop.get("description")) {
                obj.entry("description").or_insert(d.clone());
            }
            p = inner;
        }
    }
    p
}

/// Types JSON d'une propriété (`type` simple ou liste).
fn types(prop: &Value, _defs: &Value) -> Vec<String> {
    match &prop["type"] {
        Value::String(t) => vec![t.clone()],
        Value::Array(ts) => ts
            .iter()
            .filter_map(Value::as_str)
            .filter(|t| *t != "null")
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

fn is_point(prop: &Value) -> bool {
    types(prop, &Value::Null).iter().any(|t| t == "array")
        && prop["minItems"] == 2
        && prop["maxItems"] == 2
        && types(&prop["items"], &Value::Null)
            .iter()
            .any(|t| t == "number")
}

/// Valeurs proposées d'un texte que la commande contrôle elle-même, avec son propre refus.
const CHOICES: &str = "x-plancraft-choices";

/// Liste fermée : `enum`, valeurs proposées, ou `oneOf`/`anyOf` de constantes.
fn choices(prop: &Value, defs: &Value) -> Vec<Choice> {
    if let Some(values) = prop["enum"].as_array().or(prop[CHOICES].as_array()) {
        return values
            .iter()
            .filter(|v| !v.is_null())
            .map(|v| Choice {
                value: v.clone(),
                description: String::new(),
            })
            .collect();
    }
    let alts = prop["oneOf"]
        .as_array()
        .or_else(|| prop["anyOf"].as_array());
    let Some(alts) = alts else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for alt in alts {
        let alt = resolve(alt, defs);
        if let Some(c) = alt.get("const") {
            out.push(Choice {
                value: c.clone(),
                description: alt["description"].as_str().unwrap_or_default().to_owned(),
            });
        } else if let Some(values) = alt["enum"].as_array() {
            out.extend(values.iter().filter(|v| !v.is_null()).map(|v| Choice {
                value: v.clone(),
                description: String::new(),
            }));
        } else if alt["type"] != "null" {
            // Alternative non constante : pas une liste fermée.
            return Vec::new();
        }
    }
    out
}

/// Champ qui désigne un niveau : liste des niveaux du projet par leur nom, pas un identifiant à
/// saisir. `own` : niveau de l'objet ; un escalier n'arrive qu'à un niveau plus haut.
pub fn name_levels(fields: &mut [Field], levels: &[Level], own: &Value) {
    let floor = levels
        .iter()
        .find(|l| l.id.to_string() == own.as_str().unwrap_or_default())
        .map(|l| l.elevation);
    for f in fields
        .iter_mut()
        .filter(|f| f.kind == FieldKind::Text && f.name.ends_with("level_id"))
    {
        f.kind = FieldKind::Choice;
        f.choices = levels
            .iter()
            .filter(|l| f.name != "to_level_id" || floor.is_none_or(|z| l.elevation > z))
            .map(|l| Choice {
                value: l.id.to_string().into(),
                description: l.name.clone(),
            })
            .collect();
    }
}

/// Champ qui désigne un type de plancher : liste des types du projet par leur nom.
pub fn name_floor_types(fields: &mut [Field], types: &[FloorType], lang: &str) {
    for f in fields.iter_mut().filter(|f| f.name == "floortype_id") {
        f.kind = FieldKind::Choice;
        f.choices = types
            .iter()
            .map(|t| Choice {
                value: t.id.to_string().into(),
                description: match &t.name_key {
                    Some(k) => plancraft_commands::i18n::translate(lang, k, &Map::new()),
                    None => t.name.clone(),
                },
            })
            .collect();
    }
}

/// Hauteur d'une lucarne pendante : dit si elle suit la fenêtre, et comment passer de l'un à l'autre.
pub fn note_dormer_height(fields: &mut [Field], object: &Value) {
    let own = ["oculus", "vent"].contains(&object["kind"].as_str().unwrap_or_default());
    if object["placement"] != "hanging" || own {
        return;
    }
    let note = match object["height_follows_bay"] == true {
        true => "inspector-note-dormer-height-auto",
        false => "inspector-note-dormer-height-set",
    };
    for f in fields.iter_mut().filter(|f| f.name == "height_mm") {
        f.note = Some(note);
    }
}

/// Champs dont `null` efface la valeur. Partout ailleurs `null` veut dire « inchangé » : un
/// champ vidé part tel quel, la commande l'efface ou dit pourquoi elle le refuse.
const CLEARED_BY_NULL: &[(&str, &str)] = &[
    ("defect.update", "wall_id"),
    ("dimension.update", "override_text"),
    ("kitchen.appliance.update", "power_w"),
];

/// Le champ se règle dans l'inspecteur : la place d'un meuble de cuisine le long du mur demande
/// trois champs à la fois, et les meubles d'un plan de travail se choisissent dans la vue.
pub fn settable(command: &str, field: &str, object: &Value) -> bool {
    match (command, field) {
        ("kitchen.cabinet.update", "wall_id" | "side" | "offset") => false,
        // Adossé, le meuble prend l'orientation du mur.
        ("kitchen.cabinet.update", "rotation_deg") => object["wall"].is_null(),
        ("kitchen.worktop.update", "cabinet_ids") => false,
        // Dans sa section, avec ce que le choix change au contrôle thermique (#696).
        ("wall.update", "contact") => false,
        _ => true,
    }
}

/// Entrée de `*.update` pour une nouvelle valeur d'un champ.
pub fn update_input(doc: &str, form: &Form, field: &str, value: Value) -> Value {
    let emptied = value.as_str().is_some_and(|s| s.trim().is_empty());
    let value = match emptied && CLEARED_BY_NULL.contains(&(form.command.as_str(), field)) {
        true => Value::Null,
        false => value,
    };
    let mut input = Map::new();
    input.insert("doc".into(), doc.into());
    input.insert(form.id_field.clone(), form.object_id.clone().into());
    input.insert(field.to_owned(), value);
    Value::Object(input)
}

/// Champ modifié : de l'objet, ou d'une section (`<section>/<champ>`).
pub fn field_of<'a>(form: &'a Form, field: &str) -> Option<&'a Field> {
    let (fields, name) = field
        .rsplit_once('/')
        .and_then(|(id, name)| {
            let s = form.sections.iter().find(|s| s.id == id)?;
            Some((&s.fields, name))
        })
        .unwrap_or((&form.fields, field));
    fields.iter().find(|f| f.name == name)
}

/// Commande et entrée pour une nouvelle valeur de `field` : une propriété de `*.update`, un
/// sous-champ `objet.propriété`, ou `<section>/<champ>` d'une section.
pub fn property_input(doc: &str, form: &Form, field: &str, value: Value) -> (String, Value) {
    if let Some((id, name)) = field.rsplit_once('/') {
        if let Some(s) = form.sections.iter().find(|s| s.id == id) {
            let mut input = s.input.clone();
            // Un isolant de faux plafond vidé : plus d'isolant (`null` le laisserait inchangé).
            let none = s.command == "dropceiling.update" && name == "insulation";
            let value = if none && value.is_null() {
                0.into()
            } else {
                value
            };
            input.insert("doc".into(), doc.into());
            input.insert(name.to_owned(), value);
            return (s.command.clone(), Value::Object(input));
        }
    }
    if let Some((object, name)) = field.split_once('.') {
        let mut inner = Map::new();
        inner.insert(name.to_owned(), value);
        let input = update_input(doc, form, object, Value::Object(inner));
        return (form.command.clone(), input);
    }
    (form.command.clone(), update_input(doc, form, field, value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions_sans_renvoi_interne() {
        assert_eq!(
            readable(
                "Façade : les quatre façades (REQ-02), selon les axes (en mm). Vrai (S24.9/REQ-01)"
            ),
            "Façade : les quatre façades, selon les axes (en mm). Vrai"
        );
        assert_eq!(readable("Largeur (en mm"), "Largeur (en mm");
    }
}
