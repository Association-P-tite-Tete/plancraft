//! Détection de segments rectilignes (LSD).
//!
//! Implémentation originale, écrite d'après la description de l'algorithme dans la publication
//! R. Grompone von Gioi, J. Jakubowicz, J.-M. Morel, G. Randall, « LSD: a Line Segment
//! Detector », Image Processing On Line 2 (2012), p. 35-55
//! (<https://doi.org/10.5201/ipol.2012.gjmr-lsd>) :
//!
//! 1. gradient sur un voisinage 2 × 2 et angle de la ligne de niveau de chaque pixel ;
//! 2. pixels rangés par module de gradient décroissant ;
//! 3. croissance de régions de pixels dont l'angle reste à moins de `τ` de celui de la région ;
//! 4. rectangle approché par les moments d'inertie de la région ;
//! 5. validation a contrario : nombre de fausses alarmes (NFA) du rectangle, d'après la loi
//!    binomiale des pixels alignés, accepté sous `ε = 1`.
//!
//! Simplifications par rapport à la publication : pas de sous-échantillonnage (un léger flou
//! gaussien à la place), un seul essai d'affinage (tolérance réduite de moitié) quand la région
//! est trop peu dense, pas d'amélioration itérative du rectangle.
//!
//! Les bords sont orientés : un segment `a → b` a le côté sombre vers [`EdgeSegment::dark`].
//! Un trait noir fin donne donc deux bords de sens opposés, que [`crate::lines`] réunit.

use std::f64::consts::PI;

use crate::{left, Point};

/// Image en niveaux de gris, ligne par ligne, valeurs de 0 (noir) à 255 (blanc).
#[derive(Debug, Clone)]
pub struct GrayImage {
    pub width: usize,
    pub height: usize,
    pub data: Vec<f64>,
}

impl GrayImage {
    /// Image `width × height` aux valeurs `data` (longueur `width × height`).
    pub fn new(width: usize, height: usize, data: Vec<f64>) -> Self {
        assert_eq!(data.len(), width * height, "taille de l'image");
        Self {
            width,
            height,
            data,
        }
    }

    /// Image blanche.
    pub fn blank(width: usize, height: usize) -> Self {
        Self::new(width, height, vec![255.0; width * height])
    }

    /// Luminance d'une image RGBA 8 bits (le transparent compte pour du blanc).
    pub fn from_rgba(width: usize, height: usize, rgba: &[u8]) -> Self {
        let data = rgba
            .chunks_exact(4)
            .map(|p| {
                let a = f64::from(p[3]) / 255.0;
                let l = 0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2]);
                l * a + 255.0 * (1.0 - a)
            })
            .collect();
        Self::new(width, height, data)
    }

    pub fn get(&self, x: usize, y: usize) -> f64 {
        self.data[y * self.width + x]
    }

    pub fn set(&mut self, x: usize, y: usize, v: f64) {
        self.data[y * self.width + x] = v;
    }

    /// Flou gaussien séparable d'écart type `sigma` pixels (bords prolongés).
    pub fn blur(&self, sigma: f64) -> GrayImage {
        if sigma <= 0.0 {
            return self.clone();
        }
        let r = (3.0 * sigma).ceil() as isize;
        let kernel: Vec<f64> = (-r..=r)
            .map(|i| (-((i * i) as f64) / (2.0 * sigma * sigma)).exp())
            .collect();
        let total: f64 = kernel.iter().sum();
        let kernel: Vec<f64> = kernel.iter().map(|k| k / total).collect();
        let (w, h) = (self.width as isize, self.height as isize);
        let mut tmp = vec![0.0; self.data.len()];
        for y in 0..h {
            for x in 0..w {
                let mut s = 0.0;
                for (i, k) in kernel.iter().enumerate() {
                    let xx = (x + i as isize - r).clamp(0, w - 1);
                    s += k * self.data[(y * w + xx) as usize];
                }
                tmp[(y * w + x) as usize] = s;
            }
        }
        let mut out = vec![0.0; self.data.len()];
        for y in 0..h {
            for x in 0..w {
                let mut s = 0.0;
                for (i, k) in kernel.iter().enumerate() {
                    let yy = (y + i as isize - r).clamp(0, h - 1);
                    s += k * tmp[(yy * w + x) as usize];
                }
                out[(y * w + x) as usize] = s;
            }
        }
        GrayImage::new(self.width, self.height, out)
    }
}

/// Réglages de la détection ; les valeurs par défaut sont celles de la publication.
#[derive(Debug, Clone, Copy)]
pub struct Params {
    /// Tolérance d'angle `τ`, en degrés (22,5).
    pub tau_deg: f64,
    /// Erreur de quantification attendue sur le gradient (2).
    pub quant: f64,
    /// Densité minimale de pixels alignés dans le rectangle (0,6 ; 0,7 dans la publication, qui
    /// sous-échantillonne l'image et obtient des régions plus minces).
    pub density: f64,
    /// Seuil `−log10(NFA)` d'acceptation (0, soit NFA < 1).
    pub log_eps: f64,
    /// Flou gaussien préalable, en pixels (0,6) ; 0 pour aucun.
    pub blur_sigma: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            tau_deg: 22.5,
            quant: 2.0,
            density: 0.6,
            log_eps: 0.0,
            blur_sigma: 0.6,
        }
    }
}

/// Bord rectiligne détecté, en pixels de l'image (`[u, v]`, coins des pixels : le pixel `(i, j)`
/// couvre `[i, i + 1] × [j, j + 1]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeSegment {
    pub a: Point,
    pub b: Point,
    /// Largeur du rectangle approché, en pixels (au moins 1).
    pub width: f64,
    /// Normale unitaire tournée vers le côté sombre.
    pub dark: Point,
    /// Part des pixels du rectangle alignés avec le segment (0 à 1).
    pub density: f64,
    /// `−log10(NFA)` : plus il est grand, moins le segment doit au hasard.
    pub log_nfa: f64,
}

impl EdgeSegment {
    pub fn length(&self) -> f64 {
        crate::dist(self.a, self.b)
    }
}

/// Écart d'angle ramené dans `[0, π]`.
fn angle_diff(a: f64, b: f64) -> f64 {
    let mut d = (a - b).abs() % (2.0 * PI);
    if d > PI {
        d = 2.0 * PI - d;
    }
    d
}

/// `ln Γ(x)` pour `x > 0` (approximation de Lanczos, g = 7, 9 termes).
fn ln_gamma(x: f64) -> f64 {
    const G: f64 = 7.0;
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        // Réflexion.
        return (PI / (PI * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + G + 0.5;
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    0.5 * (2.0 * PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// `−log10(NFA)` d'un rectangle de `n` pixels dont `k` alignés, à la probabilité `p`, avec
/// `log_nt` = `log10` du nombre de tests.
pub fn log_nfa(n: u64, k: u64, p: f64, log_nt: f64) -> f64 {
    if n == 0 || k == 0 {
        return -log_nt;
    }
    if k > n {
        return log_nfa(n, n, p, log_nt);
    }
    let (nf, kf) = (n as f64, k as f64);
    // Premier terme de la queue binomiale, puis les suivants par leur rapport.
    let ln_first = ln_gamma(nf + 1.0) - ln_gamma(kf + 1.0) - ln_gamma(nf - kf + 1.0)
        + kf * p.ln()
        + (nf - kf) * (1.0 - p).ln();
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut i = k;
    while i < n {
        term *= (n - i) as f64 / (i + 1) as f64 * p / (1.0 - p);
        sum += term;
        if term < sum * 1e-12 {
            break;
        }
        i += 1;
    }
    let log10_tail = (ln_first + sum.ln()) / std::f64::consts::LN_10;
    -log10_tail - log_nt
}

const NOTDEF: f64 = f64::NAN;

struct Gradient {
    w: usize,
    h: usize,
    angle: Vec<f64>,
    mag: Vec<f64>,
}

fn gradient(img: &GrayImage, threshold: f64) -> Gradient {
    let (w, h) = (img.width, img.height);
    let mut angle = vec![NOTDEF; w * h];
    let mut mag = vec![0.0; w * h];
    for y in 0..h.saturating_sub(1) {
        for x in 0..w.saturating_sub(1) {
            let com1 = img.get(x + 1, y + 1) - img.get(x, y);
            let com2 = img.get(x + 1, y) - img.get(x, y + 1);
            let gx = com1 + com2;
            let gy = com1 - com2;
            let m = (gx * gx + gy * gy).sqrt() / 2.0;
            let i = y * w + x;
            mag[i] = m;
            if m > threshold {
                // Angle de la ligne de niveau : gradient tourné d'un quart de tour.
                angle[i] = gx.atan2(-gy);
            }
        }
    }
    Gradient { w, h, angle, mag }
}

/// Rectangle approché d'une région, en coordonnées d'indice de gradient.
#[derive(Debug, Clone, Copy)]
struct Rect {
    p1: Point,
    p2: Point,
    width: f64,
    theta: f64,
}

impl Rect {
    fn length(&self) -> f64 {
        crate::dist(self.p1, self.p2)
    }

    fn contains(&self, q: Point) -> bool {
        let d = [self.theta.cos(), self.theta.sin()];
        let v = crate::sub(q, self.p1);
        let t = crate::dot(v, d);
        let o = crate::cross(d, v);
        t >= -0.5 && t <= self.length() + 0.5 && o.abs() <= self.width / 2.0
    }
}

fn grow(g: &Gradient, used: &mut [bool], seed: usize, prec: f64) -> (Vec<usize>, f64) {
    let mut region = vec![seed];
    used[seed] = true;
    let a0 = g.angle[seed];
    let (mut sx, mut sy) = (a0.cos(), a0.sin());
    let mut theta = a0;
    let mut i = 0;
    while i < region.len() {
        let p = region[i];
        let (px, py) = ((p % g.w) as isize, (p / g.w) as isize);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = (px + dx, py + dy);
                if x < 0 || y < 0 || x >= g.w as isize || y >= g.h as isize {
                    continue;
                }
                let q = y as usize * g.w + x as usize;
                let a = g.angle[q];
                if used[q] || a.is_nan() || angle_diff(a, theta) > prec {
                    continue;
                }
                used[q] = true;
                region.push(q);
                sx += a.cos();
                sy += a.sin();
                theta = sy.atan2(sx);
            }
        }
        i += 1;
    }
    (region, theta)
}

fn region_rect(g: &Gradient, region: &[usize], reg_angle: f64, prec: f64) -> Rect {
    let (mut sw, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for &p in region {
        let w = g.mag[p];
        sw += w;
        cx += w * (p % g.w) as f64;
        cy += w * (p / g.w) as f64;
    }
    cx /= sw;
    cy /= sw;
    let (mut ixx, mut iyy, mut ixy) = (0.0, 0.0, 0.0);
    for &p in region {
        let w = g.mag[p];
        let (x, y) = ((p % g.w) as f64 - cx, (p / g.w) as f64 - cy);
        ixx += w * y * y;
        iyy += w * x * x;
        ixy -= w * x * y;
    }
    // Axe principal : vecteur propre de la plus petite valeur propre de la matrice d'inertie.
    let lambda = 0.5 * (ixx + iyy - ((ixx - iyy).powi(2) + 4.0 * ixy * ixy).sqrt());
    let mut theta = if ixx.abs() > iyy.abs() {
        (lambda - ixx).atan2(ixy)
    } else {
        ixy.atan2(lambda - iyy)
    };
    if angle_diff(theta, reg_angle) > prec {
        theta += PI;
    }
    let d = [theta.cos(), theta.sin()];
    let n = left(d);
    let (mut lmin, mut lmax) = (f64::MAX, f64::MIN);
    let mut offsets = Vec::with_capacity(region.len());
    for &p in region {
        let v = [(p % g.w) as f64 - cx, (p / g.w) as f64 - cy];
        let l = crate::dot(v, d);
        lmin = lmin.min(l);
        lmax = lmax.max(l);
        offsets.push(crate::dot(v, n));
    }
    // Largeur robuste : quelques pixels de bruit accrochés à la région ne l'élargissent pas
    // (2 % de chaque côté écartés ; écart à la publication, qui prend les extrêmes).
    offsets.sort_by(f64::total_cmp);
    let q = |f: f64| offsets[((offsets.len() - 1) as f64 * f).round() as usize];
    let (wmin, wmax) = if offsets.len() >= 50 {
        (q(0.02), q(0.98))
    } else {
        (offsets[0], offsets[offsets.len() - 1])
    };
    let mid = (wmin + wmax) / 2.0;
    let c = [cx + n[0] * mid, cy + n[1] * mid];
    Rect {
        p1: [c[0] + d[0] * lmin, c[1] + d[1] * lmin],
        p2: [c[0] + d[0] * lmax, c[1] + d[1] * lmax],
        width: (wmax - wmin).max(1.0),
        theta,
    }
}

fn rect_nfa(g: &Gradient, r: &Rect, prec: f64, p: f64, log_nt: f64) -> f64 {
    let corners = {
        let d = [r.theta.cos(), r.theta.sin()];
        let n = crate::scale(left(d), r.width / 2.0);
        let e = crate::scale(d, 0.5);
        [
            crate::add(crate::sub(r.p1, e), n),
            crate::sub(crate::sub(r.p1, e), n),
            crate::add(crate::add(r.p2, e), n),
            crate::sub(crate::add(r.p2, e), n),
        ]
    };
    let xmin = corners
        .iter()
        .map(|c| c[0])
        .fold(f64::MAX, f64::min)
        .floor()
        .max(0.0) as usize;
    let ymin = corners
        .iter()
        .map(|c| c[1])
        .fold(f64::MAX, f64::min)
        .floor()
        .max(0.0) as usize;
    let xmax = (corners.iter().map(|c| c[0]).fold(f64::MIN, f64::max).ceil() as usize).min(g.w - 1);
    let ymax = (corners.iter().map(|c| c[1]).fold(f64::MIN, f64::max).ceil() as usize).min(g.h - 1);
    let (mut n, mut k) = (0u64, 0u64);
    for y in ymin..=ymax {
        for x in xmin..=xmax {
            if !r.contains([x as f64, y as f64]) {
                continue;
            }
            n += 1;
            let a = g.angle[y * g.w + x];
            if !a.is_nan() && angle_diff(a, r.theta) <= prec {
                k += 1;
            }
        }
    }
    log_nfa(n, k, p, log_nt)
}

/// Bords rectilignes de `img`, du plus significatif au moins significatif.
pub fn detect(img: &GrayImage, params: &Params) -> Vec<EdgeSegment> {
    if img.width < 3 || img.height < 3 {
        return Vec::new();
    }
    let img = img.blur(params.blur_sigma);
    let prec = params.tau_deg.to_radians();
    let p = params.tau_deg / 180.0;
    let rho = params.quant / prec.sin();
    let g = gradient(&img, rho);
    let log_nt =
        5.0 * ((img.width as f64).log10() + (img.height as f64).log10()) / 2.0 + 11f64.log10();
    let min_region = (-log_nt / p.log10()).max(2.0) as usize;

    // Pixels définis par module décroissant (tri par paquets, comme la publication).
    const BINS: usize = 1024;
    let max_mag = g.mag.iter().cloned().fold(0.0, f64::max);
    let mut bins: Vec<Vec<usize>> = vec![Vec::new(); BINS];
    for (i, a) in g.angle.iter().enumerate() {
        if !a.is_nan() {
            let b = ((g.mag[i] / max_mag) * (BINS - 1) as f64) as usize;
            bins[BINS - 1 - b.min(BINS - 1)].push(i);
        }
    }
    let mut used = vec![false; g.w * g.h];
    let mut out = Vec::new();
    for seed in bins.into_iter().flatten() {
        if used[seed] {
            continue;
        }
        let (mut region, mut theta) = grow(&g, &mut used, seed, prec);
        if region.len() < min_region {
            continue;
        }
        let mut rect = region_rect(&g, &region, theta, prec);
        let density =
            |region: &[usize], r: &Rect| region.len() as f64 / (r.length().max(1.0) * r.width);
        if density(&region, &rect) < params.density {
            // Affinage : tolérance réduite de moitié depuis la même graine.
            for &q in &region {
                used[q] = false;
            }
            let half = prec / 2.0;
            let (r2, t2) = grow(&g, &mut used, seed, half);
            region = r2;
            theta = t2;
            if region.len() < min_region {
                continue;
            }
            rect = region_rect(&g, &region, theta, half);
            if density(&region, &rect) < params.density {
                continue;
            }
        }
        let lnfa = rect_nfa(&g, &rect, prec, p, log_nt);
        if lnfa <= params.log_eps {
            continue;
        }
        let d = [rect.theta.cos(), rect.theta.sin()];
        // Indice de gradient (x, y) = centre du bloc 2 × 2, soit le coin (x + 1, y + 1).
        let shift = |q: Point| [q[0] + 1.0, q[1] + 1.0];
        out.push(EdgeSegment {
            a: shift(rect.p1),
            b: shift(rect.p2),
            width: rect.width,
            dark: left(d),
            density: density(&region, &rect).min(1.0),
            log_nfa: lnfa,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ln_gamma_entiers() {
        // Γ(n) = (n − 1)!
        assert!((ln_gamma(1.0)).abs() < 1e-12);
        assert!((ln_gamma(5.0) - 24f64.ln()).abs() < 1e-10);
        assert!((ln_gamma(101.0) - (1..=100).map(|i| (i as f64).ln()).sum::<f64>()).abs() < 1e-8);
    }

    #[test]
    fn nfa_croit_avec_les_pixels_alignes() {
        let a = log_nfa(100, 20, 0.125, 5.0);
        let b = log_nfa(100, 90, 0.125, 5.0);
        assert!(b > 50.0, "{b}");
        assert!(a < b);
    }

    #[test]
    fn bord_vertical_oriente() {
        // Moitié gauche noire, moitié droite blanche.
        let mut img = GrayImage::blank(60, 40);
        for y in 0..40 {
            for x in 0..30 {
                img.set(x, y, 0.0);
            }
        }
        let segs = detect(&img, &Params::default());
        assert_eq!(segs.len(), 1, "{segs:?}");
        let s = segs[0];
        assert!(
            (s.a[0] - 30.0).abs() < 0.6 && (s.b[0] - 30.0).abs() < 0.6,
            "{s:?}"
        );
        assert!(s.length() > 30.0, "{s:?}");
        // Côté sombre à gauche (−u).
        assert!(s.dark[0] < -0.99, "{s:?}");
    }

    #[test]
    fn bruit_sans_segment() {
        // Bruit pseudo-aléatoire déterministe : pas de segment significatif.
        let mut state = 12345u64;
        let data = (0..80 * 80)
            .map(|_| {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ((state >> 33) % 256) as f64
            })
            .collect();
        let segs = detect(&GrayImage::new(80, 80, data), &Params::default());
        assert!(segs.len() <= 1, "{}", segs.len());
    }
}

#[cfg(test)]
mod band_tests {
    use super::*;

    /// Une bande pleine (mur poché) donne ses deux faces, chacune sur toute sa longueur.
    #[test]
    fn bande_pleine_deux_bords() {
        let mut img = GrayImage::blank(120, 100);
        for y in 10..90 {
            for x in 40..70 {
                img.set(x, y, 60.0);
            }
        }
        let segs = detect(&img, &Params::default());
        assert!(segs
            .iter()
            .any(|s| (s.a[0] - 40.0).abs() < 1.0 && s.length() > 60.0));
        assert!(segs
            .iter()
            .any(|s| (s.a[0] - 70.0).abs() < 1.0 && s.length() > 60.0));
    }
}
