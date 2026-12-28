//! Trait à main levée redressé en segment (S14.16).

type Point = [f64; 2];

/// Longueur en deçà de laquelle un trait n'est pas un segment, en mm.
pub const MIN_LENGTH: f64 = 100.0;
/// Écart au segment toléré : part de la longueur, et plancher en mm pour un trait court.
const MAX_BOW: f64 = 0.08;
const TREMOR: f64 = 30.0;
/// Part de la longueur que doivent couvrir le départ et l'arrivée : un aller-retour n'est pas un
/// segment.
const MIN_REACH: f64 = 0.8;

/// Segment qui suit au mieux le trait `points`, du départ vers l'arrivée ; `None` si le trait est
/// trop court ou trop courbe.
pub fn straighten(points: &[Point]) -> Option<[Point; 2]> {
    let (first, last) = (*points.first()?, *points.last()?);
    // Points régulièrement espacés : une main qui ralentit n'attire pas la droite.
    let even = resample(points)?;
    let n = even.len() as f64;
    let c = even
        .iter()
        .fold([0.0, 0.0], |s, p| [s[0] + p[0] / n, s[1] + p[1] / n]);
    // Droite des moindres carrés, en distance à la droite.
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for p in &even {
        let (x, y) = (p[0] - c[0], p[1] - c[1]);
        xx += x * x;
        xy += x * y;
        yy += y * y;
    }
    let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
    let mut u = [angle.cos(), angle.sin()];
    let along = |u: Point, p: Point| (p[0] - c[0]) * u[0] + (p[1] - c[1]) * u[1];
    if along(u, last) < along(u, first) {
        u = [-u[0], -u[1]];
    }
    let (mut low, mut high, mut bow) = (f64::MAX, f64::MIN, 0.0_f64);
    for p in &even {
        let t = along(u, *p);
        low = low.min(t);
        high = high.max(t);
        bow = bow.max(((p[1] - c[1]) * u[0] - (p[0] - c[0]) * u[1]).abs());
    }
    let length = high - low;
    let reach = along(u, last) - along(u, first);
    let straight = bow <= (MAX_BOW * length).max(TREMOR);
    let at = |t: f64| [c[0] + t * u[0], c[1] + t * u[1]];
    (length >= MIN_LENGTH && straight && reach >= MIN_REACH * length).then(|| [at(low), at(high)])
}

/// 65 points à distance égale le long du trait ; `None` s'il n'avance pas.
fn resample(points: &[Point]) -> Option<Vec<Point>> {
    const STEPS: usize = 64;
    let gap = |a: Point, b: Point| (b[0] - a[0]).hypot(b[1] - a[1]);
    let total: f64 = points.windows(2).map(|w| gap(w[0], w[1])).sum();
    if !total.is_finite() || total <= 0.0 {
        return None;
    }
    let step = total / STEPS as f64;
    let mut out = vec![points[0]];
    let mut done = 0.0;
    for w in points.windows(2) {
        let d = gap(w[0], w[1]);
        while out.len() < STEPS && done + d >= step * out.len() as f64 {
            let t = (step * out.len() as f64 - done) / d;
            out.push([
                w[0][0] + t * (w[1][0] - w[0][0]),
                w[0][1] + t * (w[1][1] - w[0][1]),
            ]);
        }
        done += d;
    }
    out.push(*points.last()?);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trait de `a` à `b` avec un tremblement de `shake` mm.
    fn shaky(a: Point, b: Point, shake: f64) -> Vec<Point> {
        (0..=80)
            .map(|k| {
                let t = f64::from(k) / 80.0;
                let s = shake * (f64::from(k) * 1.7).sin();
                [
                    a[0] + t * (b[0] - a[0]) - s * 0.5,
                    a[1] + t * (b[1] - a[1]) + s,
                ]
            })
            .collect()
    }

    #[test]
    fn trait_tremble_redresse_dans_son_sens() {
        for (a, b) in [
            ([0.0, 0.0], [2500.0, 0.0]),
            ([100.0, 3000.0], [100.0, 500.0]),
            ([2000.0, 2000.0], [0.0, 500.0]),
        ] {
            let [p, q] = straighten(&shaky(a, b, 25.0)).unwrap();
            for (x, y) in [(p, a), (q, b)] {
                assert!((x[0] - y[0]).hypot(x[1] - y[1]) < 40.0, "{x:?} {y:?}");
            }
        }
    }

    #[test]
    fn ni_segment_ni_court_ni_courbe() {
        let circle: Vec<Point> = (0..60)
            .map(|k| f64::from(k) * 0.107)
            .map(|a| [1000.0 * a.cos(), 1000.0 * a.sin()])
            .collect();
        let back = [[0.0, 0.0], [2000.0, 0.0], [100.0, 20.0]];
        let corner = [[0.0, 0.0], [2000.0, 0.0], [2000.0, 1500.0]];
        assert_eq!(straighten(&[]), None);
        assert_eq!(straighten(&[[5.0, 5.0]; 3]), None);
        assert_eq!(straighten(&[[0.0, 0.0], [50.0, 0.0]]), None);
        assert_eq!(straighten(&circle), None);
        assert_eq!(straighten(&circle[..20]), None);
        assert_eq!(straighten(&back), None);
        assert_eq!(straighten(&corner), None);
    }
}
