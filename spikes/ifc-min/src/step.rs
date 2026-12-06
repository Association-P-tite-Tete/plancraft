//! Écrivain STEP ISO 10303-21 minimal : instances numérotées, valeurs typées, en-tête.

use std::fmt::Write;

/// Une valeur d'attribut STEP.
#[derive(Clone, Debug)]
pub enum V {
    /// `$` : attribut optionnel absent.
    Nul,
    /// `*` : attribut dérivé.
    Derive,
    Ref(usize),
    Int(i64),
    Reel(f64),
    Texte(String),
    /// Énumération, écrite `.VALEUR.`.
    Enum(&'static str),
    Liste(Vec<V>),
    /// Valeur typée, ex. `IFCLABEL('x')`.
    Type(&'static str, Box<V>),
}

pub fn t(s: &str) -> V {
    V::Texte(s.to_string())
}
pub fn r(id: usize) -> V {
    V::Ref(id)
}
pub fn l(v: Vec<V>) -> V {
    V::Liste(v)
}
pub fn refs(ids: &[usize]) -> V {
    V::Liste(ids.iter().map(|&i| V::Ref(i)).collect())
}
pub fn reels(v: &[f64]) -> V {
    V::Liste(v.iter().map(|&x| V::Reel(x)).collect())
}

/// Encode une chaîne selon ISO 10303-21 : apostrophe doublée, barre oblique inverse doublée,
/// caractères hors ASCII en `\X2\hhhh\X0\` (UTF-16, majuscules).
fn chaine(s: &str, out: &mut String) {
    out.push('\'');
    let mut dans_x2 = false;
    for c in s.chars() {
        if c.is_ascii() && !c.is_ascii_control() {
            if dans_x2 {
                out.push_str("\\X0\\");
                dans_x2 = false;
            }
            match c {
                '\'' => out.push_str("''"),
                '\\' => out.push_str("\\\\"),
                _ => out.push(c),
            }
        } else {
            if !dans_x2 {
                out.push_str("\\X2\\");
                dans_x2 = true;
            }
            let mut buf = [0u16; 2];
            for u in c.encode_utf16(&mut buf) {
                let _ = write!(out, "{u:04X}");
            }
        }
    }
    if dans_x2 {
        out.push_str("\\X0\\");
    }
    out.push('\'');
}

/// Réel STEP : toujours avec un point décimal (`5000.`, `0.5`, `-1.E-05`).
fn reel(x: f64, out: &mut String) {
    if x == x.trunc() && x.abs() < 1e15 {
        let _ = write!(out, "{}.", x as i64);
    } else {
        let s = format!("{x:?}");
        let s = s.replace('e', "E");
        if s.contains('.') {
            out.push_str(&s);
        } else if let Some((m, e)) = s.split_once('E') {
            let _ = write!(out, "{m}.E{e}");
        } else {
            let _ = write!(out, "{s}.");
        }
    }
}

impl V {
    fn ecrire(&self, out: &mut String) {
        match self {
            V::Nul => out.push('$'),
            V::Derive => out.push('*'),
            V::Ref(i) => {
                let _ = write!(out, "#{i}");
            }
            V::Int(i) => {
                let _ = write!(out, "{i}");
            }
            V::Reel(x) => reel(*x, out),
            V::Texte(s) => chaine(s, out),
            V::Enum(e) => {
                let _ = write!(out, ".{e}.");
            }
            V::Liste(v) => {
                out.push('(');
                for (k, x) in v.iter().enumerate() {
                    if k > 0 {
                        out.push(',');
                    }
                    x.ecrire(out);
                }
                out.push(')');
            }
            V::Type(nom, v) => {
                out.push_str(nom);
                out.push('(');
                v.ecrire(out);
                out.push(')');
            }
        }
    }
}

/// Fichier STEP en construction.
#[derive(Default)]
pub struct Step {
    lignes: Vec<String>,
}

impl Step {
    /// Ajoute une instance et renvoie son numéro.
    pub fn ajouter(&mut self, entite: &str, attributs: Vec<V>) -> usize {
        let id = self.lignes.len() + 1;
        let mut s = format!("#{id}={}(", entite.to_ascii_uppercase());
        for (k, a) in attributs.iter().enumerate() {
            if k > 0 {
                s.push(',');
            }
            a.ecrire(&mut s);
        }
        s.push_str(");");
        self.lignes.push(s);
        id
    }

    pub fn nombre(&self) -> usize {
        self.lignes.len()
    }

    /// Texte complet du fichier (en-tête + données).
    pub fn texte(&self, nom: &str, horodatage: &str, schema: &str, vue: &str) -> String {
        let mut o = String::from("ISO-10303-21;\nHEADER;\n");
        let mut h = String::new();
        l(vec![t(&format!("ViewDefinition [{vue}]"))]).ecrire(&mut h);
        let _ = writeln!(o, "FILE_DESCRIPTION({h},'2;1');");
        let mut n = String::new();
        for (k, v) in [
            t(nom),
            t(horodatage),
            l(vec![t("PlanCraft")]),
            l(vec![t("Association P'tite Tête")]),
            t("PlanCraft spike ifc-min"),
            t("PlanCraft 0.0.0"),
            t(""),
        ]
        .iter()
        .enumerate()
        {
            if k > 0 {
                n.push(',');
            }
            v.ecrire(&mut n);
        }
        let _ = writeln!(o, "FILE_NAME({n});");
        let _ = writeln!(o, "FILE_SCHEMA(('{schema}'));\nENDSEC;\nDATA;");
        for ligne in &self.lignes {
            o.push_str(ligne);
            o.push('\n');
        }
        o.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ecrit(v: V) -> String {
        let mut s = String::new();
        v.ecrire(&mut s);
        s
    }

    #[test]
    fn valeurs() {
        assert_eq!(ecrit(V::Reel(5000.0)), "5000.");
        assert_eq!(ecrit(V::Reel(0.5)), "0.5");
        assert_eq!(ecrit(V::Reel(1e-5)), "1.E-5");
        assert_eq!(ecrit(t("L'entrée")), "'L''entr\\X2\\00E9\\X0\\e'");
        assert_eq!(ecrit(V::Enum("MILLI")), ".MILLI.");
        assert_eq!(ecrit(refs(&[1, 2])), "(#1,#2)");
        assert_eq!(
            ecrit(V::Type("IFCLABEL", Box::new(t("a")))),
            "IFCLABEL('a')"
        );
    }
}
