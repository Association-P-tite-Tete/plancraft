//! Position du soleil (S06.8/REQ-02, REQ-05).
//!
//! Algorithme public de la NOAA (« Solar Calculation Details », tableur du Global Monitoring
//! Laboratory, d'après J. Meeus, *Astronomical Algorithms*) : précision de l'ordre de 0,01° entre
//! 1800 et 2100, réfraction atmosphérique comprise. Entrées : instant UTC (jour julien), latitude
//! et longitude en degrés (est positif).

/// Position du soleil vue d'un lieu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunPosition {
    /// Azimut en degrés depuis le nord géographique, sens horaire, dans `[0, 360)`.
    pub azimuth_deg: f64,
    /// Hauteur au-dessus de l'horizon en degrés, réfraction comprise (négative : sous
    /// l'horizon).
    pub elevation_deg: f64,
}

/// Jour julien d'un instant UTC donné en millisecondes depuis l'époque Unix.
pub fn julian_day(unix_millis: i64) -> f64 {
    unix_millis as f64 / 86_400_000.0 + 2_440_587.5
}

/// Position du soleil à l'instant `unix_millis` (UTC) vu de `(lat, lon)`.
pub fn position(unix_millis: i64, lat: f64, lon: f64) -> SunPosition {
    let jd = julian_day(unix_millis);
    let t = (jd - 2_451_545.0) / 36_525.0;
    // Longitude moyenne et anomalie moyenne (degrés).
    let l0 = (280.46646 + t * (36_000.769_83 + t * 0.000_303_2)).rem_euclid(360.0);
    let m = 357.52911 + t * (35_999.050_29 - 0.000_153_7 * t);
    let e = 0.016_708_634 - t * (0.000_042_037 + 0.000_000_126_7 * t);
    let mr = m.to_radians();
    let c = mr.sin() * (1.914602 - t * (0.004817 + 0.000014 * t))
        + (2.0 * mr).sin() * (0.019993 - 0.000101 * t)
        + (3.0 * mr).sin() * 0.000289;
    let true_long = l0 + c;
    let omega = 125.04 - 1934.136 * t;
    let app_long = true_long - 0.00569 - 0.00478 * omega.to_radians().sin();
    let mean_obliq =
        23.0 + (26.0 + (21.448 - t * (46.815 + t * (0.00059 - t * 0.001813))) / 60.0) / 60.0;
    let obliq = mean_obliq + 0.00256 * omega.to_radians().cos();
    let (or, lr) = (obliq.to_radians(), app_long.to_radians());
    let decl = (or.sin() * lr.sin()).asin();
    // Équation du temps (minutes).
    let y = (or / 2.0).tan().powi(2);
    let l0r = l0.to_radians();
    let eq_time = 4.0
        * (y * (2.0 * l0r).sin() - 2.0 * e * mr.sin() + 4.0 * e * y * mr.sin() * (2.0 * l0r).cos()
            - 0.5 * y * y * (4.0 * l0r).sin()
            - 1.25 * e * e * (2.0 * mr).sin())
        .to_degrees();
    // Temps solaire vrai (minutes depuis minuit UTC corrigé), angle horaire.
    let minutes = (jd + 0.5).fract() * 1440.0;
    let tst = (minutes + eq_time + 4.0 * lon).rem_euclid(1440.0);
    let ha = if tst / 4.0 < 0.0 {
        tst / 4.0 + 180.0
    } else {
        tst / 4.0 - 180.0
    };
    let (latr, har) = (lat.to_radians(), ha.to_radians());
    let cos_zen = (latr.sin() * decl.sin() + latr.cos() * decl.cos() * har.cos()).clamp(-1.0, 1.0);
    let zen = cos_zen.acos();
    let elev = 90.0 - zen.to_degrees();
    // Azimut depuis le nord, sens horaire.
    let az = {
        let den = latr.cos() * zen.sin();
        if den.abs() < 1e-12 {
            if lat > 0.0 {
                180.0
            } else {
                0.0
            }
        } else {
            let a = ((latr.sin() * zen.cos() - decl.sin()) / den)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            if ha > 0.0 {
                (a + 180.0).rem_euclid(360.0)
            } else {
                (540.0 - a).rem_euclid(360.0)
            }
        }
    };
    SunPosition {
        azimuth_deg: az,
        elevation_deg: elev + refraction(elev),
    }
}

/// Réfraction atmosphérique (degrés) pour une hauteur géométrique `elev` (formule NOAA).
fn refraction(elev: f64) -> f64 {
    if elev > 85.0 {
        return 0.0;
    }
    let te = elev.to_radians().tan();
    let arcsec = if elev > 5.0 {
        58.1 / te - 0.07 / te.powi(3) + 0.000086 / te.powi(5)
    } else if elev > -0.575 {
        1735.0 + elev * (-518.2 + elev * (103.4 + elev * (-12.79 + elev * 0.711)))
    } else {
        -20.772 / te
    };
    arcsec / 3600.0
}

/// Direction vers le soleil dans le repère du projet (x, y du plan, z vers le haut), unitaire.
/// `north_deg` : nord en plan, degrés dans le sens horaire depuis +Y.
pub fn direction(pos: SunPosition, north_deg: f64) -> [f64; 3] {
    let bearing = (north_deg + pos.azimuth_deg).to_radians();
    let el = pos.elevation_deg.to_radians();
    [el.cos() * bearing.sin(), el.cos() * bearing.cos(), el.sin()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_dans_le_plan() {
        // Soleil plein sud, nord en haut : vient du bas de la feuille (-Y).
        let d = direction(
            SunPosition {
                azimuth_deg: 180.0,
                elevation_deg: 0.0,
            },
            0.0,
        );
        assert!((d[1] + 1.0).abs() < 1e-12 && d[0].abs() < 1e-12);
        // Nord à droite (+X) : le sud est à gauche.
        let d = direction(
            SunPosition {
                azimuth_deg: 180.0,
                elevation_deg: 0.0,
            },
            90.0,
        );
        assert!((d[0] + 1.0).abs() < 1e-12);
    }

    /// Instant UTC `(année, mois, jour, heure, minute, seconde)` en millisecondes Unix.
    fn utc(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: f64) -> i64 {
        // Jours depuis le 1970-01-01 (algorithme civil de H. Hinnant, domaine public).
        let y = if mo <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * ((mo + 9) % 12) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        days * 86_400_000 + (h * 3_600_000 + mi * 60_000) + (s * 1000.0).round() as i64
    }

    /// Angle (degrés) entre deux directions données par azimut et hauteur.
    fn separation(a: SunPosition, b: SunPosition) -> f64 {
        let v = |p: SunPosition| direction(p, 0.0);
        let (x, y) = (v(a), v(b));
        (x[0] * y[0] + x[1] * y[1] + x[2] * y[2])
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    }

    /// REQ-05 : exemple publié avec l'algorithme SPA du NREL (Reda et Andreas, « Solar
    /// Position Algorithm for Solar Radiation Applications », NREL/TP-560-34302, 2003-2008,
    /// tableau A5.1) : Golden (Colorado), 17 octobre 2003 à 12 h 30 min 30 s, UTC-7.
    #[test]
    fn req05_exemple_nrel() {
        let t = utc(2003, 10, 17, 19, 30, 30.0);
        let p = position(t, 39.742476, -105.1786);
        let reference = SunPosition {
            azimuth_deg: 194.340_24,
            elevation_deg: 90.0 - 50.111_62,
        };
        assert!(separation(p, reference) < 0.05, "{p:?}");
        assert!((p.elevation_deg - reference.elevation_deg).abs() < 0.05);
    }

    /// REQ-05 : dix lieux et dates (métropole, outre-mer, hémisphère sud, cercle polaire)
    /// comparés à l'algorithme SPA du NREL (valeurs calculées avec une implémentation libre de
    /// SPA, réfraction comprise) : écart angulaire et écart de hauteur sous 0,5°.
    #[test]
    fn req05_dix_lieux() {
        type Case = (&'static str, f64, f64, [i64; 5], f64, f64);
        let cases: [Case; 11] = [
            ("Dijon", 47.32, 5.04, [2026, 6, 21, 12, 0], 190.335, 65.844),
            ("Dijon", 47.32, 5.04, [2026, 12, 21, 11, 0], 170.832, 18.776),
            (
                "Paris",
                48.8566,
                2.3522,
                [2026, 3, 20, 8, 30],
                120.524,
                23.839,
            ),
            ("Brest", 48.39, -4.49, [2026, 9, 23, 17, 0], 256.508, 11.425),
            ("Nice", 43.7, 7.27, [2026, 7, 14, 6, 15], 80.077, 21.545),
            (
                "Saint-Denis",
                -20.88,
                55.45,
                [2026, 1, 15, 8, 0],
                93.177,
                83.577,
            ),
            (
                "Pointe-à-Pitre",
                16.24,
                -61.53,
                [2026, 5, 1, 16, 0],
                143.333,
                88.726,
            ),
            (
                "Cayenne",
                4.94,
                -52.33,
                [2026, 10, 10, 13, 0],
                108.700,
                54.043,
            ),
            (
                "Montréal",
                45.5,
                -73.57,
                [2026, 2, 2, 19, 45],
                219.722,
                18.457,
            ),
            ("Tromsø", 69.65, 18.96, [2026, 6, 21, 22, 0], 349.430, 3.658),
            (
                "Sydney",
                -33.87,
                151.21,
                [2026, 12, 1, 2, 0],
                342.712,
                77.407,
            ),
        ];
        for (name, lat, lon, [y, mo, d, h, mi], az, el) in cases {
            let p = position(utc(y, mo, d, h, mi, 0.0), lat, lon);
            let reference = SunPosition {
                azimuth_deg: az,
                elevation_deg: el,
            };
            let sep = separation(p, reference);
            assert!(sep < 0.5, "{name} : écart {sep}° ({p:?})");
            assert!((p.elevation_deg - el).abs() < 0.5, "{name} : {p:?}");
        }
    }

    /// REQ-06 : Dijon, 21 décembre à 23 h (22 h UTC) : sous l'horizon.
    #[test]
    fn req06_nuit() {
        let p = position(utc(2026, 12, 21, 22, 0, 0.0), 47.32, 5.04);
        assert!(p.elevation_deg < -40.0, "{p:?}");
    }

    /// Dijon, 21 décembre, midi solaire : soleil plein sud, bas sur l'horizon.
    #[test]
    fn midi_d_hiver_au_sud() {
        let p = position(utc(2026, 12, 21, 11, 30, 0.0), 47.32, 5.04);
        assert!((p.azimuth_deg - 180.0).abs() < 5.0, "{p:?}");
        assert!((p.elevation_deg - 19.2).abs() < 0.5, "{p:?}");
    }
}
