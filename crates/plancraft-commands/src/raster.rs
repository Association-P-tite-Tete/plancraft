//! Petit rastériseur logiciel (S14.21) : polygones remplis et traits, lissés par
//! sur-échantillonnage, image RGBA encodée en PNG. Sert aux vignettes de la bibliothèque, qui
//! doivent sortir pareilles sur toute machine, carte graphique ou non, et dans le navigateur.

/// Sur-échantillonnage par axe : 4 × 4 points par pixel.
const SS: usize = 4;

/// Forme à peindre, en pixels de l'image.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub points: Vec<[f64; 2]>,
    /// Contour fermé (polygone) ou ouvert (ligne brisée, jamais remplie).
    pub closed: bool,
    pub fill: Option<[u8; 4]>,
    /// Couleur et épaisseur du trait, en pixels.
    pub stroke: Option<([u8; 4], f64)>,
}

/// Image RGBA 8 bits, fond transparent.
pub struct Canvas {
    /// Largeur, en pixels.
    pub size: usize,
    /// Hauteur, en pixels (égale à la largeur pour une vignette carrée).
    pub height: usize,
    /// Couleurs prémultipliées, en flottants.
    px: Vec<[f32; 4]>,
}

impl Canvas {
    pub fn new(size: usize) -> Self {
        Self::sized(size, size)
    }

    /// Image de `width` × `height` pixels (vignette de projet, S25.1).
    pub fn sized(width: usize, height: usize) -> Self {
        Self {
            size: width,
            height,
            px: vec![[0.0; 4]; width * height],
        }
    }

    /// Peint la forme : remplissage puis trait.
    pub fn draw(&mut self, s: &Shape) {
        if s.points.len() < 2 {
            return;
        }
        if let (Some(c), true) = (s.fill, s.closed && s.points.len() >= 3) {
            let mask = self.mask(std::slice::from_ref(&s.points));
            self.paint(&mask, c);
        }
        if let Some((c, w)) = s.stroke {
            let mut pieces = Vec::new();
            let n = s.points.len();
            let segs = if s.closed { n } else { n - 1 };
            for i in 0..segs {
                let (a, b) = (s.points[i], s.points[(i + 1) % n]);
                pieces.push(segment(a, b, w / 2.0));
            }
            for p in &s.points {
                pieces.push(disc(*p, w / 2.0));
            }
            let mask = self.mask(&pieces);
            self.paint(&mask, c);
        }
    }

    /// Couverture (0 à SS²) de chaque pixel par l'union des polygones (pair-impair chacun).
    fn mask(&self, polys: &[Vec<[f64; 2]>]) -> Vec<u8> {
        let n = self.size * SS;
        let rows = self.height * SS;
        let mut hit = vec![false; n * rows];
        for poly in polys {
            if poly.len() < 3 {
                continue;
            }
            let (mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY);
            for p in poly {
                y0 = y0.min(p[1]);
                y1 = y1.max(p[1]);
            }
            let r0 = ((y0 * SS as f64).floor().max(0.0)) as usize;
            let r1 = ((y1 * SS as f64).ceil().max(0.0) as usize).min(rows);
            let mut xs = Vec::new();
            for r in r0..r1 {
                let y = (r as f64 + 0.5) / SS as f64;
                xs.clear();
                for i in 0..poly.len() {
                    let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                    if (a[1] <= y) != (b[1] <= y) {
                        xs.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                    }
                }
                xs.sort_by(f64::total_cmp);
                for pair in xs.chunks_exact(2) {
                    let c0 = ((pair[0] * SS as f64 - 0.5).ceil().max(0.0)) as usize;
                    let c1 =
                        ((pair[1] * SS as f64 - 0.5).floor() + 1.0).clamp(0.0, n as f64) as usize;
                    for c in c0..c1.max(c0) {
                        hit[r * n + c] = true;
                    }
                }
            }
        }
        let mut cov = vec![0u8; self.size * self.height];
        for (i, h) in hit.iter().enumerate() {
            if *h {
                let (r, c) = (i / n, i % n);
                cov[(r / SS) * self.size + c / SS] += 1;
            }
        }
        cov
    }

    /// Compose la couleur `c` selon la couverture (« par-dessus »).
    fn paint(&mut self, cov: &[u8], c: [u8; 4]) {
        let full = (SS * SS) as f32;
        for (p, k) in self.px.iter_mut().zip(cov) {
            if *k == 0 {
                continue;
            }
            let a = f32::from(c[3]) / 255.0 * f32::from(*k) / full;
            for i in 0..3 {
                p[i] = f32::from(c[i]) / 255.0 * a + p[i] * (1.0 - a);
            }
            p[3] = a + p[3] * (1.0 - a);
        }
    }

    /// Pixels RGBA 8 bits (non prémultipliés).
    pub fn rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.px.len() * 4);
        for p in &self.px {
            let a = p[3];
            let un = |v: f32| {
                if a > 0.0 {
                    (v / a * 255.0).round().clamp(0.0, 255.0) as u8
                } else {
                    0
                }
            };
            out.extend([un(p[0]), un(p[1]), un(p[2]), (a * 255.0).round() as u8]);
        }
        out
    }

    /// Image encodée en PNG.
    pub fn png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, self.size as u32, self.height as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().expect("en-tête PNG");
            w.write_image_data(&self.rgba()).expect("données PNG");
        }
        out
    }
}

/// Rectangle épais d'un segment (demi-épaisseur `h`).
fn segment(a: [f64; 2], b: [f64; 2], h: f64) -> Vec<[f64; 2]> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dy);
    if l < 1e-9 {
        return disc(a, h);
    }
    let (nx, ny) = (-dy / l * h, dx / l * h);
    vec![
        [a[0] + nx, a[1] + ny],
        [b[0] + nx, b[1] + ny],
        [b[0] - nx, b[1] - ny],
        [a[0] - nx, a[1] - ny],
    ]
}

/// Disque (polygone à 16 côtés) : raccords et bouts arrondis.
fn disc(c: [f64; 2], r: f64) -> Vec<[f64; 2]> {
    ellipse(c, [r, r], 16)
}

/// Ellipse d'axes parallèles aux axes de l'image, en `n` côtés.
pub fn ellipse(c: [f64; 2], r: [f64; 2], n: usize) -> Vec<[f64; 2]> {
    (0..n)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / n as f64;
            [c[0] + r[0] * a.cos(), c[1] + r[1] * a.sin()]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carre_plein_et_bords_lisses() {
        let mut cv = Canvas::new(8);
        cv.draw(&Shape {
            points: vec![[2.0, 2.0], [6.0, 2.0], [6.0, 6.0], [2.0, 6.0]],
            closed: true,
            fill: Some([255, 0, 0, 255]),
            stroke: None,
        });
        let px = cv.rgba();
        let at = |x: usize, y: usize| &px[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
        assert_eq!(at(3, 3), [255, 0, 0, 255]);
        assert_eq!(at(0, 0)[3], 0);
        // Demi-pixel couvert : alpha moitié.
        let mut cv = Canvas::new(4);
        cv.draw(&Shape {
            points: vec![[0.0, 0.0], [1.5, 0.0], [1.5, 4.0], [0.0, 4.0]],
            closed: true,
            fill: Some([0, 0, 0, 255]),
            stroke: None,
        });
        assert_eq!(cv.rgba()[4 + 3], 128);
        assert!(cv.png().starts_with(&[0x89, b'P', b'N', b'G']));
    }
}
