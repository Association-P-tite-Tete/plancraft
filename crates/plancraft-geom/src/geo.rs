//! Position géographique du projet (S20.2) : projections planes officielles françaises et passage
//! au repère local du plan.
//!
//! Les services publics renvoient des longitudes et latitudes (RGF93 et réseaux associés, assimilés
//! au WGS 84 à quelques centimètres près). Elles sont projetées dans la projection légale du
//! territoire : Lambert-93 (EPSG:2154) en métropole et en Corse, UTM en outre-mer. Le plan du
//! projet garde ses coordonnées en millimètres autour d'une **origine** exprimée dans cette
//! projection, arrondie au mètre : un point local `(x, y)` vaut `(origine + (x, y)) / 1000` mètres
//! dans la projection, axe +Y vers le nord du quadrillage.
//!
//! Formules publiques : projection conique conforme de Lambert (constantes Lambert-93 publiées par
//! l'IGN), Mercator transverse par la série de Krüger (ordre 3, précision millimétrique dans un
//! fuseau UTM). Ellipsoïde GRS 80.

use crate::Point;

/// Demi-grand axe GRS 80, en mètres.
const A: f64 = 6_378_137.0;
/// Aplatissement GRS 80.
const F: f64 = 1.0 / 298.257_222_101;

/// Projection plane officielle d'un territoire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    /// Lambert-93 (conique conforme sécante, méridien central 3° E).
    Lambert93,
    /// Mercator transverse universelle, fuseau `zone`, hémisphère sud si `south`.
    Utm { zone: u8, south: bool },
}

/// Système de coordonnées projetées : code EPSG et projection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crs {
    pub epsg: u32,
    pub projection: Projection,
}

impl Crs {
    pub const LAMBERT93: Crs = Crs {
        epsg: 2154,
        projection: Projection::Lambert93,
    };

    /// Nom court, `EPSG:2154`.
    pub fn name(&self) -> String {
        format!("EPSG:{}", self.epsg)
    }

    /// Système connu d'après son nom `EPSG:nnnn`.
    pub fn from_name(name: &str) -> Option<Crs> {
        let code: u32 = name.strip_prefix("EPSG:")?.parse().ok()?;
        [Crs::LAMBERT93, ANTILLES, GUYANE, REUNION, MAYOTTE]
            .into_iter()
            .find(|c| c.epsg == code)
    }

    /// Longitude et latitude en degrés → coordonnées projetées en mètres `[est, nord]`.
    pub fn project(&self, lon: f64, lat: f64) -> Point {
        match self.projection {
            Projection::Lambert93 => lambert93(lon, lat),
            Projection::Utm { zone, south } => utm(lon, lat, zone, south),
        }
    }

    /// Direction du nord géographique en plan au point `(lon, lat)`, en degrés dans `[0, 360)`
    /// comptés dans le sens horaire depuis l'axe +Y (nord du quadrillage), au millième de degré :
    /// convergence des méridiens changée de signe.
    pub fn north_deg(&self, lon: f64, lat: f64) -> f64 {
        let p0 = self.project(lon, lat);
        let p1 = self.project(lon, lat + 1e-4);
        let d = (p1[0] - p0[0]).atan2(p1[1] - p0[1]).to_degrees();
        let d = ((d * 1000.0).round() / 1000.0).rem_euclid(360.0);
        if d >= 360.0 {
            0.0
        } else {
            d
        }
    }
}

/// Antilles (Guadeloupe, Martinique, Saint-Martin, Saint-Barthélemy) : RGAF09 / UTM 20N.
const ANTILLES: Crs = Crs {
    epsg: 5490,
    projection: Projection::Utm {
        zone: 20,
        south: false,
    },
};
/// Guyane : RGFG95 / UTM 22N.
const GUYANE: Crs = Crs {
    epsg: 2972,
    projection: Projection::Utm {
        zone: 22,
        south: false,
    },
};
/// La Réunion : RGR92 / UTM 40S.
const REUNION: Crs = Crs {
    epsg: 2975,
    projection: Projection::Utm {
        zone: 40,
        south: true,
    },
};
/// Mayotte : RGM04 / UTM 38S.
const MAYOTTE: Crs = Crs {
    epsg: 4471,
    projection: Projection::Utm {
        zone: 38,
        south: true,
    },
};

/// Projection légale d'une commune d'après son code INSEE (5 caractères) ; `None` hors des
/// territoires couverts par le plan cadastral.
pub fn crs_for_insee(insee: &str) -> Option<Crs> {
    if insee.len() != 5 || !insee.is_ascii() {
        return None;
    }
    match &insee[..3] {
        "971" | "972" | "977" | "978" => Some(ANTILLES),
        "973" => Some(GUYANE),
        "974" => Some(REUNION),
        "976" => Some(MAYOTTE),
        d if d.starts_with("97") || d.starts_with("98") => None,
        _ => {
            let dep = &insee[..2];
            let metropole = dep == "2A"
                || dep == "2B"
                || dep
                    .parse::<u32>()
                    .is_ok_and(|n| (1..=95).contains(&n) && n != 20);
            metropole.then_some(Crs::LAMBERT93)
        }
    }
}

/// Lambert-93 : constantes publiées par l'IGN (projection conique conforme, parallèles
/// automécoïques 44° N et 49° N, origine 46,5° N 3° E, X0 = 700 000 m, Y0 = 6 600 000 m).
fn lambert93(lon: f64, lat: f64) -> Point {
    const N: f64 = 0.725_607_765_053_267;
    const C: f64 = 11_754_255.426_096;
    const XS: f64 = 700_000.0;
    const YS: f64 = 12_655_612.049_876;
    let e = (2.0 * F - F * F).sqrt();
    let phi = lat.to_radians();
    let s = phi.sin();
    let l = ((std::f64::consts::FRAC_PI_4 + phi / 2.0).tan()
        * ((1.0 - e * s) / (1.0 + e * s)).powf(e / 2.0))
    .ln();
    let r = C * (-N * l).exp();
    let g = N * (lon - 3.0).to_radians();
    [XS + r * g.sin(), YS - r * g.cos()]
}

/// UTM par la série de Krüger.
fn utm(lon: f64, lat: f64, zone: u8, south: bool) -> Point {
    const K0: f64 = 0.9996;
    let n = F / (2.0 - F);
    let n2 = n * n;
    let n3 = n2 * n;
    let big_a = A / (1.0 + n) * (1.0 + n2 / 4.0 + n2 * n2 / 64.0);
    let alpha = [
        n / 2.0 - 2.0 * n2 / 3.0 + 5.0 * n3 / 16.0,
        13.0 * n2 / 48.0 - 3.0 * n3 / 5.0,
        61.0 * n3 / 240.0,
    ];
    let lon0 = f64::from(zone) * 6.0 - 183.0;
    let phi = lat.to_radians();
    let dl = (lon - lon0).to_radians();
    let k = 2.0 * n.sqrt() / (1.0 + n);
    let t = (phi.sin().atanh() - k * (k * phi.sin()).atanh()).sinh();
    let xi = t.atan2(dl.cos());
    let eta = (dl.sin() / (1.0 + t * t).sqrt()).atanh();
    let mut e = eta;
    let mut nn = xi;
    for (j, a) in alpha.iter().enumerate() {
        let m = 2.0 * (j + 1) as f64;
        e += a * (m * xi).cos() * (m * eta).sinh();
        nn += a * (m * xi).sin() * (m * eta).cosh();
    }
    let x = 500_000.0 + K0 * big_a * e;
    let y = K0 * big_a * nn + if south { 10_000_000.0 } else { 0.0 };
    [x, y]
}

/// Origine locale d'un contour projeté (mètres) : son centre de gravité arrondi au mètre, en
/// millimètres.
pub fn origin_for(ring_m: &[Point]) -> Point {
    let c = centroid(ring_m);
    [c[0].round() * 1000.0, c[1].round() * 1000.0]
}

/// Point projeté (mètres) → repère local du plan (mm, arrondi au millimètre).
pub fn to_local(p_m: Point, origin_mm: Point) -> Point {
    [
        (p_m[0] * 1000.0 - origin_mm[0]).round(),
        (p_m[1] * 1000.0 - origin_mm[1]).round(),
    ]
}

/// Centre de gravité d'un contour fermé (moyenne des sommets si la surface est nulle).
pub fn centroid(ring: &[Point]) -> Point {
    let n = ring.len();
    if n == 0 {
        return [0.0, 0.0];
    }
    // Calcul relatif au premier sommet : évite la perte de précision sur des coordonnées de
    // l'ordre de 10⁶ m.
    let o = ring[0];
    let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let p = [ring[i][0] - o[0], ring[i][1] - o[1]];
        let q = [ring[(i + 1) % n][0] - o[0], ring[(i + 1) % n][1] - o[1]];
        let c = p[0] * q[1] - q[0] * p[1];
        a += c;
        cx += (p[0] + q[0]) * c;
        cy += (p[1] + q[1]) * c;
    }
    if a.abs() < 1e-12 {
        let s = ring
            .iter()
            .fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
        return [s[0] / n as f64, s[1] / n as f64];
    }
    [o[0] + cx / (3.0 * a), o[1] + cy / (3.0 * a)]
}

/// Surface commune de deux contours (mm²).
pub fn overlap_area(a: &[Point], b: &[Point]) -> f64 {
    let ra = crate::slabs::ring_region(a);
    let rb = crate::slabs::ring_region(b);
    let only_a = crate::slabs::difference(&ra, &rb);
    (crate::slabs::area(&ra) - crate::slabs::area(&only_a)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point, tol: f64) {
        assert!(
            (a[0] - b[0]).abs() <= tol && (a[1] - b[1]).abs() <= tol,
            "{a:?} ≠ {b:?}"
        );
    }

    // Références : coordonnées projetées renvoyées par le service public de géocodage
    // (Géoplateforme) pour ces adresses, au centimètre.
    #[test]
    fn lambert93_reference() {
        close(
            Crs::LAMBERT93.project(5.041975, 47.321215),
            [854_222.67, 6_693_204.22],
            0.05,
        );
        close(
            Crs::LAMBERT93.project(8.715325, 41.93368),
            [1_174_621.08, 6_109_740.66],
            0.05,
        );
    }

    #[test]
    fn utm_reference() {
        close(
            REUNION.project(55.449705, -20.882172),
            [338_738.79, 7_690_114.83],
            0.05,
        );
        close(
            ANTILLES.project(-61.533451, 16.237088),
            [656_736.56, 1_795_721.99],
            0.05,
        );
        close(
            MAYOTTE.project(45.197602, -12.797661),
            [521_445.5, 8_585_231.82],
            0.05,
        );
    }

    #[test]
    fn convergence() {
        // Sur le méridien central, nord géographique = nord du quadrillage.
        assert_eq!(Crs::LAMBERT93.north_deg(3.0, 46.5), 0.0);
        // À l'est du méridien central, le nord géographique penche vers l'ouest (vers la
        // gauche) : γ = n (λ − λ0) ≈ 0,7256 × 2,04° ≈ 1,48°.
        let d = Crs::LAMBERT93.north_deg(5.041975, 47.321215);
        assert!(
            (d - (360.0 - 0.725_607_765 * 2.041_975)).abs() < 0.01,
            "{d}"
        );
        // À l'ouest, vers la droite.
        let d = Crs::LAMBERT93.north_deg(-1.0, 47.0);
        assert!((d - 0.725_607_765 * 4.0).abs() < 0.01, "{d}");
    }

    #[test]
    fn territoires() {
        assert_eq!(crs_for_insee("21231"), Some(Crs::LAMBERT93));
        assert_eq!(crs_for_insee("2A004"), Some(Crs::LAMBERT93));
        assert_eq!(crs_for_insee("97411").map(|c| c.epsg), Some(2975));
        assert_eq!(crs_for_insee("97120").map(|c| c.epsg), Some(5490));
        assert_eq!(crs_for_insee("97302").map(|c| c.epsg), Some(2972));
        assert_eq!(crs_for_insee("97611").map(|c| c.epsg), Some(4471));
        assert_eq!(crs_for_insee("98735"), None);
        assert_eq!(crs_for_insee("20004"), None);
        assert_eq!(Crs::from_name("EPSG:2975"), Some(REUNION));
    }

    #[test]
    fn repere_local() {
        let ring = [
            [854_000.2, 6_693_000.4],
            [854_020.2, 6_693_000.4],
            [854_020.2, 6_693_030.4],
            [854_000.2, 6_693_030.4],
        ];
        let o = origin_for(&ring);
        assert_eq!(o, [854_010_000.0, 6_693_015_000.0]);
        assert_eq!(to_local(ring[0], o), [-9_800.0, -14_600.0]);
        let sq = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let sh = [[5.0, 5.0], [15.0, 5.0], [15.0, 15.0], [5.0, 15.0]];
        assert!((overlap_area(&sq, &sh) - 25.0).abs() < 1e-6);
    }
}
