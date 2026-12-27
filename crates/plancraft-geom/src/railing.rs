//! Répartition des poteaux et barreaux d'un garde-corps le long d'un tracé (S03.8).
//!
//! Les positions sont des abscisses curvilignes en mm depuis le premier point du tracé.

type P = [f64; 2];

const EPS: f64 = 1e-6;

/// Longueurs des segments du tracé.
fn segments(points: &[P]) -> Vec<f64> {
    points
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .collect()
}

/// Longueur développée du tracé en mm.
pub fn length(points: &[P]) -> f64 {
    segments(points).iter().sum()
}

/// Point du tracé à l'abscisse `s` (bornée au tracé).
pub fn point_at(points: &[P], s: f64) -> P {
    let mut rest = s.max(0.0);
    for (w, l) in points.windows(2).zip(segments(points)) {
        if rest <= l || l <= EPS {
            let t = if l > EPS { rest / l } else { 0.0 };
            return [
                w[0][0] + t * (w[1][0] - w[0][0]),
                w[0][1] + t * (w[1][1] - w[0][1]),
            ];
        }
        rest -= l;
    }
    *points.last().unwrap_or(&[0.0, 0.0])
}

/// Nombre d'intervalles égaux pour couvrir `length` sans dépasser `max` (REQ-03).
pub fn intervals(length: f64, max: f64) -> usize {
    ((length / max) - EPS).ceil().max(1.0) as usize
}

/// Abscisses des poteaux : sommets du tracé, plus des poteaux intermédiaires à entraxe égal
/// quand un segment dépasse `max_spacing`.
pub fn posts(points: &[P], max_spacing: Option<f64>) -> Vec<f64> {
    let mut out = vec![0.0];
    let mut at = 0.0;
    for l in segments(points) {
        let n = max_spacing.map_or(1, |m| intervals(l, m));
        for k in 1..=n {
            out.push(at + l * k as f64 / n as f64);
        }
        at += l;
    }
    out
}

/// Barreaux (ou lisses) répartis sur une longueur : entraxe maximal (REQ-03) ou nombre imposé
/// (REQ-04). Rend les abscisses des éléments intérieurs, extrémités exclues, et l'entraxe.
pub fn spread(length: f64, spacing: Option<f64>, count: Option<u32>) -> (Vec<f64>, f64) {
    let n = match (count, spacing) {
        (Some(c), _) => c as usize + 1,
        (None, Some(s)) => intervals(length, s),
        (None, None) => 1,
    };
    let step = length / n as f64;
    ((1..n).map(|k| step * k as f64).collect(), step)
}

/// Barreaux d'un tracé : par travée entre poteaux pour un entraxe maximal, sur toute la longueur
/// pour un nombre imposé. Rend les abscisses et le plus grand entraxe.
pub fn balusters(
    points: &[P],
    posts: &[f64],
    spacing: Option<f64>,
    count: Option<u32>,
) -> (Vec<f64>, f64) {
    if count.is_some() {
        // Les poteaux intermédiaires ne font que réduire les vides.
        return spread(length(points), spacing, count);
    }
    let mut out = Vec::new();
    let mut gap: f64 = 0.0;
    for w in posts.windows(2) {
        let (xs, step) = spread(w[1] - w[0], spacing, None);
        out.extend(xs.into_iter().map(|x| w[0] + x));
        gap = gap.max(step);
    }
    (out, gap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trois_metres_entraxe_110() {
        let pts = [[0.0, 0.0], [3000.0, 0.0]];
        let p = posts(&pts, None);
        assert_eq!(p, vec![0.0, 3000.0]);
        let (xs, gap) = balusters(&pts, &p, Some(110.0), None);
        assert_eq!(xs.len(), 27);
        assert!((gap - 3000.0 / 28.0).abs() < 1e-9);
    }

    #[test]
    fn poteaux_intermediaires_et_point() {
        let pts = [[0.0, 0.0], [3000.0, 0.0], [3000.0, 1000.0]];
        assert_eq!(
            posts(&pts, Some(1200.0)),
            vec![0.0, 1000.0, 2000.0, 3000.0, 4000.0]
        );
        assert_eq!(point_at(&pts, 3500.0), [3000.0, 500.0]);
        assert_eq!(length(&pts), 4000.0);
    }
}
