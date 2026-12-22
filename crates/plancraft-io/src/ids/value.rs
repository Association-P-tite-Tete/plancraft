//! Valeurs IDS : valeur simple ou restriction XML Schema (énumération, motif, bornes,
//! longueurs), et comparaison avec une valeur IFC (tolérance relative de 1e-6 sur les réels).

use regex::Regex;

use super::{bad, schema, IdsError, Node};

/// Restriction `xs:restriction`.
#[derive(Debug, Clone, Default)]
pub struct Restriction {
    pub base: Option<String>,
    pub enumeration: Vec<String>,
    pub patterns: Vec<String>,
    regexes: Vec<Regex>,
    pub min_inclusive: Option<f64>,
    pub max_inclusive: Option<f64>,
    pub min_exclusive: Option<f64>,
    pub max_exclusive: Option<f64>,
    pub length: Option<usize>,
    pub min_length: Option<usize>,
    pub max_length: Option<usize>,
}

#[derive(Debug, Clone)]
pub enum Value {
    Simple(String),
    Restriction(Box<Restriction>),
}

/// Valeur lue dans le fichier IFC, ramenée aux unités de l'IDS.
#[derive(Debug, Clone, PartialEq)]
pub enum Ifc {
    Str(String),
    Num {
        v: f64,
        int: bool,
    },
    Bool(bool),
    /// Texte vide ou logique inconnue : présente, jamais conforme.
    Empty,
}

impl std::fmt::Display for Ifc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Ifc::Str(s) => write!(f, "{s}"),
            Ifc::Num { v, .. } => write!(f, "{v}"),
            Ifc::Bool(b) => write!(f, "{b}"),
            Ifc::Empty => write!(f, "''"),
        }
    }
}

fn number_format(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    let digits = |i: &mut usize| {
        let s = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - s
    };
    let mut n = digits(&mut i);
    if i < b.len() && b[i] == b'.' {
        i += 1;
        n += digits(&mut i);
    }
    if n == 0 {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return false;
        }
    }
    i == b.len()
}

fn int_format(s: &str) -> bool {
    let t = s.strip_prefix(['+', '-']).unwrap_or(s);
    !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit())
}

fn tol(x: f64) -> f64 {
    (x.abs() * 1e-6 + 1e-6) * (1.0 + 1e-9)
}

/// Valeur simple comparée à une valeur IFC.
fn simple_matches(s: &str, v: &Ifc) -> bool {
    match v {
        Ifc::Empty => false,
        Ifc::Str(x) => s == x,
        Ifc::Bool(b) => s == if *b { "true" } else { "false" },
        Ifc::Num { v, int } => {
            if *int {
                int_format(s) && s.parse::<f64>().map(|x| x == *v).unwrap_or(false)
            } else {
                number_format(s)
                    && s.parse::<f64>()
                        .map(|x| (v - x).abs() <= tol(x))
                        .unwrap_or(false)
            }
        }
    }
}

impl Value {
    pub(super) fn read(n: &Node) -> Result<Value, IdsError> {
        let mut out = None;
        for c in &n.children {
            let v = match c.name.as_str() {
                "simpleValue" => Value::Simple(c.text.clone()),
                "restriction" => Value::Restriction(Box::new(read_restriction(c)?)),
                other => return Err(bad(format!("value:{other}"))),
            };
            if out.replace(v).is_some() {
                return Err(bad("value_choice"));
            }
        }
        out.ok_or_else(|| bad(format!("empty:{}", n.name)))
    }

    /// Valeur affichable dans le rapport.
    pub fn describe(&self) -> String {
        match self {
            Value::Simple(s) => s.clone(),
            Value::Restriction(r) => {
                let mut parts = Vec::new();
                if !r.enumeration.is_empty() {
                    parts.push(format!("{{{}}}", r.enumeration.join(", ")));
                }
                for p in &r.patterns {
                    parts.push(format!("pattern {p}"));
                }
                for (k, b) in [
                    (">=", r.min_inclusive),
                    (">", r.min_exclusive),
                    ("<=", r.max_inclusive),
                    ("<", r.max_exclusive),
                ] {
                    if let Some(b) = b {
                        parts.push(format!("{k} {b}"));
                    }
                }
                for (k, l) in [
                    ("length", r.length),
                    ("minLength", r.min_length),
                    ("maxLength", r.max_length),
                ] {
                    if let Some(l) = l {
                        parts.push(format!("{k} {l}"));
                    }
                }
                parts.join(", ")
            }
        }
    }

    /// Valeur simple seule (nom d'entité, de propriété…), sinon `None`.
    pub fn as_simple(&self) -> Option<&str> {
        match self {
            Value::Simple(s) => Some(s),
            _ => None,
        }
    }

    /// Texte comparé (noms, identifiants).
    pub fn matches_str(&self, s: &str) -> bool {
        self.matches(&Ifc::Str(s.to_string()))
    }

    pub fn matches(&self, v: &Ifc) -> bool {
        match self {
            Value::Simple(s) => simple_matches(s, v),
            Value::Restriction(r) => r.matches(v),
        }
    }

    /// Cohérence d'une valeur avec le type IFC annoncé (`dataType`).
    pub(super) fn check_against(
        &self,
        data_type: &str,
        versions: &[String],
    ) -> Result<(), IdsError> {
        let kind = versions
            .iter()
            .find_map(|v| schema::schema(v).and_then(|s| s.types.get(data_type).copied()));
        let Some(kind) = kind else { return Ok(()) };
        use schema::Kind;
        let ok_simple = |s: &str| match kind {
            Kind::Int => int_format(s),
            Kind::Real => number_format(s),
            Kind::Bool | Kind::Logical => s == "true" || s == "false",
            _ => true,
        };
        match self {
            Value::Simple(s) => {
                if !ok_simple(s) {
                    return Err(bad(format!("value:{s}:{data_type}")));
                }
            }
            Value::Restriction(r) => {
                if r.enumeration.iter().any(|s| !ok_simple(s)) {
                    return Err(bad(format!("enumeration:{data_type}")));
                }
                let numeric = matches!(kind, Kind::Int | Kind::Real);
                if numeric && !r.patterns.is_empty() {
                    return Err(bad(format!("pattern:{data_type}")));
                }
                let bounds = r.min_inclusive.is_some()
                    || r.max_inclusive.is_some()
                    || r.min_exclusive.is_some()
                    || r.max_exclusive.is_some();
                if bounds && !numeric {
                    return Err(bad(format!("bounds:{data_type}")));
                }
            }
        }
        Ok(())
    }
}

impl Restriction {
    fn matches(&self, v: &Ifc) -> bool {
        if !self.enumeration.is_empty() && !self.enumeration.iter().any(|s| simple_matches(s, v)) {
            return false;
        }
        if !self.regexes.is_empty() {
            match v {
                Ifc::Str(s) => {
                    if !self.regexes.iter().any(|r| r.is_match(s)) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        let bounded = self.min_inclusive.is_some()
            || self.max_inclusive.is_some()
            || self.min_exclusive.is_some()
            || self.max_exclusive.is_some();
        if bounded {
            let Ifc::Num { v: x, .. } = v else {
                return false;
            };
            let x = *x;
            if self.min_inclusive.is_some_and(|m| x < m)
                || self.max_inclusive.is_some_and(|m| x > m)
                || self.min_exclusive.is_some_and(|m| x <= m)
                || self.max_exclusive.is_some_and(|m| x >= m)
            {
                return false;
            }
        }
        let lengths =
            self.length.is_some() || self.min_length.is_some() || self.max_length.is_some();
        if lengths {
            let Ifc::Str(s) = v else { return false };
            let n = s.chars().count();
            if self.length.is_some_and(|l| n != l)
                || self.min_length.is_some_and(|l| n < l)
                || self.max_length.is_some_and(|l| n > l)
            {
                return false;
            }
        }
        true
    }
}

/// Traduit un motif XML Schema (toujours ancré, classes `\i` `\c` propres à XSD) en expression
/// rationnelle.
fn xsd_regex(p: &str) -> Result<Regex, IdsError> {
    let mut out = String::from("^(?:");
    let mut chars = p.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('i') => out.push_str(r"[_:A-Za-z\p{L}]"),
                Some('I') => out.push_str(r"[^_:A-Za-z\p{L}]"),
                Some('c') => out.push_str(r"[-._:A-Za-z0-9\p{L}\p{M}]"),
                Some('C') => out.push_str(r"[^-._:A-Za-z0-9\p{L}\p{M}]"),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => return Err(bad("pattern")),
            },
            '^' | '$' if !out.ends_with('[') => {
                // Hors classe, ^ et $ sont littéraux en XML Schema.
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out.push_str(")$");
    Regex::new(&out).map_err(|e| bad(format!("pattern:{p}:{e}")))
}

fn read_restriction(n: &Node) -> Result<Restriction, IdsError> {
    let mut r = Restriction {
        base: n.attr("base").map(str::to_string),
        ..Restriction::default()
    };
    let num = |c: &Node| -> Result<f64, IdsError> {
        c.attr("value")
            .filter(|v| number_format(v.trim()))
            .and_then(|v| v.trim().parse().ok())
            .ok_or_else(|| bad(format!("{}:value", c.name)))
    };
    let len = |c: &Node| -> Result<usize, IdsError> {
        c.attr("value")
            .and_then(|v| v.trim().parse().ok())
            .ok_or_else(|| bad(format!("{}:value", c.name)))
    };
    for c in &n.children {
        match c.name.as_str() {
            "enumeration" => r.enumeration.push(
                c.attr("value")
                    .ok_or_else(|| bad("enumeration"))?
                    .to_string(),
            ),
            "pattern" => {
                let p = c.attr("value").ok_or_else(|| bad("pattern"))?;
                r.regexes.push(xsd_regex(p)?);
                r.patterns.push(p.to_string());
            }
            "minInclusive" => r.min_inclusive = Some(num(c)?),
            "maxInclusive" => r.max_inclusive = Some(num(c)?),
            "minExclusive" => r.min_exclusive = Some(num(c)?),
            "maxExclusive" => r.max_exclusive = Some(num(c)?),
            "length" => r.length = Some(len(c)?),
            "minLength" => r.min_length = Some(len(c)?),
            "maxLength" => r.max_length = Some(len(c)?),
            "annotation" => {}
            other => return Err(bad(format!("restriction:{other}"))),
        }
    }
    Ok(r)
}
