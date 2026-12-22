//! Contrôle d'un fichier IFC par un fichier IDS 1.0 (S12.12) : lecture de l'IDS
//! (buildingSMART, schéma XSD public), puis évaluation des six facettes sur le fichier IFC lu par
//! le lecteur STEP de l'import (S12.3).

pub mod check;
pub mod schema;
mod value;

use quick_xml::events::Event;
use quick_xml::XmlVersion;

pub use check::{check, Failure, Report, SpecReport};
pub use value::{Restriction, Value};

/// Erreur de lecture d'un IDS : `invalid_ids` avec la cause.
#[derive(Debug, Clone, PartialEq)]
pub struct IdsError(pub String);

impl std::fmt::Display for IdsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid_ids: {}", self.0)
    }
}

/// Exigence d'une facette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cardinality {
    Required,
    Optional,
    Prohibited,
}

/// Entité (et type prédéfini) attendue.
#[derive(Debug, Clone)]
pub struct EntityFacet {
    pub name: Value,
    pub predefined_type: Option<Value>,
}

#[derive(Debug, Clone)]
pub enum Facet {
    Entity(EntityFacet),
    Attribute {
        name: Value,
        value: Option<Value>,
    },
    Classification {
        value: Option<Value>,
        system: Option<Value>,
    },
    Property {
        property_set: Value,
        base_name: Value,
        data_type: Option<String>,
        value: Option<Value>,
    },
    Material {
        value: Option<Value>,
    },
    PartOf {
        entity: EntityFacet,
        relation: Option<String>,
    },
}

impl Facet {
    /// Nom court de la facette, celui du rapport.
    pub fn kind(&self) -> &'static str {
        match self {
            Facet::Entity(_) => "entity",
            Facet::Attribute { .. } => "attribute",
            Facet::Classification { .. } => "classification",
            Facet::Property { .. } => "property",
            Facet::Material { .. } => "material",
            Facet::PartOf { .. } => "partOf",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Specification {
    pub name: String,
    pub ifc_versions: Vec<String>,
    pub min_occurs: u32,
    /// `None` = illimité.
    pub max_occurs: Option<u32>,
    pub applicability: Vec<Facet>,
    pub requirements: Vec<(Facet, Cardinality)>,
}

#[derive(Debug, Clone)]
pub struct Ids {
    pub title: String,
    pub specifications: Vec<Specification>,
}

#[derive(Debug, Default, Clone)]
struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    text: String,
    children: Vec<Node>,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or_default().to_owned()
}

fn bad(e: impl std::fmt::Display) -> IdsError {
    IdsError(e.to_string())
}

fn parse_xml(bytes: &[u8]) -> Result<Node, IdsError> {
    let mut r = quick_xml::Reader::from_reader(bytes);
    let mut stack: Vec<Node> = vec![Node::default()];
    let mut buf = Vec::new();
    let open = |e: &quick_xml::events::BytesStart| -> Result<Node, IdsError> {
        let mut n = Node {
            name: local(e.name().as_ref()),
            ..Node::default()
        };
        for a in e.attributes() {
            let a = a.map_err(bad)?;
            let v = a.normalized_value(XmlVersion::Implicit1_0).map_err(bad)?;
            n.attrs.push((local(a.key.as_ref()), v.into_owned()));
        }
        Ok(n)
    };
    loop {
        match r.read_event_into(&mut buf).map_err(bad)? {
            Event::Start(e) => stack.push(open(&e)?),
            Event::Empty(e) => {
                let n = open(&e)?;
                stack.last_mut().unwrap().children.push(n);
            }
            Event::End(_) => {
                let n = stack.pop().unwrap();
                match stack.last_mut() {
                    Some(p) => p.children.push(n),
                    None => return Err(bad("end")),
                }
            }
            Event::Text(t) => {
                let s = t.xml_content(XmlVersion::Implicit1_0);
                stack.last_mut().unwrap().text.push_str(&s);
            }
            Event::CData(t) => {
                stack.last_mut().unwrap().text.push_str(t.as_ref());
            }
            Event::GeneralRef(e) => {
                let t = if let Some(c) = e.resolve_char_ref().map_err(bad)? {
                    c.to_string()
                } else {
                    match e.as_ref() {
                        "amp" => "&".into(),
                        "lt" => "<".into(),
                        "gt" => ">".into(),
                        "quot" => "\"".into(),
                        "apos" => "'".into(),
                        other => return Err(bad(format!("entity:{other}"))),
                    }
                };
                stack.last_mut().unwrap().text.push_str(&t);
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    let mut root = stack.pop().unwrap();
    if !stack.is_empty() || root.children.len() != 1 {
        return Err(bad("structure"));
    }
    Ok(root.children.remove(0))
}

/// Lit un fichier IDS 1.0 et contrôle sa structure (éléments, attributs et valeurs permis par
/// le schéma XSD).
pub fn read(bytes: &[u8]) -> Result<Ids, IdsError> {
    let root = parse_xml(bytes)?;
    if root.name != "ids" {
        return Err(bad("root"));
    }
    let info = root.child("info").ok_or_else(|| bad("info"))?;
    let title = info
        .child("title")
        .map(|t| t.text.trim().to_string())
        .ok_or_else(|| bad("title"))?;
    let specs = root
        .child("specifications")
        .ok_or_else(|| bad("specifications"))?;
    let mut specifications = Vec::new();
    for s in &specs.children {
        if s.name != "specification" {
            return Err(bad(format!("element:{}", s.name)));
        }
        specifications.push(read_spec(s)?);
    }
    if specifications.is_empty() {
        return Err(bad("no_specification"));
    }
    Ok(Ids {
        title,
        specifications,
    })
}

const VERSIONS: [&str; 3] = ["IFC2X3", "IFC4", "IFC4X3_ADD2"];

fn read_spec(s: &Node) -> Result<Specification, IdsError> {
    let name = s.attr("name").ok_or_else(|| bad("specification_name"))?;
    let ifc_versions: Vec<String> = s
        .attr("ifcVersion")
        .ok_or_else(|| bad("ifcVersion"))?
        .split_whitespace()
        .map(str::to_string)
        .collect();
    if ifc_versions.is_empty() || ifc_versions.iter().any(|v| !VERSIONS.contains(&v.as_str())) {
        return Err(bad("ifcVersion"));
    }
    let app = s
        .child("applicability")
        .ok_or_else(|| bad("applicability"))?;
    let min_occurs = match app.attr("minOccurs") {
        None => 1,
        Some(v) => v.trim().parse().map_err(|_| bad("minOccurs"))?,
    };
    let max_occurs = match app.attr("maxOccurs") {
        None => Some(1),
        Some("unbounded") => None,
        Some(v) => Some(v.trim().parse().map_err(|_| bad("maxOccurs"))?),
    };
    let mut applicability = Vec::new();
    for f in &app.children {
        applicability.push(read_facet(f, &ifc_versions)?);
    }
    if applicability.is_empty() {
        return Err(bad("empty_applicability"));
    }
    let mut requirements = Vec::new();
    if let Some(req) = s.child("requirements") {
        for f in &req.children {
            let card = match f.attr("cardinality") {
                None | Some("required") => Cardinality::Required,
                Some("optional") => Cardinality::Optional,
                Some("prohibited") => Cardinality::Prohibited,
                Some(other) => return Err(bad(format!("cardinality:{other}"))),
            };
            if card == Cardinality::Optional && (f.name == "entity" || f.name == "partOf") {
                return Err(bad("entity_cardinality"));
            }
            requirements.push((read_facet(f, &ifc_versions)?, card));
        }
    }
    if max_occurs == Some(0) && !requirements.is_empty() {
        return Err(bad("prohibited_with_requirements"));
    }
    Ok(Specification {
        name: name.to_string(),
        ifc_versions,
        min_occurs,
        max_occurs,
        applicability,
        requirements,
    })
}

fn value_of(n: &Node, name: &str) -> Result<Option<Value>, IdsError> {
    match n.child(name) {
        None => Ok(None),
        Some(v) => Value::read(v).map(Some),
    }
}

fn read_entity(n: &Node, versions: &[String]) -> Result<EntityFacet, IdsError> {
    let name = value_of(n, "name")?.ok_or_else(|| bad("entity_name"))?;
    // Un nom simple doit exister dans chaque version visée, en majuscules.
    if let Value::Simple(s) = &name {
        if s != &s.to_ascii_uppercase() {
            return Err(bad(format!("entity {s}")));
        }
        for v in versions {
            // En IFC2X3, une classe IFC4 se retrouve par son type (table de correspondance).
            let known = schema::schema(v)
                .map(|sc| {
                    sc.entities.contains_key(s)
                        || (v == "IFC2X3" && sc.entities.contains_key(&format!("{s}TYPE")))
                })
                .unwrap_or(false);
            if !known {
                return Err(bad(format!("entity_unknown:{s}:{v}")));
            }
        }
    }
    Ok(EntityFacet {
        name,
        predefined_type: value_of(n, "predefinedType")?,
    })
}

fn read_facet(f: &Node, versions: &[String]) -> Result<Facet, IdsError> {
    Ok(match f.name.as_str() {
        "entity" => Facet::Entity(read_entity(f, versions)?),
        "attribute" => {
            let name = value_of(f, "name")?.ok_or_else(|| bad("attribute_name"))?;
            if let Value::Simple(s) = &name {
                let known = versions.iter().any(|v| {
                    schema::schema(v)
                        .map(|sc| {
                            sc.entities
                                .values()
                                .any(|e| e.attrs.iter().any(|a| &a.name == s))
                        })
                        .unwrap_or(false)
                });
                if !known {
                    return Err(bad(format!("attribute:{s}")));
                }
            }
            Facet::Attribute {
                name,
                value: value_of(f, "value")?,
            }
        }
        "classification" => Facet::Classification {
            value: value_of(f, "value")?,
            system: value_of(f, "system")?,
        },
        "property" => {
            let data_type = f.attr("dataType").map(|d| d.trim().to_ascii_uppercase());
            if let Some(d) = &data_type {
                let known = versions.iter().all(|v| {
                    schema::schema(v)
                        .map(|sc| sc.types.contains_key(d) || sc.enums.contains_key(d))
                        .unwrap_or(false)
                });
                if !known {
                    return Err(bad(format!("data_type:{d}")));
                }
            }
            let value = value_of(f, "value")?;
            if let (Some(d), Some(v)) = (&data_type, &value) {
                v.check_against(d, versions)?;
            }
            Facet::Property {
                property_set: value_of(f, "propertySet")?.ok_or_else(|| bad("propertySet"))?,
                base_name: value_of(f, "baseName")?.ok_or_else(|| bad("baseName"))?,
                data_type,
                value,
            }
        }
        "material" => Facet::Material {
            value: value_of(f, "value")?,
        },
        "partOf" => {
            let relation = f.attr("relation").map(|r| r.trim().to_string());
            if let Some(r) = &relation {
                const RELS: [&str; 5] = [
                    "IFCRELAGGREGATES",
                    "IFCRELASSIGNSTOGROUP",
                    "IFCRELCONTAINEDINSPATIALSTRUCTURE",
                    "IFCRELNESTS",
                    "IFCRELVOIDSELEMENT IFCRELFILLSELEMENT",
                ];
                if !RELS.contains(&r.as_str()) {
                    return Err(bad(format!("relation:{r}")));
                }
            }
            let e = f.child("entity").ok_or_else(|| bad("partof_entity"))?;
            Facet::PartOf {
                entity: read_entity(e, versions)?,
                relation,
            }
        }
        other => return Err(bad(format!("facet:{other}"))),
    })
}
