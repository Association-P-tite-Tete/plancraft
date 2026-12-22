//! Évaluation d'un IDS sur un fichier IFC lu (S12.12) : applicabilité, puis exigences par objet.

use std::collections::{BTreeMap, HashMap};

use schemars::JsonSchema;
use serde::Serialize;

use super::schema::{self, Kind, Schema};
use super::value::Ifc;
use super::{Cardinality, EntityFacet, Facet, Ids, Specification, Value};
use crate::ifc::parse::{Entity, File, P};

/// Objet non conforme : facette en défaut, attendu et trouvé.
#[derive(Debug, Clone, Serialize, JsonSchema, PartialEq)]
pub struct Failure {
    /// GlobalId de l'objet (`#n` pour une entité sans GlobalId), vide si la spécification échoue
    /// faute d'objet concerné.
    pub guid: String,
    /// Classe IFC de l'objet.
    pub entity: String,
    /// Facette en défaut : `entity`, `attribute`, `classification`, `property`, `material`,
    /// `partOf` ou `applicability`.
    pub facet: String,
    pub expected: String,
    pub found: String,
}

/// Résultat d'une spécification.
#[derive(Debug, Clone, Serialize, JsonSchema, PartialEq)]
pub struct SpecReport {
    pub name: String,
    pub passed: bool,
    /// La version IFC du fichier n'est pas visée par la spécification (contrôlée quand même).
    pub other_version: bool,
    /// Nombre d'objets concernés (applicabilité).
    pub applicable: usize,
    /// GlobalId des objets conformes.
    pub conforming: Vec<String>,
    pub failed: Vec<Failure>,
}

/// Rapport complet.
#[derive(Debug, Clone, Serialize, JsonSchema, PartialEq)]
pub struct Report {
    pub ifc_schema: String,
    pub passed: bool,
    pub specifications: Vec<SpecReport>,
}

/// Résultat d'une facette : la chose existe-t-elle, et respecte-t-elle la contrainte ?
struct Outcome {
    exists: bool,
    ok: bool,
    found: String,
}

struct Prop {
    pset: String,
    name: String,
    /// Valeurs (type IFC, valeur en unités de l'IDS). Vide : nulle ou non prise en charge.
    values: Vec<(String, Ifc)>,
}

struct Model<'a> {
    f: &'a File,
    s: &'static Schema,
    version: &'static str,
    type_of: HashMap<u32, u32>,
    psets: HashMap<u32, Vec<u32>>,
    materials: HashMap<u32, Vec<u32>>,
    classes: HashMap<u32, Vec<u32>>,
    aggregates: HashMap<u32, u32>,
    nests: HashMap<u32, u32>,
    contained: HashMap<u32, u32>,
    groups: HashMap<u32, Vec<u32>>,
    voids: HashMap<u32, u32>,
    fills: HashMap<u32, u32>,
    material_props: HashMap<u32, Vec<u32>>,
    units: HashMap<String, f64>,
}

static NULL: P = P::Null;

impl<'a> Model<'a> {
    fn attr<'e>(&self, e: &'e Entity, name: &str) -> &'e P {
        match self.s.attr_index(&e.name, name) {
            Some(i) => e.arg(i),
            None => &NULL,
        }
    }

    fn str_attr(&self, e: &Entity, name: &str) -> Option<String> {
        self.attr(e, name)
            .as_str()
            .or_else(|| self.attr(e, name).as_enum())
            .map(str::to_string)
    }

    fn is_a(&self, e: &Entity, ancestor: &str) -> bool {
        self.s.is_a(&e.name, ancestor)
    }

    fn new(f: &'a File, s: &'static Schema, version: &'static str) -> Model<'a> {
        let mut m = Model {
            f,
            s,
            version,
            type_of: HashMap::new(),
            psets: HashMap::new(),
            materials: HashMap::new(),
            classes: HashMap::new(),
            aggregates: HashMap::new(),
            nests: HashMap::new(),
            contained: HashMap::new(),
            groups: HashMap::new(),
            voids: HashMap::new(),
            fills: HashMap::new(),
            material_props: HashMap::new(),
            units: HashMap::new(),
        };
        let mut ids: Vec<&u32> = f.entities.keys().collect();
        ids.sort();
        for id in ids {
            let e = &f.entities[id];
            let refs = |m: &Model, n: &str| m.attr(e, n).refs();
            let one = |m: &Model, n: &str| m.attr(e, n).as_ref();
            match e.name.as_str() {
                "IFCRELDEFINESBYTYPE" => {
                    if let Some(t) = one(&m, "RelatingType") {
                        for o in refs(&m, "RelatedObjects") {
                            m.type_of.insert(o, t);
                        }
                    }
                }
                "IFCRELDEFINESBYPROPERTIES" => {
                    let p = m.attr(e, "RelatingPropertyDefinition");
                    let defs: Vec<u32> = match p {
                        P::Ref(r) => {
                            // IFC4 : jeu de définitions `IfcPropertySetDefinitionSet`.
                            vec![*r]
                        }
                        P::List(_) => p.refs(),
                        P::Typed(_, inner) => inner.refs(),
                        _ => vec![],
                    };
                    for o in refs(&m, "RelatedObjects") {
                        m.psets.entry(o).or_default().extend(defs.iter().copied());
                    }
                }
                "IFCRELASSOCIATESMATERIAL" => {
                    if let Some(mat) = one(&m, "RelatingMaterial") {
                        for o in refs(&m, "RelatedObjects") {
                            m.materials.entry(o).or_default().push(mat);
                        }
                    }
                }
                "IFCRELASSOCIATESCLASSIFICATION" => {
                    if let Some(c) = one(&m, "RelatingClassification") {
                        for o in refs(&m, "RelatedObjects") {
                            m.classes.entry(o).or_default().push(c);
                        }
                    }
                }
                "IFCEXTERNALREFERENCERELATIONSHIP" => {
                    if let Some(c) = one(&m, "RelatingReference") {
                        for o in refs(&m, "RelatedResourceObjects") {
                            m.classes.entry(o).or_default().push(c);
                        }
                    }
                }
                "IFCRELAGGREGATES" | "IFCRELNESTS" => {
                    if let Some(w) = one(&m, "RelatingObject") {
                        let parts = refs(&m, "RelatedObjects");
                        let map = if e.name == "IFCRELNESTS" {
                            &mut m.nests
                        } else {
                            &mut m.aggregates
                        };
                        for o in parts {
                            map.insert(o, w);
                        }
                    }
                }
                "IFCRELCONTAINEDINSPATIALSTRUCTURE" => {
                    if let Some(w) = one(&m, "RelatingStructure") {
                        for o in refs(&m, "RelatedElements") {
                            m.contained.insert(o, w);
                        }
                    }
                }
                "IFCRELASSIGNSTOGROUP" | "IFCRELASSIGNSTOGROUPBYFACTOR" => {
                    if let Some(g) = one(&m, "RelatingGroup") {
                        for o in refs(&m, "RelatedObjects") {
                            m.groups.entry(o).or_default().push(g);
                        }
                    }
                }
                "IFCRELVOIDSELEMENT" => {
                    if let (Some(w), Some(o)) = (
                        one(&m, "RelatingBuildingElement"),
                        one(&m, "RelatedOpeningElement"),
                    ) {
                        m.voids.insert(o, w);
                    }
                }
                "IFCRELFILLSELEMENT" => {
                    if let (Some(o), Some(el)) = (
                        one(&m, "RelatingOpeningElement"),
                        one(&m, "RelatedBuildingElement"),
                    ) {
                        m.fills.insert(el, o);
                    }
                }
                "IFCMATERIALPROPERTIES" | "IFCEXTENDEDMATERIALPROPERTIES" => {
                    if let Some(mat) = one(&m, "Material") {
                        m.material_props.entry(mat).or_default().push(*id);
                    }
                }
                _ => {}
            }
        }
        m.units = m.read_units();
        m
    }

    fn read_units(&self) -> HashMap<String, f64> {
        let mut out = HashMap::new();
        for e in self.f.entities.values() {
            if !self.is_a(e, "IFCCONTEXT") && e.name != "IFCPROJECT" {
                continue;
            }
            let Some(ua) = self.attr(e, "UnitsInContext").as_ref() else {
                continue;
            };
            let Some(ua) = self.f.get(ua) else { continue };
            for u in self.attr(ua, "Units").refs() {
                let Some(ue) = self.f.get(u) else { continue };
                if let (Some(t), Some(k)) =
                    (self.attr(ue, "UnitType").as_enum(), self.unit_factor(u, 0))
                {
                    out.insert(t.to_string(), k);
                }
            }
        }
        out
    }

    /// Facteur vers l'unité SI de base.
    fn unit_factor(&self, id: u32, depth: usize) -> Option<f64> {
        if depth > 8 {
            return None;
        }
        let e = self.f.get(id)?;
        if e.name == "IFCSIUNIT" {
            let prefix = match self.attr(e, "Prefix").as_enum() {
                None => 1.0,
                Some(p) => match p {
                    "EXA" => 1e18,
                    "PETA" => 1e15,
                    "TERA" => 1e12,
                    "GIGA" => 1e9,
                    "MEGA" => 1e6,
                    "KILO" => 1e3,
                    "HECTO" => 1e2,
                    "DECA" => 1e1,
                    "DECI" => 1e-1,
                    "CENTI" => 1e-2,
                    "MILLI" => 1e-3,
                    "MICRO" => 1e-6,
                    "NANO" => 1e-9,
                    "PICO" => 1e-12,
                    "FEMTO" => 1e-15,
                    "ATTO" => 1e-18,
                    _ => 1.0,
                },
            };
            let name = self.attr(e, "Name").as_enum().unwrap_or("");
            let k = match name {
                "SQUARE_METRE" => prefix * prefix,
                "CUBIC_METRE" => prefix * prefix * prefix,
                // L'unité SI de masse est le kilogramme.
                "GRAM" => prefix * 1e-3,
                _ => prefix,
            };
            return Some(k);
        }
        if self.is_a(e, "IFCCONVERSIONBASEDUNIT") {
            let mwu = self.f.get(self.attr(e, "ConversionFactor").as_ref()?)?;
            let v = self.attr(mwu, "ValueComponent").as_f64()?;
            let k = self.unit_factor(self.attr(mwu, "UnitComponent").as_ref()?, depth + 1)?;
            return Some(v * k);
        }
        None
    }

    fn guid(&self, id: u32) -> String {
        self.f
            .get(id)
            .and_then(|e| self.attr(e, "GlobalId").as_str().map(str::to_string))
            .unwrap_or_else(|| format!("#{id}"))
    }

    /// Type prédéfini : celui de l'objet, sinon celui de son type, `USERDEFINED` remplacé par le
    /// nom libre.
    fn predefined_type(&self, id: u32) -> Vec<String> {
        let Some(e) = self.f.get(id) else {
            return vec![];
        };
        let is_type = self.is_a(e, "IFCTYPEOBJECT");
        match self.attr(e, "PredefinedType").as_enum() {
            Some("USERDEFINED") => {
                let names: &[&str] = if is_type {
                    &["ElementType", "ProcessType", "ResourceType"]
                } else {
                    &["ObjectType"]
                };
                let mut v: Vec<String> = names
                    .iter()
                    .filter_map(|n| self.attr(e, n).as_str().map(str::to_string))
                    .filter(|s| !s.is_empty())
                    .collect();
                v.push("USERDEFINED".into());
                v
            }
            Some(p) if p != "NOTDEFINED" => vec![p.to_string()],
            _ => {
                if is_type {
                    vec![]
                } else {
                    match self.type_of.get(&id) {
                        Some(t) => self.predefined_type(*t),
                        None => vec![],
                    }
                }
            }
        }
    }

    /// Classe de l'objet, et en IFC2X3 la classe IFC4 déduite de son type (table de
    /// correspondance : occurrence générique + type spécifique).
    fn class_names(&self, id: u32, e: &Entity) -> Vec<String> {
        let mut v = vec![e.name.clone()];
        if self.version == "IFC2X3" {
            if let Some(t) = self.type_of.get(&id).and_then(|t| self.f.get(*t)) {
                if let Some(base) = t.name.strip_suffix("TYPE") {
                    if !self.s.entities.contains_key(base) {
                        v.push(base.to_string());
                    }
                }
            }
        }
        v
    }

    fn entity_matches(&self, id: u32, f: &EntityFacet) -> Outcome {
        let Some(e) = self.f.get(id) else {
            return Outcome {
                exists: false,
                ok: false,
                found: String::new(),
            };
        };
        let names = self.class_names(id, e);
        let name_ok = names.iter().any(|n| match &f.name {
            Value::Simple(s) => s.eq_ignore_ascii_case(n),
            v => v.matches_str(n),
        });
        let mut found = e.name.clone();
        let mut ok = name_ok;
        if let (true, Some(pt)) = (ok, &f.predefined_type) {
            let p = self.predefined_type(id);
            found = format!("{} {}", e.name, p.join("/"));
            ok = p.iter().any(|p| pt.matches_str(p));
        }
        Outcome {
            exists: name_ok,
            ok,
            found,
        }
    }

    /// Valeur d'attribut : `None` = absente ; `Some(None)` = présente mais non comparable ou vide
    /// (texte vide, logique inconnue : présente, jamais conforme).
    fn attr_value(&self, p: &P, kind: Kind) -> Option<Option<Ifc>> {
        match p {
            P::Null | P::Derived => None,
            P::Ref(_) => Some(None),
            P::List(l) => {
                if l.is_empty() {
                    None
                } else {
                    Some(None)
                }
            }
            P::Typed(t, inner) => {
                let k = self.s.types.get(t).copied().unwrap_or(Kind::Str);
                self.attr_value(inner, k)
            }
            P::Str(s) => {
                if s.is_empty() {
                    Some(Some(Ifc::Empty))
                } else {
                    Some(Some(Ifc::Str(s.clone())))
                }
            }
            P::Enum(v) => match kind {
                Kind::Bool | Kind::Logical => match v.as_str() {
                    "T" => Some(Some(Ifc::Bool(true))),
                    "F" => Some(Some(Ifc::Bool(false))),
                    _ => Some(Some(Ifc::Empty)),
                },
                _ => Some(Some(Ifc::Str(v.clone()))),
            },
            P::Real(x) => Some(Some(Ifc::Num { v: *x, int: false })),
            P::Int(i) => Some(Some(Ifc::Num {
                v: *i as f64,
                int: kind == Kind::Int,
            })),
        }
    }

    fn attribute(&self, id: u32, name: &Value, value: &Option<Value>) -> Outcome {
        let e = &self.f.entities[&id];
        let Some(decl) = self.s.entities.get(&e.name) else {
            return Outcome {
                exists: false,
                ok: false,
                found: "unknown_entity".into(),
            };
        };
        let mut exists = false;
        let mut any_ok = false;
        let mut found = Vec::new();
        let mut matched = 0;
        for (i, a) in decl.attrs.iter().enumerate() {
            if !name.matches_str(&a.name) {
                continue;
            }
            matched += 1;
            match self.attr_value(e.arg(i), a.kind) {
                None => {
                    found.push(format!("{}: absent", a.name));
                }
                Some(v) => {
                    exists = true;
                    let empty = v == Some(Ifc::Empty);
                    if let Some(want) = value {
                        let ok = !empty && v.as_ref().is_some_and(|v| want.matches(v));
                        any_ok |= ok;
                        found.push(format!(
                            "{}: {}",
                            a.name,
                            v.map(|v| v.to_string()).unwrap_or_else(|| "object".into())
                        ));
                    } else {
                        any_ok |= !empty;
                        found.push(format!("{}: present", a.name));
                    }
                }
            }
        }
        if matched == 0 {
            found.push("absent".into());
        }
        Outcome {
            exists,
            ok: any_ok,
            found: found.join("; "),
        }
    }

    /// Valeur typée d'une propriété, ramenée aux unités SI.
    fn prop_value(&self, p: &P, unit: Option<u32>) -> Option<(String, Ifc)> {
        let P::Typed(t, inner) = p else { return None };
        let kind = self.s.types.get(t).copied().unwrap_or(Kind::Str);
        let v = self.attr_value(inner, kind)??;
        let v = match v {
            Ifc::Num { v, int } => {
                let k = unit
                    .and_then(|u| self.unit_factor(u, 0))
                    .or_else(|| unit_type(t).and_then(|u| self.units.get(u).copied()))
                    .unwrap_or(1.0);
                Ifc::Num {
                    v: if int { v } else { v * k },
                    int,
                }
            }
            o => o,
        };
        Some((t.clone(), v))
    }

    fn props_of_set(&self, pset: u32, out: &mut Vec<Prop>) {
        let Some(ps) = self.f.get(pset) else { return };
        let pset_name = self.str_attr(ps, "Name").unwrap_or_default();
        let members: Vec<u32> = match ps.name.as_str() {
            "IFCPROPERTYSET" => self.attr(ps, "HasProperties").refs(),
            "IFCELEMENTQUANTITY" => self.attr(ps, "Quantities").refs(),
            "IFCMATERIALPROPERTIES" => self.attr(ps, "Properties").refs(),
            "IFCEXTENDEDMATERIALPROPERTIES" => self.attr(ps, "ExtendedProperties").refs(),
            _ => {
                // Jeu prédéfini : chaque attribut propre est une propriété.
                if self.is_a(ps, "IFCPROPERTYSETDEFINITION") {
                    let decl = &self.s.entities[&ps.name];
                    for (i, a) in decl.attrs.iter().enumerate().skip(4) {
                        let values = self
                            .attr_value(ps.arg(i), a.kind)
                            .flatten()
                            .map(|v| vec![(String::new(), v)])
                            .unwrap_or_default();
                        out.push(Prop {
                            pset: pset_name.clone(),
                            name: a.name.clone(),
                            values,
                        });
                    }
                }
                return;
            }
        };
        for p in members {
            let Some(pe) = self.f.get(p) else { continue };
            let name = self.str_attr(pe, "Name").unwrap_or_default();
            let unit = self.attr(pe, "Unit").as_ref();
            let mut vals: Vec<&P> = Vec::new();
            match pe.name.as_str() {
                "IFCPROPERTYSINGLEVALUE" => vals.push(self.attr(pe, "NominalValue")),
                "IFCPROPERTYENUMERATEDVALUE" => {
                    vals.extend(self.attr(pe, "EnumerationValues").as_list())
                }
                "IFCPROPERTYBOUNDEDVALUE" => {
                    for n in ["UpperBoundValue", "LowerBoundValue", "SetPointValue"] {
                        vals.push(self.attr(pe, n));
                    }
                }
                "IFCPROPERTYLISTVALUE" => vals.extend(self.attr(pe, "ListValues").as_list()),
                "IFCPROPERTYTABLEVALUE" => {
                    vals.extend(self.attr(pe, "DefiningValues").as_list());
                    vals.extend(self.attr(pe, "DefinedValues").as_list());
                }
                q if q.starts_with("IFCQUANTITY") => {
                    let measure = match q {
                        "IFCQUANTITYLENGTH" => "IFCLENGTHMEASURE",
                        "IFCQUANTITYAREA" => "IFCAREAMEASURE",
                        "IFCQUANTITYVOLUME" => "IFCVOLUMEMEASURE",
                        "IFCQUANTITYCOUNT" => "IFCCOUNTMEASURE",
                        "IFCQUANTITYWEIGHT" => "IFCMASSMEASURE",
                        "IFCQUANTITYTIME" => "IFCTIMEMEASURE",
                        "IFCQUANTITYNUMBER" => "IFCNUMERICMEASURE",
                        _ => "",
                    };
                    let decl = &self.s.entities[&pe.name];
                    let i = decl
                        .attrs
                        .iter()
                        .position(|a| a.name.ends_with("Value") && a.name != "Formula");
                    let mut values = Vec::new();
                    if let Some(i) = i {
                        let typed = P::Typed(measure.into(), Box::new(pe.arg(i).clone()));
                        if let Some(v) = self.prop_value(&typed, unit) {
                            values.push(v);
                        }
                    }
                    out.push(Prop {
                        pset: pset_name.clone(),
                        name,
                        values,
                    });
                    continue;
                }
                _ => {}
            }
            let values = vals
                .into_iter()
                .filter_map(|v| self.prop_value(v, unit))
                .collect();
            out.push(Prop {
                pset: pset_name.clone(),
                name,
                values,
            });
        }
    }

    fn props(&self, id: u32) -> Vec<Prop> {
        let e = &self.f.entities[&id];
        let mut sets: Vec<u32> = Vec::new();
        if self.is_a(e, "IFCTYPEOBJECT") {
            sets.extend(self.attr(e, "HasPropertySets").refs());
        } else if let Some(t) = self.type_of.get(&id) {
            if let Some(te) = self.f.get(*t) {
                sets.extend(self.attr(te, "HasPropertySets").refs());
            }
        }
        if let Some(own) = self.material_props.get(&id) {
            sets.extend(own);
        }
        let type_count = sets.len();
        if let Some(own) = self.psets.get(&id) {
            sets.extend(own);
        }
        let mut out: Vec<Prop> = Vec::new();
        for (k, s) in sets.into_iter().enumerate() {
            let mut props = Vec::new();
            self.props_of_set(s, &mut props);
            for p in props {
                if k >= type_count {
                    // Une propriété de l'objet remplace celle du type.
                    out.retain(|q| !(q.pset == p.pset && q.name == p.name));
                }
                out.push(p);
            }
        }
        out
    }

    fn property(
        &self,
        id: u32,
        pset: &Value,
        name: &Value,
        data_type: &Option<String>,
        value: &Option<Value>,
    ) -> Outcome {
        let props = self.props(id);
        let matched: Vec<&Prop> = props
            .iter()
            .filter(|p| pset.matches_str(&p.pset) && name.matches_str(&p.name))
            .collect();
        let mut found = Vec::new();
        let mut ok = !matched.is_empty();
        let mut exists = false;
        // Chaque jeu dont le nom convient doit porter la propriété.
        let mut sets: Vec<&str> = props
            .iter()
            .filter(|p| pset.matches_str(&p.pset))
            .map(|p| p.pset.as_str())
            .collect();
        sets.dedup();
        for s in sets {
            if !matched.iter().any(|p| p.pset == s) {
                ok = false;
                found.push(format!("{s}: absent"));
            }
        }
        for p in &matched {
            let values: Vec<&(String, Ifc)> =
                p.values.iter().filter(|(_, v)| *v != Ifc::Empty).collect();
            if values.is_empty() {
                if !p.values.is_empty() {
                    exists = true;
                }
                ok = false;
                found.push(format!("{}.{}: null", p.pset, p.name));
                continue;
            }
            exists = true;
            let typed: Vec<&Ifc> = values
                .iter()
                .filter(|(t, _)| {
                    data_type
                        .as_ref()
                        .is_none_or(|d| t.is_empty() || t.eq_ignore_ascii_case(d))
                })
                .map(|(_, v)| v)
                .collect();
            let dt_ok = !typed.is_empty();
            let v_ok = value
                .as_ref()
                .is_none_or(|w| typed.iter().any(|v| w.matches(v)));
            ok &= dt_ok && v_ok;
            found.push(format!(
                "{}.{}: {}",
                p.pset,
                p.name,
                values
                    .iter()
                    .map(|(t, v)| format!("{v} ({t})"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if matched.is_empty() {
            found.push("absent".into());
        }
        Outcome {
            exists,
            ok,
            found: found.join("; "),
        }
    }

    fn assoc(&self, map: &HashMap<u32, Vec<u32>>, id: u32) -> Vec<u32> {
        let own = map.get(&id).cloned().unwrap_or_default();
        if !own.is_empty() {
            return own;
        }
        self.type_of
            .get(&id)
            .and_then(|t| map.get(t).cloned())
            .unwrap_or_default()
    }

    fn classification(&self, id: u32, value: &Option<Value>, system: &Option<Value>) -> Outcome {
        let mut own = self.classes.get(&id).cloned().unwrap_or_default();
        if let Some(t) = self.type_of.get(&id) {
            own.extend(self.classes.get(t).cloned().unwrap_or_default());
        }
        let mut found = Vec::new();
        let mut ok = false;
        for c in &own {
            let (idents, sys) = self.class_chain(*c);
            found.push(format!(
                "{}: {}",
                sys.clone().unwrap_or_default(),
                idents.join("/")
            ));
            let sys_ok = system
                .as_ref()
                .is_none_or(|s| sys.as_ref().is_some_and(|n| s.matches_str(n)));
            let v_ok = value
                .as_ref()
                .is_none_or(|v| idents.iter().any(|i| v.matches_str(i)));
            ok |= sys_ok && v_ok;
        }
        if own.is_empty() {
            found.push("absent".into());
        }
        Outcome {
            exists: !own.is_empty(),
            ok,
            found: found.join("; "),
        }
    }

    fn class_chain(&self, mut id: u32) -> (Vec<String>, Option<String>) {
        let mut idents = Vec::new();
        for _ in 0..32 {
            let Some(e) = self.f.get(id) else { break };
            if e.name == "IFCCLASSIFICATION" {
                return (idents, self.str_attr(e, "Name"));
            }
            let ident = if self.version == "IFC2X3" {
                self.str_attr(e, "ItemReference")
            } else {
                self.str_attr(e, "Identification")
            };
            if let Some(i) = ident {
                idents.push(i);
            }
            match self.attr(e, "ReferencedSource").as_ref() {
                Some(n) => id = n,
                None => break,
            }
        }
        (idents, None)
    }

    fn material_names(&self, id: u32, out: &mut Vec<String>, depth: usize) {
        if depth > 8 {
            return;
        }
        let Some(e) = self.f.get(id) else { return };
        for n in ["Name", "Category", "LayerSetName"] {
            if let Some(s) = self.str_attr(e, n) {
                if !s.is_empty() {
                    out.push(s);
                }
            }
        }
        for n in [
            "Material",
            "ForLayerSet",
            "ForProfileSet",
            "ForProfileEndSet",
        ] {
            if let Some(r) = self.attr(e, n).as_ref() {
                self.material_names(r, out, depth + 1);
            }
        }
        for n in [
            "Materials",
            "MaterialLayers",
            "MaterialProfiles",
            "MaterialConstituents",
        ] {
            for r in self.attr(e, n).refs() {
                self.material_names(r, out, depth + 1);
            }
        }
    }

    fn material(&self, id: u32, value: &Option<Value>) -> Outcome {
        let mats = self.assoc(&self.materials, id);
        let mut names = Vec::new();
        for m in &mats {
            self.material_names(*m, &mut names, 0);
        }
        let ok = !mats.is_empty()
            && value
                .as_ref()
                .is_none_or(|v| names.iter().any(|n| v.matches_str(n)));
        Outcome {
            exists: !mats.is_empty(),
            ok,
            found: if mats.is_empty() {
                "absent".into()
            } else {
                names.join(", ")
            },
        }
    }

    fn chain(&self, map: &HashMap<u32, u32>, id: u32, out: &mut Vec<u32>) {
        let mut cur = id;
        for _ in 0..64 {
            match map.get(&cur) {
                Some(w) if !out.contains(w) => {
                    out.push(*w);
                    cur = *w;
                }
                _ => break,
            }
        }
    }

    fn wholes(&self, id: u32, relation: Option<&str>) -> Vec<u32> {
        let mut out = Vec::new();
        let all = relation.is_none();
        if all || relation == Some("IFCRELAGGREGATES") {
            self.chain(&self.aggregates, id, &mut out);
        }
        if all || relation == Some("IFCRELNESTS") {
            self.chain(&self.nests, id, &mut out);
        }
        if all || relation == Some("IFCRELASSIGNSTOGROUP") {
            let mut todo = vec![id];
            while let Some(x) = todo.pop() {
                for g in self.groups.get(&x).cloned().unwrap_or_default() {
                    if !out.contains(&g) {
                        out.push(g);
                        todo.push(g);
                    }
                }
            }
        }
        if all || relation == Some("IFCRELCONTAINEDINSPATIALSTRUCTURE") {
            let mut up = vec![id];
            self.chain(&self.aggregates, id, &mut up);
            if let Some(c) = up.iter().find_map(|x| self.contained.get(x)) {
                let mut cs = vec![*c];
                self.chain(&self.aggregates, *c, &mut cs);
                for c in cs {
                    if !out.contains(&c) {
                        out.push(c);
                    }
                }
            }
        }
        if all || relation == Some("IFCRELVOIDSELEMENT IFCRELFILLSELEMENT") {
            let mut cur = id;
            if let Some(o) = self.fills.get(&cur) {
                out.push(*o);
                cur = *o;
            }
            if let Some(w) = self.voids.get(&cur) {
                out.push(*w);
            }
        }
        out
    }

    fn part_of(&self, id: u32, entity: &EntityFacet, relation: &Option<String>) -> Outcome {
        let w = self.wholes(id, relation.as_deref());
        let ok = w.iter().any(|x| self.entity_matches(*x, entity).ok);
        Outcome {
            exists: !w.is_empty(),
            ok,
            found: if w.is_empty() {
                "absent".into()
            } else {
                w.iter()
                    .map(|x| self.f.entities[x].name.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            },
        }
    }

    fn facet(&self, id: u32, f: &Facet) -> Outcome {
        match f {
            Facet::Entity(e) => self.entity_matches(id, e),
            Facet::Attribute { name, value } => self.attribute(id, name, value),
            Facet::Classification { value, system } => self.classification(id, value, system),
            Facet::Property {
                property_set,
                base_name,
                data_type,
                value,
            } => self.property(id, property_set, base_name, data_type, value),
            Facet::Material { value } => self.material(id, value),
            Facet::PartOf { entity, relation } => self.part_of(id, entity, relation),
        }
    }
}

fn unit_type(measure: &str) -> Option<&'static str> {
    Some(match measure {
        "IFCLENGTHMEASURE" | "IFCPOSITIVELENGTHMEASURE" | "IFCNONNEGATIVELENGTHMEASURE" => {
            "LENGTHUNIT"
        }
        "IFCAREAMEASURE" => "AREAUNIT",
        "IFCVOLUMEMEASURE" => "VOLUMEUNIT",
        "IFCMASSMEASURE" => "MASSUNIT",
        "IFCTIMEMEASURE" => "TIMEUNIT",
        "IFCPLANEANGLEMEASURE" | "IFCPOSITIVEPLANEANGLEMEASURE" => "PLANEANGLEUNIT",
        _ => return None,
    })
}

fn expected(f: &Facet, card: Cardinality) -> String {
    let opt = |v: &Option<Value>| v.as_ref().map(|v| v.describe());
    let body = match f {
        Facet::Entity(e) => match &e.predefined_type {
            Some(p) => format!("{} {}", e.name.describe(), p.describe()),
            None => e.name.describe(),
        },
        Facet::Attribute { name, value } => match opt(value) {
            Some(v) => format!("{} = {v}", name.describe()),
            None => name.describe(),
        },
        Facet::Classification { value, system } => format!(
            "{} {}",
            opt(system).unwrap_or_else(|| "*".into()),
            opt(value).unwrap_or_default()
        )
        .trim()
        .to_string(),
        Facet::Property {
            property_set,
            base_name,
            data_type,
            value,
        } => {
            let mut s = format!("{}.{}", property_set.describe(), base_name.describe());
            if let Some(d) = data_type {
                s.push_str(&format!(" ({d})"));
            }
            if let Some(v) = opt(value) {
                s.push_str(&format!(" = {v}"));
            }
            s
        }
        Facet::Material { value } => opt(value).unwrap_or_else(|| "*".into()),
        Facet::PartOf { entity, relation } => format!(
            "{} {}",
            entity.name.describe(),
            relation.clone().unwrap_or_default()
        )
        .trim()
        .to_string(),
    };
    match card {
        Cardinality::Prohibited => format!("not {body}"),
        _ => body,
    }
}

fn check_spec(m: &Model, spec: &Specification) -> SpecReport {
    let mut rep = SpecReport {
        name: spec.name.clone(),
        passed: true,
        other_version: false,
        applicable: 0,
        conforming: Vec::new(),
        failed: Vec::new(),
    };
    // Une version IFC non visée n'empêche pas le contrôle : elle est signalée dans le rapport.
    rep.other_version = !spec.ifc_versions.iter().any(|v| v == m.version);
    // Filtre rapide sur le nom d'entité de l'applicabilité.
    let name_filter = spec.applicability.iter().find_map(|f| match f {
        Facet::Entity(e) => e
            .name
            .as_simple()
            .map(|s| s.to_ascii_uppercase())
            .filter(|s| m.s.entities.contains_key(s) && m.version != "IFC2X3"),
        _ => None,
    });
    let ids: BTreeMap<u32, &Entity> =
        m.f.entities
            .iter()
            .filter(|(_, e)| name_filter.as_ref().is_none_or(|n| &e.name == n))
            .map(|(k, e)| (*k, e))
            .collect();
    let applicable: Vec<u32> = ids
        .keys()
        .copied()
        .filter(|id| spec.applicability.iter().all(|f| m.facet(*id, f).ok))
        .collect();
    rep.applicable = applicable.len();
    if spec.max_occurs == Some(0) {
        for id in &applicable {
            rep.failed.push(Failure {
                guid: m.guid(*id),
                entity: m.f.entities[id].name.clone(),
                facet: "applicability".into(),
                expected: "prohibited".into(),
                found: "applicable".into(),
            });
        }
        rep.passed = rep.failed.is_empty();
        return rep;
    }
    for id in &applicable {
        let mut ok = true;
        for (f, card) in &spec.requirements {
            let o = m.facet(*id, f);
            let pass = match card {
                Cardinality::Required => o.ok,
                Cardinality::Prohibited => !o.ok,
                Cardinality::Optional => !o.exists || o.ok,
            };
            if !pass {
                ok = false;
                rep.failed.push(Failure {
                    guid: m.guid(*id),
                    entity: m.f.entities[id].name.clone(),
                    facet: f.kind().into(),
                    expected: expected(f, *card),
                    found: o.found,
                });
            }
        }
        if ok {
            rep.conforming.push(m.guid(*id));
        }
    }
    if spec.min_occurs > 0 && applicable.is_empty() {
        rep.failed.push(Failure {
            guid: String::new(),
            entity: String::new(),
            facet: "applicability".into(),
            expected: ">= 1".into(),
            found: "none".into(),
        });
    }
    rep.passed = rep.failed.is_empty();
    rep
}

/// Erreur de contrôle : schéma IFC non pris en charge.
pub fn check(ids: &Ids, file: &File) -> Result<Report, String> {
    let declared = file.schemas.first().cloned().unwrap_or_default();
    let version = schema::version_of(&declared);
    let s = schema::schema(version).ok_or_else(|| format!("unsupported_schema:{declared}"))?;
    let m = Model::new(file, s, version);
    let specifications: Vec<SpecReport> = ids
        .specifications
        .iter()
        .map(|sp| check_spec(&m, sp))
        .collect();
    Ok(Report {
        ifc_schema: version.to_string(),
        passed: specifications.iter().all(|s| s.passed),
        specifications,
    })
}
