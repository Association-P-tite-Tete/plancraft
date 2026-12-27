//! Hachures des parties coupées selon le matériau (REQ-03). Motifs créés par le projet,
//! d'après les conventions publiques du dessin de bâtiment (INV-4).

use crate::scene::Point;

/// Motif de hachure : lignes parallèles, espacement en mm papier (constant à toutes les échelles).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hatch {
    /// Angle des lignes en degrés, depuis l'axe x.
    pub angle_deg: f64,
    /// Espacement en mm papier.
    pub spacing_mm: f64,
    /// Deuxième série de lignes à angle droit.
    pub cross: bool,
    /// Couleur RGBA des lignes.
    pub color: [u8; 4],
}

/// Motif d'un matériau, `None` : couche sans hachure (enduit, plâtre).
pub fn pattern(material: &str) -> Option<Hatch> {
    let grey = [70, 70, 70, 255];
    match material {
        "masonry" => Some(Hatch {
            angle_deg: 45.0,
            spacing_mm: 1.5,
            cross: false,
            color: grey,
        }),
        "concrete" => Some(Hatch {
            angle_deg: 45.0,
            spacing_mm: 0.8,
            cross: true,
            color: grey,
        }),
        "insulation" => Some(Hatch {
            angle_deg: -45.0,
            spacing_mm: 0.7,
            cross: false,
            color: [110, 110, 110, 255],
        }),
        "wood" => Some(Hatch {
            angle_deg: 0.0,
            spacing_mm: 1.0,
            cross: false,
            color: grey,
        }),
        _ => None,
    }
}

fn rotate(p: Point, cos: f64, sin: f64) -> Point {
    [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos]
}

/// Segments d'une série de lignes à `angle_deg`, espacées de `spacing` mm du projet, coupées par
/// le polygone (règle pair-impair). Lignes calées sur l'origine du projet : deux polygones
/// voisins de même matériau ont des hachures continues.
pub fn lines(polygon: &[Point], angle_deg: f64, spacing: f64) -> Vec<[Point; 2]> {
    if polygon.len() < 3 || spacing <= 0.0 {
        return Vec::new();
    }
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    // Repère tourné où les lignes sont horizontales.
    let local: Vec<Point> = polygon.iter().map(|p| rotate(*p, cos, -sin)).collect();
    let (ymin, ymax) = local
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p[1]), b.max(p[1]))
        });
    let mut out = Vec::new();
    // Polygone démesuré : sans hachures, elles épuiseraient la mémoire.
    let count = (ymax - ymin) / spacing;
    if !count.is_finite() || count > crate::mesh::MAX_PATTERNS {
        return out;
    }
    let mut k = (ymin / spacing).ceil();
    let n = local.len();
    while k * spacing <= ymax {
        let y = k * spacing;
        let mut xs: Vec<f64> = (0..n)
            .filter_map(|i| {
                let (a, b) = (local[i], local[(i + 1) % n]);
                ((a[1] <= y) != (b[1] <= y))
                    .then(|| a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]))
            })
            .collect();
        xs.sort_by(f64::total_cmp);
        for pair in xs.chunks_exact(2) {
            out.push([
                rotate([pair[0], y], cos, sin),
                rotate([pair[1], y], cos, sin),
            ]);
        }
        k += 1.0;
    }
    out
}

/// Segments de hachure d'une couche pour un motif, à l'échelle `1:scale`.
pub fn segments(polygon: &[Point], h: &Hatch, scale: f64) -> Vec<[Point; 2]> {
    let spacing = h.spacing_mm * scale;
    let mut s = lines(polygon, h.angle_deg, spacing);
    if h.cross {
        s.extend(lines(polygon, h.angle_deg + 90.0, spacing));
    }
    s
}
