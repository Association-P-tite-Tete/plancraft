//! Esquisse par blocs de pièces (S13.6) : des contours orthogonaux de pièces, posés côte à côte,
//! convertis en murs extérieurs et en cloisons.
//!
//! Chaque bloc est le contour **intérieur** d'une pièce (REQ-05) : la conversion écarte les
//! blocs voisins de l'épaisseur de la cloison qui les sépare, puis pose les murs extérieurs
//! contre le contour de l'ensemble, du côté extérieur. Un bloc garde ses dimensions, sauf s'il
//! enjambe la ligne d'une cloison entre deux autres blocs : il s'allonge alors de cette
//! épaisseur.
//!
//! Méthode : grille des coordonnées des sommets ; chaque case reçoit le bloc qui la couvre
//! (deux blocs : chevauchement). Une ligne de la grille qui sépare deux blocs différents est
//! élargie de l'épaisseur de la cloison ; le contour de l'ensemble et les cloisons se lisent
//! sur la grille, puis passent en coordonnées élargies.

use std::collections::BTreeMap;

use crate::{signed_area, Point};

/// Écart sous lequel deux coordonnées sont confondues, en mm.
const EPS: f64 = 0.5;

/// Bloc à convertir : contour orthogonal (côtés horizontaux ou verticaux).
#[derive(Debug, Clone, PartialEq)]
pub struct Block<K> {
    pub key: K,
    pub polygon: Vec<Point>,
}

/// Résultat de la conversion, en coordonnées élargies.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout<K> {
    /// Contours de l'ensemble, faces intérieures des murs extérieurs, intérieur à gauche (sens
    /// trigonométrique pour le contour extérieur, horaire pour une cour intérieure).
    pub exterior: Vec<Vec<Point>>,
    /// Axes des cloisons.
    pub partitions: Vec<[Point; 2]>,
    /// Contours des blocs après écartement.
    pub blocks: Vec<(K, Vec<Point>)>,
}

/// Erreurs de la conversion.
#[derive(Debug, Clone, PartialEq)]
pub enum SketchError<K> {
    /// Contour non orthogonal, trop court ou d'aire nulle.
    InvalidPolygon(K),
    /// Blocs qui se chevauchent (par paires).
    Overlap(Vec<(K, K)>),
}

/// Contour orthogonal valide : au moins 4 sommets, côtés horizontaux ou verticaux, aire non
/// nulle.
pub fn is_orthogonal(poly: &[Point]) -> bool {
    let p = clean(poly);
    p.len() >= 4
        && signed_area(&p).abs() > 1.0
        && (0..p.len()).all(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            (a[0] - b[0]).abs() < EPS || (a[1] - b[1]).abs() < EPS
        })
}

/// Sommets sans doublons consécutifs ni points alignés.
fn clean(poly: &[Point]) -> Vec<Point> {
    let mut p: Vec<Point> = Vec::with_capacity(poly.len());
    for q in poly {
        if p.last()
            .is_none_or(|l| (l[0] - q[0]).abs() > EPS || (l[1] - q[1]).abs() > EPS)
        {
            p.push(*q);
        }
    }
    while p.len() > 1 {
        let (a, b) = (p[0], p[p.len() - 1]);
        if (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS {
            p.pop();
        } else {
            break;
        }
    }
    let mut changed = true;
    while changed && p.len() >= 3 {
        changed = false;
        for i in 0..p.len() {
            let n = p.len();
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
            if cross.abs() < EPS * EPS {
                p.remove(i);
                changed = true;
                break;
            }
        }
    }
    p
}

/// Aire d'un contour, en mm².
pub fn area(poly: &[Point]) -> f64 {
    signed_area(poly).abs()
}

fn inside(poly: &[Point], q: Point) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = a[0] + (q[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if q[0] < x {
                c = !c;
            }
        }
    }
    c
}

/// Coordonnées distinctes, triées.
fn axis(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = values.collect();
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < EPS);
    v
}

fn index(axis: &[f64], x: f64) -> usize {
    axis.iter()
        .position(|a| (a - x).abs() < EPS)
        .expect("coordonnée de la grille")
}

/// Grille élargie : coordonnée de la ligne `i`, du côté bas (gauche) et haut (droit).
struct Spread {
    lo: Vec<f64>,
    gap: Vec<f64>,
}

impl Spread {
    fn new(axis: &[f64], gap: Vec<f64>) -> Self {
        let mut lo = Vec::with_capacity(axis.len());
        let mut shift = 0.0;
        for (i, x) in axis.iter().enumerate() {
            lo.push(x + shift);
            shift += gap[i];
        }
        Self { lo, gap }
    }
    /// Face d'un bloc posé du côté haut (`true`) ou bas de la ligne.
    fn face(&self, i: usize, high: bool) -> f64 {
        if high {
            self.lo[i] + self.gap[i]
        } else {
            self.lo[i]
        }
    }
    fn mid(&self, i: usize) -> f64 {
        self.lo[i] + self.gap[i] / 2.0
    }
}

/// Contour sur la grille (indices de lignes), intérieur à gauche → coordonnées élargies.
fn spread_loop(loop_: &[(usize, usize)], sx: &Spread, sy: &Spread) -> Vec<Point> {
    let n = loop_.len();
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let prev = loop_[(k + n - 1) % n];
        let cur = loop_[k];
        let next = loop_[(k + 1) % n];
        // Côté vertical et côté horizontal qui se rejoignent en ce sommet.
        let (vert, horiz) = if prev.0 == cur.0 {
            ((prev, cur), (cur, next))
        } else {
            ((cur, next), (prev, cur))
        };
        // Côté vertical montant : intérieur à gauche (x bas) ; descendant : à droite.
        let up = vert.1 .1 > vert.0 .1;
        let x = sx.face(cur.0, !up);
        // Côté horizontal vers la droite : intérieur au-dessus.
        let right = horiz.1 .0 > horiz.0 .0;
        let y = sy.face(cur.1, right);
        out.push([x, y]);
    }
    out
}

/// Contour d'un bloc en indices de grille, sens trigonométrique, sans points alignés.
fn grid_loop(poly: &[Point], xs: &[f64], ys: &[f64]) -> Vec<(usize, usize)> {
    let mut p = clean(poly);
    if signed_area(&p) < 0.0 {
        p.reverse();
    }
    p.iter()
        .map(|q| (index(xs, q[0]), index(ys, q[1])))
        .collect()
}

/// Supprime les sommets alignés d'un contour de grille.
fn simplify(loop_: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    let n = loop_.len();
    (0..n)
        .filter(|&k| {
            let (a, b, c) = (loop_[(k + n - 1) % n], loop_[k], loop_[(k + 1) % n]);
            !((a.0 == b.0 && b.0 == c.0) || (a.1 == b.1 && b.1 == c.1))
        })
        .map(|k| loop_[k])
        .collect()
}

/// Convertit des blocs : contours extérieurs, axes des cloisons (épaisseur `partition`) et
/// blocs écartés.
pub fn convert<K: Clone + Ord>(
    blocks: &[Block<K>],
    partition: f64,
) -> Result<Layout<K>, SketchError<K>> {
    for b in blocks {
        if !is_orthogonal(&b.polygon) {
            return Err(SketchError::InvalidPolygon(b.key.clone()));
        }
    }
    let xs = axis(blocks.iter().flat_map(|b| b.polygon.iter().map(|p| p[0])));
    let ys = axis(blocks.iter().flat_map(|b| b.polygon.iter().map(|p| p[1])));
    let (nx, ny) = (xs.len(), ys.len());
    // Bloc de chaque case.
    let mut owner: Vec<Vec<Option<usize>>> =
        vec![vec![None; ny.saturating_sub(1)]; nx.saturating_sub(1)];
    let mut overlaps: Vec<(K, K)> = Vec::new();
    for i in 0..nx.saturating_sub(1) {
        for j in 0..ny.saturating_sub(1) {
            let c = [(xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0];
            for (k, b) in blocks.iter().enumerate() {
                if inside(&b.polygon, c) {
                    match owner[i][j] {
                        None => owner[i][j] = Some(k),
                        Some(o) => {
                            let pair = (blocks[o].key.clone(), b.key.clone());
                            if !overlaps.contains(&pair) {
                                overlaps.push(pair);
                            }
                        }
                    }
                }
            }
        }
    }
    if !overlaps.is_empty() {
        return Err(SketchError::Overlap(overlaps));
    }
    let cell = |i: isize, j: isize| -> Option<usize> {
        if i < 0 || j < 0 || i as usize >= nx - 1 || j as usize >= ny - 1 {
            None
        } else {
            owner[i as usize][j as usize]
        }
    };
    let differ =
        |a: Option<usize>, b: Option<usize>| matches!((a, b), (Some(a), Some(b)) if a != b);
    // Lignes qui séparent deux blocs : élargies de l'épaisseur de la cloison.
    let mut gx = vec![0.0; nx];
    let mut gy = vec![0.0; ny];
    for i in 0..nx as isize {
        for j in 0..ny as isize - 1 {
            if differ(cell(i - 1, j), cell(i, j)) {
                gx[i as usize] = partition;
            }
        }
    }
    for j in 0..ny as isize {
        for i in 0..nx as isize - 1 {
            if differ(cell(i, j - 1), cell(i, j)) {
                gy[j as usize] = partition;
            }
        }
    }
    let sx = Spread::new(&xs, gx);
    let sy = Spread::new(&ys, gy);
    // Contour de l'ensemble : côtés orientés entre case couverte (à gauche) et case vide.
    let mut edges: BTreeMap<(usize, usize), Vec<(usize, usize)>> = BTreeMap::new();
    for i in 0..nx as isize - 1 {
        for j in 0..ny as isize - 1 {
            if cell(i, j).is_none() {
                continue;
            }
            let (u, v) = (i as usize, j as usize);
            if cell(i, j - 1).is_none() {
                edges.entry((u, v)).or_default().push((u + 1, v));
            }
            if cell(i + 1, j).is_none() {
                edges.entry((u + 1, v)).or_default().push((u + 1, v + 1));
            }
            if cell(i, j + 1).is_none() {
                edges.entry((u + 1, v + 1)).or_default().push((u, v + 1));
            }
            if cell(i - 1, j).is_none() {
                edges.entry((u, v + 1)).or_default().push((u, v));
            }
        }
    }
    let mut exterior = Vec::new();
    while let Some((&start, _)) = edges.iter().find(|(_, v)| !v.is_empty()) {
        let mut loop_ = vec![start];
        let mut cur = start;
        let mut prev_dir: Option<(isize, isize)> = None;
        loop {
            let outs = edges.get_mut(&cur).expect("sommet du contour");
            // Sommet en pincement : tourner à gauche d'abord, pour garder les régions séparées.
            let pick = if outs.len() > 1 {
                let d = prev_dir.unwrap_or((1, 0));
                let left = (-d.1, d.0);
                outs.iter()
                    .position(|n| {
                        (n.0 as isize - cur.0 as isize).signum() == left.0
                            && (n.1 as isize - cur.1 as isize).signum() == left.1
                    })
                    .unwrap_or(0)
            } else {
                0
            };
            let next = outs.remove(pick);
            prev_dir = Some((
                (next.0 as isize - cur.0 as isize).signum(),
                (next.1 as isize - cur.1 as isize).signum(),
            ));
            if next == start {
                break;
            }
            loop_.push(next);
            cur = next;
        }
        let loop_ = simplify(loop_);
        if loop_.len() >= 4 {
            exterior.push(spread_loop(&loop_, &sx, &sy));
        }
    }
    // Cloisons : suites de côtés de cases entre deux blocs différents, sur une même ligne.
    let mut partitions = Vec::new();
    for i in 0..nx as isize {
        let mut run: Option<usize> = None;
        for j in 0..=ny as isize - 1 {
            let on = j < ny as isize - 1 && differ(cell(i - 1, j), cell(i, j));
            match (on, run) {
                (true, None) => run = Some(j as usize),
                (false, Some(j0)) => {
                    let x = sx.mid(i as usize);
                    partitions.push([[x, sy.mid(j0)], [x, sy.mid(j as usize)]]);
                    run = None;
                }
                _ => {}
            }
        }
    }
    for j in 0..ny as isize {
        let mut run: Option<usize> = None;
        for i in 0..=nx as isize - 1 {
            let on = i < nx as isize - 1 && differ(cell(i, j - 1), cell(i, j));
            match (on, run) {
                (true, None) => run = Some(i as usize),
                (false, Some(i0)) => {
                    let y = sy.mid(j as usize);
                    partitions.push([[sx.mid(i0), y], [sx.mid(i as usize), y]]);
                    run = None;
                }
                _ => {}
            }
        }
    }
    let spread_blocks = blocks
        .iter()
        .map(|b| {
            (
                b.key.clone(),
                spread_loop(&grid_loop(&b.polygon, &xs, &ys), &sx, &sy),
            )
        })
        .collect();
    Ok(Layout {
        exterior,
        partitions,
        blocks: spread_blocks,
    })
}

/// Accrochage d'un bloc déplacé (REQ-03) : translation qui pose ses côtés sur les côtés
/// parallèles les plus proches des autres blocs, si l'écart est sous `tolerance` (par axe).
pub fn snap(poly: &[Point], others: &[Vec<Point>], tolerance: f64) -> [f64; 2] {
    let mut best = [None::<f64>, None::<f64>];
    for (axis_i, best) in best.iter_mut().enumerate() {
        let mine: Vec<f64> = sides(poly, axis_i);
        for o in others {
            for theirs in sides(o, axis_i) {
                for m in &mine {
                    let d = theirs - m;
                    if d.abs() <= tolerance && best.is_none_or(|b| d.abs() < b.abs()) {
                        *best = Some(d);
                    }
                }
            }
        }
    }
    [best[0].unwrap_or(0.0), best[1].unwrap_or(0.0)]
}

/// Coordonnées des côtés perpendiculaires à l'axe (`0` : côtés verticaux, leurs x).
fn sides(poly: &[Point], axis_i: usize) -> Vec<f64> {
    let n = poly.len();
    (0..n)
        .filter_map(|k| {
            let (a, b) = (poly[k], poly[(k + 1) % n]);
            ((a[axis_i] - b[axis_i]).abs() < EPS).then_some(a[axis_i])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    fn block(k: u32, p: Vec<Point>) -> Block<u32> {
        Block { key: k, polygon: p }
    }

    #[test]
    fn trois_blocs_contigus() {
        // Séjour 5 × 4, cuisine 3 × 4 à droite, chambre 8 × 3 au-dessus.
        let b = vec![
            block(1, rect(0.0, 0.0, 5000.0, 4000.0)),
            block(2, rect(5000.0, 0.0, 8000.0, 4000.0)),
            block(3, rect(0.0, 4000.0, 8000.0, 7000.0)),
        ];
        let l = convert(&b, 70.0).unwrap();
        assert_eq!(l.exterior.len(), 1);
        let ext = &l.exterior[0];
        assert!(signed_area(ext) > 0.0);
        // Ensemble élargi : 8070 × 7070 (la chambre enjambe la cloison du bas).
        assert!((area(ext) - 8070.0 * 7070.0).abs() < 1.0, "{ext:?}");
        assert_eq!(l.partitions.len(), 2, "{:?}", l.partitions);
        // Séjour gardé à 5 × 4 intérieur.
        let s = &l.blocks[0].1;
        assert!((area(s) - 5000.0 * 4000.0).abs() < 1.0, "{s:?}");
        let c = &l.blocks[1].1;
        assert!((c[0][0] - 5070.0).abs() < 1e-6, "{c:?}");
    }

    #[test]
    fn chevauchement() {
        let b = vec![
            block(1, rect(0.0, 0.0, 5000.0, 4000.0)),
            block(2, rect(4000.0, 0.0, 8000.0, 4000.0)),
        ];
        assert_eq!(convert(&b, 70.0), Err(SketchError::Overlap(vec![(1, 2)])));
    }

    #[test]
    fn contour_en_l() {
        let l_shape = vec![
            [0.0, 0.0],
            [6000.0, 0.0],
            [6000.0, 3000.0],
            [3000.0, 3000.0],
            [3000.0, 6000.0],
            [0.0, 6000.0],
        ];
        let l = convert(&[block(1, l_shape)], 70.0).unwrap();
        assert_eq!(l.exterior[0].len(), 6);
        assert!(l.partitions.is_empty());
        assert!(!is_orthogonal(&[[0.0, 0.0], [10.0, 5.0], [0.0, 10.0]]));
    }

    #[test]
    fn accrochage() {
        let other = rect(0.0, 0.0, 5000.0, 4000.0);
        let moved = rect(5050.0, 20.0, 8050.0, 4020.0);
        assert_eq!(snap(&moved, &[other], 100.0), [-50.0, -20.0]);
    }
}
