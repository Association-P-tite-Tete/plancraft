//! Tables des schémas IFC utiles au contrôle IDS (S12.12) : hiérarchie des entités, ordre et
//! nature des attributs, base des types définis, valeurs des énumérations. Les tables sont
//! extraites des schémas EXPRESS publiés par buildingSMART (`scripts/ifc/make_schema_tables.py`).

use std::collections::HashMap;
use std::sync::OnceLock;

/// Nature d'une valeur d'attribut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Str,
    Real,
    Int,
    Bool,
    Logical,
    Enum,
    /// Entité ou choix (`SELECT`).
    Node,
    List,
}

impl Kind {
    fn parse(c: &str) -> Kind {
        match c {
            "s" => Kind::Str,
            "r" => Kind::Real,
            "i" => Kind::Int,
            "b" => Kind::Bool,
            "l" => Kind::Logical,
            "e" => Kind::Enum,
            "a" => Kind::List,
            _ => Kind::Node,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Attr {
    pub name: String,
    pub kind: Kind,
    pub optional: bool,
}

#[derive(Debug, Clone)]
pub struct EntityDecl {
    pub parent: Option<String>,
    pub is_abstract: bool,
    /// Attributs hérités compris, dans l'ordre STEP.
    pub attrs: Vec<Attr>,
}

#[derive(Debug, Default)]
pub struct Schema {
    pub entities: HashMap<String, EntityDecl>,
    /// Types définis : nature de base.
    pub types: HashMap<String, Kind>,
    pub enums: HashMap<String, Vec<String>>,
}

impl Schema {
    fn load(text: &str) -> Schema {
        let mut s = Schema::default();
        for line in text.lines() {
            let mut it = line.split(' ');
            match it.next() {
                Some("E") => {
                    let name = it.next().unwrap_or_default().to_string();
                    let parent = it.next().filter(|p| *p != "-").map(str::to_string);
                    let is_abstract = it.next() == Some("1");
                    let attrs = it
                        .filter(|a| !a.is_empty())
                        .filter_map(|a| {
                            let (n, k) = a.split_once(':')?;
                            let optional = k.ends_with('?');
                            Some(Attr {
                                name: n.to_string(),
                                kind: Kind::parse(k.trim_end_matches('?')),
                                optional,
                            })
                        })
                        .collect();
                    s.entities.insert(
                        name,
                        EntityDecl {
                            parent,
                            is_abstract,
                            attrs,
                        },
                    );
                }
                Some("T") => {
                    let name = it.next().unwrap_or_default().to_string();
                    let k = Kind::parse(it.next().unwrap_or("n"));
                    s.types.insert(name, k);
                }
                Some("N") => {
                    let name = it.next().unwrap_or_default().to_string();
                    let v = it
                        .next()
                        .unwrap_or_default()
                        .split(',')
                        .map(str::to_string)
                        .collect();
                    s.enums.insert(name, v);
                }
                _ => {}
            }
        }
        s
    }

    /// Indice de l'attribut `name` de l'entité `entity`.
    pub fn attr_index(&self, entity: &str, name: &str) -> Option<usize> {
        self.entities
            .get(entity)?
            .attrs
            .iter()
            .position(|a| a.name == name)
    }

    /// `entity` est `ancestor` ou en hérite.
    pub fn is_a(&self, entity: &str, ancestor: &str) -> bool {
        let mut cur = Some(entity.to_string());
        while let Some(c) = cur {
            if c == ancestor {
                return true;
            }
            cur = self.entities.get(&c).and_then(|d| d.parent.clone());
        }
        false
    }
}

/// Schéma par nom déclaré (`IFC2X3`, `IFC4`, `IFC4X3_ADD2`) ; IFC4X3 et ses révisions se lisent
/// avec la table IFC4X3_ADD2.
pub fn schema(name: &str) -> Option<&'static Schema> {
    static IFC2X3: OnceLock<Schema> = OnceLock::new();
    static IFC4: OnceLock<Schema> = OnceLock::new();
    static IFC4X3: OnceLock<Schema> = OnceLock::new();
    let n = name.to_ascii_uppercase();
    if n == "IFC2X3" {
        Some(IFC2X3.get_or_init(|| Schema::load(include_str!("../../data/ifc_schema/IFC2X3.txt"))))
    } else if n == "IFC4" {
        Some(IFC4.get_or_init(|| Schema::load(include_str!("../../data/ifc_schema/IFC4.txt"))))
    } else if n.starts_with("IFC4X3") {
        Some(
            IFC4X3.get_or_init(|| {
                Schema::load(include_str!("../../data/ifc_schema/IFC4X3_ADD2.txt"))
            }),
        )
    } else {
        None
    }
}

/// Nom de schéma normalisé pour comparer avec `ifcVersion` d'une spécification IDS.
pub fn version_of(declared: &str) -> &'static str {
    let n = declared.to_ascii_uppercase();
    if n == "IFC2X3" {
        "IFC2X3"
    } else if n.starts_with("IFC4X3") {
        "IFC4X3_ADD2"
    } else if n.starts_with("IFC4") {
        "IFC4"
    } else {
        ""
    }
}
