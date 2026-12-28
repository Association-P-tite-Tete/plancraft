//! Écrivain STEP minimal (ISO 10303-21) pour l'export IFC (S12.2) : entités numérotées dans
//! l'ordre d'écriture, valeurs typées, chaînes encodées selon la norme.

use std::fmt::Write as _;

/// Référence d'entité `#n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ref(pub u32);

/// Valeur d'un attribut.
#[derive(Debug, Clone, PartialEq)]
pub enum V {
    /// `$` : attribut absent.
    Null,
    /// `*` : attribut dérivé.
    Derived,
    Ref(Ref),
    Str(String),
    /// Énumération `.VALEUR.`.
    Enum(&'static str),
    Real(f64),
    Int(i64),
    Bool(bool),
    List(Vec<V>),
    /// Valeur typée `IFCLABEL('…')`.
    Typed(&'static str, Box<V>),
}

impl From<Ref> for V {
    fn from(r: Ref) -> Self {
        V::Ref(r)
    }
}

impl From<f64> for V {
    fn from(x: f64) -> Self {
        V::Real(x)
    }
}

impl From<&str> for V {
    fn from(s: &str) -> Self {
        V::Str(s.to_owned())
    }
}

impl From<String> for V {
    fn from(s: String) -> Self {
        V::Str(s)
    }
}

/// Liste de références.
pub fn refs(r: &[Ref]) -> V {
    V::List(r.iter().map(|r| V::Ref(*r)).collect())
}

/// Liste de réels.
pub fn reals(x: &[f64]) -> V {
    V::List(x.iter().map(|x| V::Real(*x)).collect())
}

/// Réel au format STEP : toujours un point décimal, jamais `-0.`.
pub fn real(x: f64) -> String {
    let x = if x == 0.0 || !x.is_finite() { 0.0 } else { x };
    // Arrondi au millionième : supprime le bruit des calculs flottants, stable d'un export à
    // l'autre.
    let r = (x * 1e6).round() / 1e6;
    let r = if r == 0.0 { 0.0 } else { r };
    let s = format!("{r}");
    if s.contains('.') || s.contains('E') || s.contains('e') {
        s
    } else {
        format!("{s}.")
    }
}

/// Chaîne STEP : apostrophes doublées, barres obliques inverses doublées, caractères hors ASCII
/// imprimable encodés en `\X2\…\X0\` (quatre chiffres hexadécimaux majuscules), ou en
/// `\X4\…\X0\` (huit chiffres) hors du plan de base.
pub fn string(s: &str) -> String {
    let mut out = String::from("'");
    let mut wide = String::new();
    let mut long = false;
    let flush = |out: &mut String, wide: &mut String, long: bool| {
        if !wide.is_empty() {
            out.push_str(if long { "\\X4\\" } else { "\\X2\\" });
            out.push_str(wide);
            out.push_str("\\X0\\");
            wide.clear();
        }
    };
    for c in s.chars() {
        if (' '..='~').contains(&c) {
            flush(&mut out, &mut wide, long);
            match c {
                '\'' => out.push_str("''"),
                '\\' => out.push_str("\\\\"),
                _ => out.push(c),
            }
        } else {
            let code = u32::from(c);
            if long != (code > 0xffff) {
                flush(&mut out, &mut wide, long);
                long = !long;
            }
            let _ = match long {
                true => write!(wide, "{code:08X}"),
                false => write!(wide, "{code:04X}"),
            };
        }
    }
    flush(&mut out, &mut wide, long);
    out.push('\'');
    out
}

fn value(v: &V, out: &mut String) {
    match v {
        V::Null => out.push('$'),
        V::Derived => out.push('*'),
        V::Ref(r) => {
            let _ = write!(out, "#{}", r.0);
        }
        V::Str(s) => out.push_str(&string(s)),
        V::Enum(e) => {
            let _ = write!(out, ".{e}.");
        }
        V::Real(x) => out.push_str(&real(*x)),
        V::Int(i) => {
            let _ = write!(out, "{i}");
        }
        V::Bool(b) => out.push_str(if *b { ".T." } else { ".F." }),
        V::List(items) => {
            out.push('(');
            for (i, it) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                value(it, out);
            }
            out.push(')');
        }
        V::Typed(t, inner) => {
            out.push_str(t);
            out.push('(');
            value(inner, out);
            out.push(')');
        }
    }
}

/// Fichier STEP en cours d'écriture.
#[derive(Debug, Default)]
pub struct Step {
    data: Vec<String>,
}

impl Step {
    /// Ajoute l'entité `name(args)` et rend sa référence.
    pub fn add(&mut self, name: &str, args: Vec<V>) -> Ref {
        let r = Ref(self.data.len() as u32 + 1);
        let mut line = format!("#{}={name}(", r.0);
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                line.push(',');
            }
            value(a, &mut line);
        }
        line.push_str(");");
        self.data.push(line);
        r
    }

    /// Nombre d'entités écrites.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Texte complet : en-tête (description, nom, schéma) puis données.
    pub fn finish(
        &self,
        description: &[&str],
        name: &str,
        timestamp: &str,
        schema: &str,
    ) -> String {
        let mut out = String::from("ISO-10303-21;\nHEADER;\n");
        let desc: Vec<String> = description.iter().map(|d| string(d)).collect();
        let _ = writeln!(out, "FILE_DESCRIPTION(({}),'2;1');", desc.join(","));
        let _ = writeln!(
            out,
            "FILE_NAME({},{},(''),(''),'PlanCraft','PlanCraft','');",
            string(name),
            string(timestamp)
        );
        let _ = writeln!(out, "FILE_SCHEMA(({}));", string(schema));
        out.push_str("ENDSEC;\nDATA;\n");
        for l in &self.data {
            out.push_str(l);
            out.push('\n');
        }
        out.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        out
    }
}

/// Alphabet des GlobalId IFC (base 64 propre à IFC).
const ALPHABET: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

/// GlobalId IFC (22 caractères) d'un identifiant de 128 bits : 2 bits puis 21 × 6 bits.
pub fn global_id(bytes: [u8; 16]) -> String {
    let n = u128::from_be_bytes(bytes);
    let mut out = String::with_capacity(22);
    out.push(ALPHABET[(n >> 126) as usize] as char);
    for i in (0..21).rev() {
        out.push(ALPHABET[((n >> (i * 6)) & 0x3f) as usize] as char);
    }
    out
}

/// Identifiant de 128 bits d'un GlobalId IFC ; `None` si la chaîne n'en est pas un.
pub fn parse_global_id(s: &str) -> Option<[u8; 16]> {
    let b = s.as_bytes();
    if b.len() != 22 {
        return None;
    }
    let digit = |c: u8| ALPHABET.iter().position(|a| *a == c).map(|i| i as u128);
    let first = digit(b[0])?;
    if first > 3 {
        return None;
    }
    let mut n = first;
    for c in &b[1..] {
        n = (n << 6) | digit(*c)?;
    }
    Some(n.to_be_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_id_aller_retour() {
        for b in [[0u8; 16], [0xff; 16], *b"0123456789abcdef"] {
            assert_eq!(parse_global_id(&global_id(b)), Some(b));
        }
        assert_eq!(parse_global_id("4000000000000000000000"), None);
        assert_eq!(parse_global_id("abc"), None);
    }

    #[test]
    fn reels_et_chaines() {
        assert_eq!(real(3000.0), "3000.");
        assert_eq!(real(-0.0), "0.");
        assert_eq!(real(12.5), "12.5");
        assert_eq!(real(0.1 + 0.2), "0.3");
        assert_eq!(string("l'été"), "'l''\\X2\\00E9\\X0\\t\\X2\\00E9\\X0\\'");
        assert_eq!(string("a\\b"), "'a\\\\b'");
        assert_eq!(
            string("é🏠é"),
            "'\\X2\\00E9\\X0\\\\X4\\0001F3E0\\X0\\\\X2\\00E9\\X0\\'"
        );
    }

    #[test]
    fn global_id_22_caracteres() {
        assert_eq!(global_id([0; 16]), "0000000000000000000000");
        assert_eq!(global_id([0xff; 16]), "3$$$$$$$$$$$$$$$$$$$$$");
    }
}
