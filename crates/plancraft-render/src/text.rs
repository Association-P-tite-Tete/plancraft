//! Police à traits pour les textes des dessins (noms des repères, altitudes, cotes).
//!
//! Dessinée par le projet (INV-4) : capitales, chiffres et quelques signes, en traits droits
//! sur une grille de 4 × 6 ; les minuscules s'écrivent en capitales et les lettres accentuées
//! sans leur accent. Les textes deviennent des lignes brisées de la scène : ils suivent le zoom
//! et s'impriment en vectoriel.

use crate::scene::Point;

/// Hauteur des capitales dans la grille.
const CAP: f64 = 6.0;
/// Avance d'un caractère, en hauteurs de capitale.
pub const ADVANCE: f64 = plancraft_geom::dimension::TEXT_ADVANCE;

/// Traits d'un caractère, sur la grille 4 × 6 (origine en bas à gauche).
fn glyph(c: char) -> &'static [&'static [(f64, f64)]] {
    match c {
        'A' => &[&[(0., 0.), (2., 6.), (4., 0.)], &[(0.7, 2.), (3.3, 2.)]],
        'B' => &[&[
            (0., 0.),
            (0., 6.),
            (3., 6.),
            (4., 5.),
            (4., 4.),
            (3., 3.),
            (0., 3.),
            (3., 3.),
            (4., 2.),
            (4., 1.),
            (3., 0.),
            (0., 0.),
        ]],
        'C' => &[&[
            (4., 5.),
            (3., 6.),
            (1., 6.),
            (0., 5.),
            (0., 1.),
            (1., 0.),
            (3., 0.),
            (4., 1.),
        ]],
        'D' => &[&[
            (0., 0.),
            (0., 6.),
            (2.5, 6.),
            (4., 4.5),
            (4., 1.5),
            (2.5, 0.),
            (0., 0.),
        ]],
        'E' => &[
            &[(4., 6.), (0., 6.), (0., 0.), (4., 0.)],
            &[(0., 3.), (3., 3.)],
        ],
        'F' => &[&[(4., 6.), (0., 6.), (0., 0.)], &[(0., 3.), (3., 3.)]],
        'G' => &[&[
            (4., 5.),
            (3., 6.),
            (1., 6.),
            (0., 5.),
            (0., 1.),
            (1., 0.),
            (3., 0.),
            (4., 1.),
            (4., 3.),
            (2., 3.),
        ]],
        'H' => &[
            &[(0., 0.), (0., 6.)],
            &[(4., 0.), (4., 6.)],
            &[(0., 3.), (4., 3.)],
        ],
        'I' => &[
            &[(1., 6.), (3., 6.)],
            &[(2., 6.), (2., 0.)],
            &[(1., 0.), (3., 0.)],
        ],
        'J' => &[&[(4., 6.), (4., 1.), (3., 0.), (1., 0.), (0., 1.)]],
        'K' => &[
            &[(0., 0.), (0., 6.)],
            &[(4., 6.), (0., 2.)],
            &[(1.3, 3.3), (4., 0.)],
        ],
        'L' => &[&[(0., 6.), (0., 0.), (4., 0.)]],
        'M' => &[&[(0., 0.), (0., 6.), (2., 3.), (4., 6.), (4., 0.)]],
        'N' => &[&[(0., 0.), (0., 6.), (4., 0.), (4., 6.)]],
        'O' => &[&[
            (1., 0.),
            (0., 1.),
            (0., 5.),
            (1., 6.),
            (3., 6.),
            (4., 5.),
            (4., 1.),
            (3., 0.),
            (1., 0.),
        ]],
        'P' => &[&[
            (0., 0.),
            (0., 6.),
            (3., 6.),
            (4., 5.),
            (4., 4.),
            (3., 3.),
            (0., 3.),
        ]],
        'Q' => &[
            &[
                (1., 0.),
                (0., 1.),
                (0., 5.),
                (1., 6.),
                (3., 6.),
                (4., 5.),
                (4., 1.),
                (3., 0.),
                (1., 0.),
            ],
            &[(2.5, 1.5), (4., 0.)],
        ],
        'R' => &[
            &[
                (0., 0.),
                (0., 6.),
                (3., 6.),
                (4., 5.),
                (4., 4.),
                (3., 3.),
                (0., 3.),
            ],
            &[(2., 3.), (4., 0.)],
        ],
        'S' => &[&[
            (4., 5.),
            (3., 6.),
            (1., 6.),
            (0., 5.),
            (0., 4.),
            (1., 3.),
            (3., 3.),
            (4., 2.),
            (4., 1.),
            (3., 0.),
            (1., 0.),
            (0., 1.),
        ]],
        'T' => &[&[(0., 6.), (4., 6.)], &[(2., 6.), (2., 0.)]],
        'U' => &[&[(0., 6.), (0., 1.), (1., 0.), (3., 0.), (4., 1.), (4., 6.)]],
        'V' => &[&[(0., 6.), (2., 0.), (4., 6.)]],
        'W' => &[&[(0., 6.), (1., 0.), (2., 4.), (3., 0.), (4., 6.)]],
        'X' => &[&[(0., 0.), (4., 6.)], &[(0., 6.), (4., 0.)]],
        'Y' => &[&[(0., 6.), (2., 3.), (4., 6.)], &[(2., 3.), (2., 0.)]],
        'Z' => &[&[(0., 6.), (4., 6.), (0., 0.), (4., 0.)]],
        '0' => &[
            &[
                (1., 0.),
                (0., 1.),
                (0., 5.),
                (1., 6.),
                (3., 6.),
                (4., 5.),
                (4., 1.),
                (3., 0.),
                (1., 0.),
            ],
            &[(0.5, 1.), (3.5, 5.)],
        ],
        '1' => &[&[(1., 5.), (2., 6.), (2., 0.)], &[(1., 0.), (3., 0.)]],
        '2' => &[&[
            (0., 5.),
            (1., 6.),
            (3., 6.),
            (4., 5.),
            (4., 4.),
            (0., 0.),
            (4., 0.),
        ]],
        '3' => &[
            &[(0., 5.), (1., 6.), (3., 6.), (4., 5.), (4., 4.), (3., 3.)],
            &[
                (1.5, 3.),
                (3., 3.),
                (4., 2.),
                (4., 1.),
                (3., 0.),
                (1., 0.),
                (0., 1.),
            ],
        ],
        '4' => &[&[(3., 0.), (3., 6.), (0., 2.), (4., 2.)]],
        '5' => &[&[
            (4., 6.),
            (0., 6.),
            (0., 3.5),
            (3., 3.5),
            (4., 2.5),
            (4., 1.),
            (3., 0.),
            (1., 0.),
            (0., 1.),
        ]],
        '6' => &[&[
            (4., 5.),
            (3., 6.),
            (1., 6.),
            (0., 5.),
            (0., 1.),
            (1., 0.),
            (3., 0.),
            (4., 1.),
            (4., 2.5),
            (3., 3.5),
            (0., 3.5),
        ]],
        '7' => &[&[(0., 6.), (4., 6.), (1.5, 0.)]],
        '8' => &[&[
            (1., 3.),
            (0., 4.),
            (0., 5.),
            (1., 6.),
            (3., 6.),
            (4., 5.),
            (4., 4.),
            (3., 3.),
            (1., 3.),
            (0., 2.),
            (0., 1.),
            (1., 0.),
            (3., 0.),
            (4., 1.),
            (4., 2.),
            (3., 3.),
        ]],
        '9' => &[&[
            (0., 1.),
            (1., 0.),
            (3., 0.),
            (4., 1.),
            (4., 5.),
            (3., 6.),
            (1., 6.),
            (0., 5.),
            (0., 3.5),
            (1., 2.5),
            (4., 2.5),
        ]],
        '+' => &[&[(0.5, 3.), (3.5, 3.)], &[(2., 1.5), (2., 4.5)]],
        '-' => &[&[(0.5, 3.), (3.5, 3.)]],
        '=' => &[&[(0.5, 2.2), (3.5, 2.2)], &[(0.5, 3.8), (3.5, 3.8)]],
        '–' => &[&[(0., 3.), (4., 3.)]],
        '²' => &[&[
            (1., 5.5),
            (1.5, 6.),
            (2.5, 6.),
            (3., 5.5),
            (3., 5.),
            (1., 3.5),
            (3., 3.5),
        ]],
        '±' => &[
            &[(0.5, 3.5), (3.5, 3.5)],
            &[(2., 2.), (2., 5.)],
            &[(0.5, 0.5), (3.5, 0.5)],
        ],
        ',' => &[&[(2., 0.5), (2., 0.), (1.4, -1.)]],
        '.' => &[&[(1.8, 0.), (2.2, 0.), (2.2, 0.4), (1.8, 0.4), (1.8, 0.)]],
        ':' => &[
            &[(1.8, 0.), (2.2, 0.), (2.2, 0.4), (1.8, 0.4), (1.8, 0.)],
            &[(1.8, 3.), (2.2, 3.), (2.2, 3.4), (1.8, 3.4), (1.8, 3.)],
        ],
        '/' => &[&[(0.5, 0.), (3.5, 6.)]],
        '×' | '*' => &[&[(0.8, 1.5), (3.2, 4.5)], &[(0.8, 4.5), (3.2, 1.5)]],
        '(' => &[&[(2.5, 6.5), (1.5, 5.), (1.5, 1.), (2.5, -0.5)]],
        ')' => &[&[(1.5, 6.5), (2.5, 5.), (2.5, 1.), (1.5, -0.5)]],
        '\'' => &[&[(2., 6.), (2., 4.5)]],
        '°' => &[&[(1.5, 6.), (2.5, 6.), (2.5, 5.), (1.5, 5.), (1.5, 6.)]],
        '%' => &[
            &[(0.5, 0.), (3.5, 6.)],
            &[(0.5, 6.), (1.5, 6.), (1.5, 5.), (0.5, 5.), (0.5, 6.)],
            &[(2.5, 1.), (3.5, 1.), (3.5, 0.), (2.5, 0.), (2.5, 1.)],
        ],
        _ => &[],
    }
}

/// Caractère dessinable : capitale sans accent.
fn base(c: char) -> char {
    let c = match c {
        'à' | 'â' | 'ä' | 'À' | 'Â' | 'Ä' => 'A',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'î' | 'ï' | 'Î' | 'Ï' => 'I',
        'ô' | 'ö' | 'Ô' | 'Ö' => 'O',
        'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ç' | 'Ç' => 'C',
        c => c,
    };
    c.to_uppercase().next().unwrap_or(c)
}

/// Alignement horizontal d'un texte sur son point d'ancrage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Largeur d'un texte de hauteur `h`.
pub fn width(text: &str, h: f64) -> f64 {
    // Mesure partagée avec le placement des textes de cote (`plancraft-geom`).
    plancraft_geom::dimension::text_width(text, h)
}

/// Traits du texte `text`, de hauteur de capitale `h`, posé sur la ligne de base passant par
/// `at` et aligné selon `align`.
pub fn strokes(text: &str, at: Point, h: f64, align: Align) -> Vec<Vec<Point>> {
    let w = width(text, h);
    let x0 = match align {
        Align::Left => at[0],
        Align::Center => at[0] - w / 2.0,
        Align::Right => at[0] - w,
    };
    let k = h / CAP;
    let mut out = Vec::new();
    for (i, c) in text.chars().enumerate() {
        let ox = x0 + i as f64 * ADVANCE * h;
        for line in glyph(base(c)) {
            out.push(
                line.iter()
                    .map(|&(x, y)| [ox + x * k, at[1] + y * k])
                    .collect(),
            );
        }
    }
    out
}

/// Repère d'un texte posé (S11.3) : `[début de la ligne de base, fin de la ligne de base, haut
/// du début]`, pour le texte `text` de hauteur `h` posé comme par [`strokes`].
pub fn anchor_points(text: &str, at: Point, h: f64, align: Align) -> Vec<Point> {
    let w = width(text, h);
    let x0 = match align {
        Align::Left => at[0],
        Align::Center => at[0] - w / 2.0,
        Align::Right => at[0] - w,
    };
    vec![[x0, at[1]], [x0 + w, at[1]], [x0, at[1] + h]]
}

/// Traits d'un texte posé selon son repère `[début de la ligne de base, fin de la ligne de
/// base, haut du début]` (S07.3) : ceux de [`strokes`], tournés avec le repère. Le SVG s'en sert
/// pour reconnaître les traits à remplacer par le texte (S12.10).
pub fn placed_strokes(text: &str, anchor: &[Point]) -> Vec<Vec<Point>> {
    let [p0, p1, p2] = [anchor[0], anchor[1], anchor[2]];
    let h = (p2[0] - p0[0]).hypot(p2[1] - p0[1]);
    let w = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
    if h <= 0.0 || w <= 0.0 {
        return Vec::new();
    }
    let u = [(p1[0] - p0[0]) / w, (p1[1] - p0[1]) / w];
    let v = [(p2[0] - p0[0]) / h, (p2[1] - p0[1]) / h];
    strokes(text, [0.0, 0.0], h, Align::Left)
        .into_iter()
        .map(|line| {
            line.into_iter()
                .map(|[x, y]| [p0[0] + x * u[0] + y * v[0], p0[1] + x * u[1] + y * v[1]])
                .collect()
        })
        .collect()
}

/// Élément repère d'un texte (S11.3) : ne se dessine pas ; l'export PDF y écrit le texte
/// sélectionnable, par-dessus ses traits.
pub fn anchor_item(
    level: plancraft_model::ProjectId,
    object: plancraft_model::ProjectId,
    text: &str,
    points: Vec<Point>,
) -> crate::scene::Item {
    crate::scene::Item {
        object_id: object,
        level_id: level,
        category: TEXT_ANCHOR.into(),
        version: crate::model::fingerprint(&points) ^ text.len() as u64,
        shape: crate::scene::Shape::Polyline(points),
        layers: Vec::new(),
        stroke: false,
        text: Some(text.to_owned()),
    }
}

/// Catégorie des repères de texte.
pub const TEXT_ANCHOR: &str = "text_anchor";

/// Vrai si chaque caractère du texte (hors espace) a un dessin.
pub fn drawable(text: &str) -> bool {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .all(|c| !glyph(base(c)).is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_et_altitudes_dessinables() {
        for t in [
            "Façade nord",
            "Façade est",
            "Façade sud",
            "Façade ouest",
            "Élévation 12",
            "North elevation",
            "±0,00",
            "+2,70",
            "-2.50",
            "120 × 125 / all. 95",
            "20,00 m²",
            "Hab. 18.50 m²",
            "h 1,00–2,60 m",
        ] {
            assert!(drawable(t), "{t}");
        }
        assert!(!drawable("€"));
        // Largeur : n - 1 avances plus un caractère.
        assert!((width("AB", 6.0) - (0.85 * 6.0 + 4.0)).abs() < 1e-9);
        let s = strokes("A", [10.0, 0.0], 6.0, Align::Right);
        let xmax = s.iter().flatten().map(|p| p[0]).fold(f64::MIN, f64::max);
        assert!((xmax - 10.0).abs() < 1e-9);
    }
}
