//! Lecteur STEP (ISO 10303-21) pour l'import IFC (S12.3) : en-tête, puis entités de la section
//! `DATA` rangées par numéro. Les erreurs donnent la ligne fautive (REQ-10).

use std::collections::HashMap;

/// Valeur d'un attribut lu.
#[derive(Debug, Clone, PartialEq)]
pub enum P {
    /// `$` : attribut absent.
    Null,
    /// `*` : attribut dérivé.
    Derived,
    Ref(u32),
    Str(String),
    /// Énumération `.VALEUR.` (sans les points).
    Enum(String),
    Real(f64),
    Int(i64),
    List(Vec<P>),
    /// Valeur typée `IFCLABEL('…')`.
    Typed(String, Box<P>),
}

impl P {
    pub fn as_ref(&self) -> Option<u32> {
        match self {
            P::Ref(r) => Some(*r),
            _ => None,
        }
    }

    /// Nombre (réel ou entier, éventuellement typé).
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            P::Real(x) => Some(*x),
            P::Int(i) => Some(*i as f64),
            P::Typed(_, v) => v.as_f64(),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            P::Str(s) => Some(s),
            P::Typed(_, v) => v.as_str(),
            _ => None,
        }
    }

    pub fn as_enum(&self) -> Option<&str> {
        match self {
            P::Enum(e) => Some(e),
            _ => None,
        }
    }

    pub fn as_list(&self) -> &[P] {
        match self {
            P::List(l) => l,
            _ => &[],
        }
    }

    /// Références d'une liste.
    pub fn refs(&self) -> Vec<u32> {
        self.as_list().iter().filter_map(P::as_ref).collect()
    }

    /// Nombres d'une liste.
    pub fn reals(&self) -> Vec<f64> {
        self.as_list().iter().filter_map(P::as_f64).collect()
    }
}

/// Entité `#n=NOM(attributs);`.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    /// Nom en majuscules (`IFCWALL`) ; vide pour une instance complexe `#n=(A()B());`.
    pub name: String,
    pub args: Vec<P>,
    /// Ligne de l'entité dans le fichier (à partir de 1).
    pub line: usize,
}

impl Entity {
    /// Attribut `i`, `Null` s'il manque.
    pub fn arg(&self, i: usize) -> &P {
        static NULL: P = P::Null;
        self.args.get(i).unwrap_or(&NULL)
    }
}

/// Fichier lu.
#[derive(Debug, Clone, Default)]
pub struct File {
    /// Schémas déclarés par `FILE_SCHEMA`, en majuscules.
    pub schemas: Vec<String>,
    pub entities: HashMap<u32, Entity>,
}

impl File {
    pub fn get(&self, id: u32) -> Option<&Entity> {
        self.entities.get(&id)
    }

    /// Entité `id` si elle est de la classe `name`.
    pub fn get_as(&self, id: u32, name: &str) -> Option<&Entity> {
        self.get(id).filter(|e| e.name == name)
    }

    /// Entités de la classe `name`, par numéro croissant.
    pub fn all(&self, name: &str) -> Vec<(u32, &Entity)> {
        let mut v: Vec<(u32, &Entity)> = self
            .entities
            .iter()
            .filter(|(_, e)| e.name == name)
            .map(|(k, e)| (*k, e))
            .collect();
        v.sort_by_key(|(k, _)| *k);
        v
    }
}

/// Erreur de lecture : ligne fautive et cause.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub line: usize,
    pub detail: String,
}

struct Lexer<'a> {
    b: &'a [u8],
    i: usize,
    line: usize,
}

impl<'a> Lexer<'a> {
    fn err<T>(&self, detail: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError {
            line: self.line,
            detail: detail.into(),
        })
    }

    /// Passe les blancs et les commentaires `/* … */`.
    fn skip(&mut self) -> Result<(), ParseError> {
        loop {
            match self.b.get(self.i) {
                Some(b'\n') => {
                    self.line += 1;
                    self.i += 1;
                }
                Some(c) if c.is_ascii_whitespace() => self.i += 1,
                Some(b'/') if self.b.get(self.i + 1) == Some(&b'*') => {
                    let start = self.line;
                    self.i += 2;
                    loop {
                        match self.b.get(self.i) {
                            None => {
                                return Err(ParseError {
                                    line: start,
                                    detail: "unterminated_comment".into(),
                                })
                            }
                            Some(b'*') if self.b.get(self.i + 1) == Some(&b'/') => {
                                self.i += 2;
                                break;
                            }
                            Some(b'\n') => {
                                self.line += 1;
                                self.i += 1;
                            }
                            _ => self.i += 1,
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn peek(&mut self) -> Result<Option<u8>, ParseError> {
        self.skip()?;
        Ok(self.b.get(self.i).copied())
    }

    fn expect(&mut self, c: u8) -> Result<(), ParseError> {
        match self.peek()? {
            Some(x) if x == c => {
                self.i += 1;
                Ok(())
            }
            Some(x) => self.err(format!("expected '{}', found '{}'", c as char, x as char)),
            None => self.err(format!("unexpected_end, expected '{}'", c as char)),
        }
    }

    /// Mot-clé (lettres, chiffres, `_`, `-`).
    fn keyword(&mut self) -> Result<String, ParseError> {
        self.skip()?;
        let s = self.i;
        while self
            .b
            .get(self.i)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
        {
            self.i += 1;
        }
        if s == self.i {
            return self.err("expected_keyword");
        }
        Ok(String::from_utf8_lossy(&self.b[s..self.i]).to_ascii_uppercase())
    }

    fn string(&mut self) -> Result<String, ParseError> {
        let start = self.line;
        self.i += 1; // apostrophe ouvrante
        let mut raw: Vec<u8> = Vec::new();
        loop {
            match self.b.get(self.i) {
                None => {
                    return Err(ParseError {
                        line: start,
                        detail: "unterminated_string".into(),
                    })
                }
                Some(b'\'') if self.b.get(self.i + 1) == Some(&b'\'') => {
                    raw.push(b'\'');
                    self.i += 2;
                }
                Some(b'\'') => {
                    self.i += 1;
                    break;
                }
                Some(c) => {
                    if *c == b'\n' {
                        self.line += 1;
                    }
                    raw.push(*c);
                    self.i += 1;
                }
            }
        }
        Ok(decode(&raw))
    }

    fn number(&mut self) -> Result<P, ParseError> {
        let s = self.i;
        if matches!(self.b.get(self.i), Some(b'+' | b'-')) {
            self.i += 1;
        }
        let mut real = false;
        while let Some(c) = self.b.get(self.i) {
            match c {
                b'0'..=b'9' => {}
                b'.' | b'E' | b'e' => real = true,
                b'+' | b'-' if matches!(self.b[self.i - 1], b'E' | b'e') => {}
                _ => break,
            }
            self.i += 1;
        }
        let t = std::str::from_utf8(&self.b[s..self.i]).unwrap_or("");
        if real {
            // `1.` et `1.E3` sont admis par la norme.
            let t = t.replace(".E", ".0E").replace(".e", ".0e");
            let t = if t.ends_with('.') { format!("{t}0") } else { t };
            match t.parse::<f64>() {
                Ok(x) => Ok(P::Real(x)),
                Err(_) => self.err(format!("invalid_number '{t}'")),
            }
        } else {
            match t.parse::<i64>() {
                Ok(x) => Ok(P::Int(x)),
                Err(_) => self.err(format!("invalid_number '{t}'")),
            }
        }
    }

    fn value(&mut self) -> Result<P, ParseError> {
        match self.peek()? {
            None => self.err("unexpected_end"),
            Some(b'$') => {
                self.i += 1;
                Ok(P::Null)
            }
            Some(b'*') => {
                self.i += 1;
                Ok(P::Derived)
            }
            Some(b'#') => {
                self.i += 1;
                let s = self.i;
                while self.b.get(self.i).is_some_and(u8::is_ascii_digit) {
                    self.i += 1;
                }
                match std::str::from_utf8(&self.b[s..self.i])
                    .ok()
                    .and_then(|t| t.parse().ok())
                {
                    Some(n) => Ok(P::Ref(n)),
                    None => self.err("invalid_reference"),
                }
            }
            Some(b'\'') => Ok(P::Str(self.string()?)),
            Some(b'"') => {
                // Binaire : gardé en texte hexadécimal.
                self.i += 1;
                let s = self.i;
                while self.b.get(self.i).is_some_and(|c| *c != b'"') {
                    self.i += 1;
                }
                if self.i >= self.b.len() {
                    return self.err("unterminated_binary");
                }
                let t = String::from_utf8_lossy(&self.b[s..self.i]).into_owned();
                self.i += 1;
                Ok(P::Str(t))
            }
            Some(b'.') => {
                self.i += 1;
                let s = self.i;
                while self
                    .b
                    .get(self.i)
                    .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
                {
                    self.i += 1;
                }
                let t = String::from_utf8_lossy(&self.b[s..self.i]).to_ascii_uppercase();
                self.expect(b'.')?;
                Ok(P::Enum(t))
            }
            Some(b'(') => Ok(P::List(self.list()?)),
            Some(c) if c == b'+' || c == b'-' || c.is_ascii_digit() => self.number(),
            Some(c) if c.is_ascii_alphabetic() => {
                let name = self.keyword()?;
                let args = self.list()?;
                let inner = match args.len() {
                    1 => args.into_iter().next().unwrap_or(P::Null),
                    _ => P::List(args),
                };
                Ok(P::Typed(name, Box::new(inner)))
            }
            Some(c) => self.err(format!("unexpected '{}'", c as char)),
        }
    }

    /// Liste `( v, v, … )`.
    fn list(&mut self) -> Result<Vec<P>, ParseError> {
        self.expect(b'(')?;
        let mut out = Vec::new();
        if self.peek()? == Some(b')') {
            self.i += 1;
            return Ok(out);
        }
        loop {
            out.push(self.value()?);
            match self.peek()? {
                Some(b',') => self.i += 1,
                Some(b')') => {
                    self.i += 1;
                    return Ok(out);
                }
                Some(c) => return self.err(format!("unexpected_char '{}'", c as char)),
                None => return self.err("unexpected_end"),
            }
        }
    }

    /// Avance jusqu'au `;` qui termine l'enregistrement courant (hors chaînes).
    fn skip_record(&mut self) -> Result<(), ParseError> {
        loop {
            match self.peek()? {
                None => return self.err("unexpected_end"),
                Some(b';') => {
                    self.i += 1;
                    return Ok(());
                }
                Some(b'\'') => {
                    self.string()?;
                }
                Some(_) => self.i += 1,
            }
        }
    }
}

/// Décode une chaîne STEP : `\\`, `\X2\…\X0\` (UTF-16), `\X4\…\X0\` (UTF-32), `\X\hh`
/// (ISO 8859-1), `\S\c` (caractère + 128) ; les directives `\P?\` sont ignorées.
fn decode(raw: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    let hex = |s: &[u8]| u32::from_str_radix(std::str::from_utf8(s).unwrap_or("x"), 16).ok();
    while i < raw.len() {
        let rest = &raw[i..];
        if rest.starts_with(b"\\\\") {
            out.push('\\');
            i += 2;
        } else if rest.starts_with(b"\\X2\\") || rest.starts_with(b"\\X4\\") {
            let width = if rest[2] == b'2' { 4 } else { 8 };
            let mut j = i + 4;
            let mut units: Vec<u16> = Vec::new();
            while j + width <= raw.len() && !raw[j..].starts_with(b"\\X0\\") {
                match hex(&raw[j..j + width]) {
                    Some(v) if width == 4 => units.push(v as u16),
                    Some(v) => {
                        let mut buf = [0u16; 2];
                        if let Some(c) = char::from_u32(v) {
                            units.extend_from_slice(c.encode_utf16(&mut buf));
                        }
                    }
                    None => break,
                }
                j += width;
            }
            out.push_str(&String::from_utf16_lossy(&units));
            i = if raw[j..].starts_with(b"\\X0\\") {
                j + 4
            } else {
                j
            };
        } else if rest.starts_with(b"\\X\\") && rest.len() >= 5 {
            match hex(&rest[3..5]).and_then(char::from_u32) {
                Some(c) => out.push(c),
                None => out.push('?'),
            }
            i += 5;
        } else if rest.starts_with(b"\\S\\") && rest.len() >= 4 {
            out.push(char::from_u32(rest[3] as u32 + 128).unwrap_or('?'));
            i += 4;
        } else if rest.starts_with(b"\\P") && rest.len() >= 4 && rest[3] == b'\\' {
            i += 4;
        } else {
            // Octets bruts : UTF-8 toléré (fichiers non conformes mais courants).
            let end = raw[i..]
                .iter()
                .position(|c| *c == b'\\')
                .map_or(raw.len(), |p| if p == 0 { i + 1 } else { i + p });
            out.push_str(&String::from_utf8_lossy(&raw[i..end]));
            i = end;
        }
    }
    out
}

/// Lit un fichier STEP complet.
pub fn parse(bytes: &[u8]) -> Result<File, ParseError> {
    let mut lx = Lexer {
        b: bytes,
        i: 0,
        line: 1,
    };
    // Marque d'ordre des octets éventuelle.
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        lx.i = 3;
    }
    if lx.keyword().ok().as_deref() != Some("ISO-10303-21") {
        return lx.err("not_step");
    }
    lx.expect(b';')?;
    let mut file = File::default();
    let mut data = false;
    let mut ended = false;
    while let Some(c) = lx.peek()? {
        if c == b'#' {
            if !data {
                return lx.err("entity_outside_data");
            }
            let line = lx.line;
            let id = match lx.value()? {
                P::Ref(n) => n,
                _ => return lx.err("invalid_reference"),
            };
            lx.expect(b'=')?;
            let entity = if lx.peek()? == Some(b'(') {
                // Instance complexe : gardée sans attributs.
                lx.skip_record()?;
                Entity {
                    name: String::new(),
                    args: Vec::new(),
                    line,
                }
            } else {
                let name = lx.keyword()?;
                let args = lx.list()?;
                lx.expect(b';')?;
                Entity { name, args, line }
            };
            if file.entities.insert(id, entity).is_some() {
                return Err(ParseError {
                    line,
                    detail: format!("duplicate #{id}"),
                });
            }
            continue;
        }
        let kw = lx.keyword()?;
        match kw.as_str() {
            "HEADER" => lx.expect(b';')?,
            "DATA" => {
                // `DATA('nom', ('schéma'));` admis (édition 3).
                if lx.peek()? == Some(b'(') {
                    lx.list()?;
                }
                lx.expect(b';')?;
                data = true;
            }
            "ENDSEC" => {
                lx.expect(b';')?;
                data = false;
            }
            "END-ISO-10303-21" => {
                lx.expect(b';')?;
                ended = true;
                break;
            }
            "FILE_SCHEMA" => {
                let args = lx.list()?;
                lx.expect(b';')?;
                file.schemas = args
                    .first()
                    .map(|v| {
                        v.as_list()
                            .iter()
                            .filter_map(|s| s.as_str())
                            .map(|s| s.trim().to_ascii_uppercase())
                            .collect()
                    })
                    .unwrap_or_default();
            }
            _ => {
                lx.list()?;
                lx.expect(b';')?;
            }
        }
    }
    if !ended {
        return lx.err("truncated");
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap(data: &str) -> String {
        format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('a','b',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n{data}\nENDSEC;\nEND-ISO-10303-21;\n"
        )
    }

    #[test]
    fn valeurs() {
        let f = parse(
            wrap("#1=IFCX('l''\\X2\\00E9\\X0\\t\\X\\E9',$,*,.T.,(1.,-2.5E-1,3),#2,IFCLABEL('x'),1.E3);\n/* c */#2=IFCY(());")
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(f.schemas, vec!["IFC4"]);
        let e = f.get(1).unwrap();
        assert_eq!(e.name, "IFCX");
        assert_eq!(e.line, 8);
        assert_eq!(e.arg(0).as_str(), Some("l'été"));
        assert_eq!(e.arg(1), &P::Null);
        assert_eq!(e.arg(2), &P::Derived);
        assert_eq!(e.arg(3).as_enum(), Some("T"));
        assert_eq!(e.arg(4).reals(), vec![1.0, -0.25, 3.0]);
        assert_eq!(e.arg(5).as_ref(), Some(2));
        assert_eq!(e.arg(6).as_str(), Some("x"));
        assert_eq!(e.arg(7).as_f64(), Some(1000.0));
        assert_eq!(f.get(2).unwrap().arg(0), &P::List(vec![]));
    }

    #[test]
    fn fichier_tronque_ligne_fautive() {
        let t = wrap("#1=IFCX(1);\n#2=IFCY('abc");
        let cut = &t[..t.find("abc").unwrap() + 3];
        let e = parse(cut.as_bytes()).unwrap_err();
        assert_eq!(e.line, 9);
        let e = parse(b"ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=IFCX(1);\n").unwrap_err();
        assert_eq!(e.detail, "truncated");
        let e = parse(b"bonjour").unwrap_err();
        assert_eq!(e.detail, "not_step");
        let e = parse(wrap("#1=IFCX(1;").as_bytes()).unwrap_err();
        assert_eq!(e.line, 8);
    }
}
