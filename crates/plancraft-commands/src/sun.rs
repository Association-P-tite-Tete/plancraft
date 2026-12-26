//! Géolocalisation et ensoleillement (S06.8) : position du projet, instant montré en 3D.
//!
//! `site.set_location` enregistre latitude, longitude et fuseau horaire ; `sun.set` choisit
//! l'instant (heure locale du projet) dont le soleil éclaire la vue 3D. La position du soleil
//! vient de [`plancraft_geom::sun`] (algorithme public de la NOAA) ; les fuseaux de la base
//! publique IANA (embarquée par `jiff`). Les deux commandes s'annulent par `site.restore`.

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone as Tz;
use jiff::Timestamp;
use plancraft_geom::sun::{self as geom, SunPosition};
use plancraft_model::{Location, Site, SunSetting};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::Example;
use crate::project::Workspace;
use crate::site::restore;
use crate::{CommandError, CommandInfo, Done, Mutation, Registry};

fn invalid_location(field: &str) -> CommandError {
    CommandError::new("invalid_location")
        .param("field", field.to_owned())
        .at(format!("/{field}"))
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

fn location_missing() -> CommandError {
    CommandError::new("location_missing").at("/doc")
}

/// Position arrondie au millionième de degré (environ 0,1 m), fuseau horaire déduit.
pub fn location_at(lat: f64, lon: f64) -> Location {
    Location {
        lat: (lat * 1e6).round() / 1e6,
        lon: (lon * 1e6).round() / 1e6,
        timezone: default_timezone(lat, lon),
    }
}

/// Fuseau horaire par défaut d'un lieu : France métropolitaine et outre-mer par leur zone IANA,
/// ailleurs le fuseau théorique de la longitude (`Etc/GMT±n`, sans heure d'été). Le fuseau
/// réel d'un autre pays se donne explicitement.
pub fn default_timezone(lat: f64, lon: f64) -> String {
    const ZONES: [(&str, [f64; 4]); 8] = [
        // [lat min, lat max, lon min, lon max]
        ("Europe/Paris", [41.3, 51.1, -5.2, 9.6]),
        ("America/Guadeloupe", [15.8, 18.2, -63.2, -60.9]),
        ("America/Martinique", [14.3, 14.95, -61.3, -60.75]),
        ("America/Cayenne", [2.1, 5.9, -54.7, -51.5]),
        ("Indian/Reunion", [-21.5, -20.8, 55.1, 55.9]),
        ("Indian/Mayotte", [-13.1, -12.6, 44.9, 45.4]),
        ("America/Miquelon", [46.7, 47.2, -56.5, -56.1]),
        ("Pacific/Noumea", [-23.0, -19.5, 163.5, 168.2]),
    ];
    for (zone, [a, b, c, d]) in ZONES {
        if (a..=b).contains(&lat) && (c..=d).contains(&lon) {
            return zone.to_owned();
        }
    }
    // Les zones Etc/GMT+n sont à l'ouest de Greenwich (signe inversé, norme POSIX).
    match (lon / 15.0).round() as i32 {
        0 => "Etc/UTC".to_owned(),
        n if n > 0 => format!("Etc/GMT-{}", n.min(12)),
        n => format!("Etc/GMT+{}", (-n).min(12)),
    }
}

/// Fuseau IANA de nom `name`, s'il est connu.
pub fn time_zone(name: &str) -> Option<Tz> {
    Tz::get(name.trim()).ok()
}

/// Instant UTC (millisecondes Unix) d'une date et heure locales du fuseau `tz`. Une heure sautée
/// au passage à l'heure d'été est décalée d'autant (2 h 30 devient 3 h 30) ; une heure répétée
/// est prise à sa première occurrence. Une date avec décalage explicite (`…+02:00`, `…Z`) est
/// prise telle quelle.
pub fn instant(datetime: &str, tz: &Tz) -> Option<i64> {
    if !datetime.contains('T') {
        return None;
    }
    if let Ok(t) = datetime.parse::<Timestamp>() {
        return Some(t.as_millisecond());
    }
    let dt: DateTime = datetime.parse().ok()?;
    let t = tz.to_ambiguous_timestamp(dt).compatible().ok()?;
    Some(t.as_millisecond())
}

/// Heure locale normalisée `AAAA-MM-JJTHH:MM:SS` d'une saisie, dans le fuseau `tz`.
fn local_text(datetime: &str, tz: &Tz) -> Option<String> {
    let t = Timestamp::from_millisecond(instant(datetime, tz)?).ok()?;
    Some(tz.to_datetime(t).strftime("%Y-%m-%dT%H:%M:%S").to_string())
}

/// Fuseau d'une position enregistrée (Europe/Paris si le nom n'est plus connu).
pub fn zone(location: &Location) -> Tz {
    time_zone(&location.timezone)
        .or_else(|| time_zone("Europe/Paris"))
        .unwrap_or(Tz::UTC)
}

/// Position du soleil à `datetime` (heure locale du projet) au lieu `location`.
pub fn position_at(location: &Location, datetime: &str) -> Option<SunPosition> {
    let t = instant(datetime, &zone(location))?;
    Some(geom::position(t, location.lat, location.lon))
}

/// Heure locale normalisée de la saisie `datetime` au lieu du projet, avec les refus de
/// `sun.set` ; `path` : champ de la commande `command` mis en cause.
pub fn local_instant(
    site: &Site,
    datetime: &str,
    command: &str,
    path: &str,
) -> Result<String, CommandError> {
    let location = site.location.as_ref().ok_or_else(location_missing)?;
    local_text(datetime.trim(), &zone(location))
        .ok_or_else(|| invalid(command, path, "expected_local_datetime"))
}

/// Position du soleil réglée sur le terrain (`site.location` et `site.sun`), sinon `None`.
pub fn site_sun(site: &Site) -> Option<SunPosition> {
    position_at(site.location.as_ref()?, &site.sun.as_ref()?.datetime)
}

/// Date locale `AAAA-MM-JJ` valide.
pub fn parse_date(date: &str) -> Option<Date> {
    date.parse().ok()
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

// --- site.set_location -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LocationInput {
    /// Document visé.
    pub doc: String,
    /// Latitude en degrés, de -90 à 90 (nord positif).
    pub lat: f64,
    /// Longitude en degrés, de -180 à 180 (est positif).
    pub lon: f64,
    /// Fuseau horaire IANA (`Europe/Paris`) ; par défaut celui du lieu (France et outre-mer),
    /// sinon le fuseau théorique de la longitude.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LocationOutput {
    pub lat: f64,
    pub lon: f64,
    pub timezone: String,
}

pub struct SetLocation;
impl CommandInfo for SetLocation {
    type Input = LocationInput;
    type Output = LocationOutput;
    const NAME: &'static str = "site.set_location";
    const SUMMARY_KEY: &'static str = "site-set-location-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_location"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "lat": 47.32, "lon": 5.04}"#,
        output: r#"{"lat": 47.32, "lon": 5.04, "timezone": "Europe/Paris"}"#,
    }];
}

impl Mutation<Workspace> for SetLocation {
    fn run(
        &self,
        input: LocationInput,
        ws: &mut Workspace,
    ) -> Result<Done<LocationOutput>, CommandError> {
        if !input.lat.is_finite() || input.lat.abs() > 90.0 {
            return Err(invalid_location("lat"));
        }
        if !input.lon.is_finite() || input.lon.abs() > 180.0 {
            return Err(invalid_location("lon"));
        }
        let timezone = match input.timezone {
            Some(t) => time_zone(&t)
                .and_then(|z| z.iana_name().map(str::to_owned))
                .ok_or_else(|| invalid_location("timezone"))?,
            None => default_timezone(input.lat, input.lon),
        };
        let Location { lat, lon, .. } = location_at(input.lat, input.lon);
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.site.clone();
        p.site.location = Some(Location {
            lat,
            lon,
            timezone: timezone.clone(),
        });
        Ok(Done {
            output: LocationOutput { lat, lon, timezone },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- sun.set -----------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SunSetInput {
    /// Document visé.
    pub doc: String,
    /// Date et heure locales au fuseau du projet, `AAAA-MM-JJTHH:MM[:SS]` ; avec un décalage
    /// (`…+02:00`, `…Z`), convertie en heure locale.
    pub datetime: String,
}

/// Avertissement de `sun.set`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SunWarning {
    /// `sun_below_horizon` : soleil sous l'horizon, vue 3D en éclairage de nuit (REQ-06).
    pub code: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SunSetOutput {
    /// Heure locale enregistrée, `AAAA-MM-JJTHH:MM:SS`.
    pub datetime: String,
    /// Azimut du soleil, degrés depuis le nord géographique dans le sens horaire.
    pub azimuth_deg: f64,
    /// Hauteur du soleil au-dessus de l'horizon, degrés (réfraction comprise).
    pub elevation_deg: f64,
    /// Azimut du soleil sur le plan, degrés dans le sens horaire depuis le haut de la feuille
    /// (nord du projet pris en compte).
    pub plan_bearing_deg: f64,
    pub warnings: Vec<SunWarning>,
}

pub struct SunSet;
impl CommandInfo for SunSet {
    type Input = SunSetInput;
    type Output = SunSetOutput;
    const NAME: &'static str = "sun.set";
    const SUMMARY_KEY: &'static str = "sun-set-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input", "location_missing"];
}

impl Mutation<Workspace> for SunSet {
    fn run(
        &self,
        input: SunSetInput,
        ws: &mut Workspace,
    ) -> Result<Done<SunSetOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let datetime = local_instant(&p.site, &input.datetime, Self::NAME, "/datetime")?;
        let location = p.site.location.clone().ok_or_else(location_missing)?;
        let pos = position_at(&location, &datetime).expect("heure normalisée");
        let before = p.site.clone();
        p.site.sun = Some(SunSetting {
            datetime: datetime.clone(),
        });
        let north = p.site.north_deg.unwrap_or(0.0);
        let warnings = if pos.elevation_deg <= 0.0 {
            vec![SunWarning {
                code: "sun_below_horizon".into(),
            }]
        } else {
            Vec::new()
        };
        Ok(Done {
            output: SunSetOutput {
                datetime,
                azimuth_deg: round3(pos.azimuth_deg),
                elevation_deg: round3(pos.elevation_deg),
                plan_bearing_deg: round3((north + pos.azimuth_deg).rem_euclid(360.0)),
                warnings,
            },
            inverse: restore(&input.doc, before),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(SetLocation)?;
    reg.register_mutation(SunSet)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuseaux_par_defaut() {
        assert_eq!(default_timezone(47.32, 5.04), "Europe/Paris");
        assert_eq!(default_timezone(-20.88, 55.45), "Indian/Reunion");
        assert_eq!(default_timezone(16.24, -61.53), "America/Guadeloupe");
        assert_eq!(default_timezone(40.7, -74.0), "Etc/GMT+5");
        assert_eq!(default_timezone(35.7, 139.7), "Etc/GMT-9");
        assert_eq!(default_timezone(51.5, -0.1), "Etc/UTC");
        for (lat, lon) in [(47.32, 5.04), (40.7, -74.0), (35.7, 139.7), (0.0, 179.9)] {
            assert!(time_zone(&default_timezone(lat, lon)).is_some());
        }
    }

    #[test]
    fn heures_locales() {
        let paris = &time_zone("Europe/Paris").unwrap();
        // Heure d'été : UTC+2.
        let t = instant("2026-06-21T14:00", paris).unwrap();
        assert_eq!(t, instant("2026-06-21T12:00:00Z", paris).unwrap());
        // Heure sautée (29 mars 2026, 2 h 30) : prise une heure plus tard.
        assert_eq!(
            local_text("2026-03-29T02:30", paris).unwrap(),
            "2026-03-29T03:30:00"
        );
        assert_eq!(
            local_text("2026-12-21T11:00:00+00:00", paris).unwrap(),
            "2026-12-21T12:00:00"
        );
        assert!(instant("21/06/2026 14:00", paris).is_none());
    }
}
