//! Valeur d'un texte de cote (S13.1/REQ-03).
//!
//! Écritures reconnues :
//! - nombre décimal sans unité : mètres (« 4,25 », « 4.25 », « 0,90 ») ;
//! - nombre suivi d'une unité : « 425 cm », « 4250 mm », « 4,25 m » ;
//! - exposant d'un demi-centimètre ou d'un millimètre à la française : « 2,50⁵ » = 2,505 m ;
//! - entier sans unité (« 425 ») : ambigu (centimètres ou millimètres selon le plan), valeur
//!   absente : l'agent tranche avec l'échelle du fond.

/// Valeur en mm du texte de cote `text`, si elle se lit sans ambiguïté.
pub fn parse_dimension(text: &str) -> Option<f64> {
    let t: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '\u{a0}' | '\u{202f}'))
        .collect();
    if t.is_empty() {
        return None;
    }
    // Exposants (chiffre final écrit en exposant).
    let sup = |c: char| -> Option<u32> {
        match c {
            '⁰' => Some(0),
            '¹' => Some(1),
            '²' => Some(2),
            '³' => Some(3),
            '⁴' => Some(4),
            '⁵' => Some(5),
            '⁶' => Some(6),
            '⁷' => Some(7),
            '⁸' => Some(8),
            '⁹' => Some(9),
            _ => None,
        }
    };
    let lower = t.to_lowercase();
    let (body, unit) = if let Some(b) = lower.strip_suffix("mm") {
        (b.to_owned(), Some(1.0))
    } else if let Some(b) = lower.strip_suffix("cm") {
        (b.to_owned(), Some(10.0))
    } else if let Some(b) = lower.strip_suffix('m') {
        (b.to_owned(), Some(1000.0))
    } else {
        (lower, None)
    };
    let mut digits = String::new();
    let mut exponent: Option<u32> = None;
    let mut decimals: Option<usize> = None;
    for c in body.chars() {
        if let Some(e) = sup(c) {
            if exponent.is_some() {
                return None;
            }
            exponent = Some(e);
        } else if exponent.is_some() {
            return None;
        } else if c.is_ascii_digit() {
            digits.push(c);
            if let Some(d) = decimals.as_mut() {
                *d += 1;
            }
        } else if (c == ',' || c == '.') && decimals.is_none() && !digits.is_empty() {
            digits.push('.');
            decimals = Some(0);
        } else {
            return None;
        }
    }
    if digits.is_empty() || digits.ends_with('.') {
        return None;
    }
    let mut value: f64 = digits.parse().ok()?;
    let unit = match unit {
        Some(u) => u,
        // Sans unité : décimal = mètres ; entier = ambigu.
        None if decimals.is_some() => 1000.0,
        None => return None,
    };
    if let Some(e) = exponent {
        // L'exposant prolonge la dernière décimale.
        let places = decimals.unwrap_or(0) as i32 + 1;
        value += f64::from(e) / 10f64.powi(places);
    }
    let mm = value * unit;
    (mm > 0.0).then(|| (mm * 1000.0).round() / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::parse_dimension as p;

    #[test]
    fn ecritures() {
        assert_eq!(p("4,25"), Some(4250.0));
        assert_eq!(p("4.25"), Some(4250.0));
        assert_eq!(p(" 0,90 "), Some(900.0));
        assert_eq!(p("425 cm"), Some(4250.0));
        assert_eq!(p("4250mm"), Some(4250.0));
        assert_eq!(p("4,25 m"), Some(4250.0));
        assert_eq!(p("2,50⁵"), Some(2505.0));
        assert_eq!(p("425"), None);
        assert_eq!(p("Séjour"), None);
        assert_eq!(p("4,25,1"), None);
        assert_eq!(p(""), None);
    }
}
