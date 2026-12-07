//! Dates en UTC, ISO 8601 / RFC 3339 (`2026-12-07T13:45:00Z`), sans dépendance à l'horloge :
//! l'appelant fournit l'instant (commandes déterministes, compatibles wasm32).

/// Formate un instant (millisecondes depuis l'époque Unix) en `AAAA-MM-JJTHH:MM:SSZ`.
pub fn format_utc_millis(millis: i64) -> String {
    let secs = millis.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Date du calendrier grégorien d'un nombre de jours depuis le 1970-01-01 (algorithme public
/// « days_from_civil » inversé de H. Hinnant, http://howardhinnant.github.io/date_algorithms.html).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::format_utc_millis;

    #[test]
    fn dates_connues() {
        assert_eq!(format_utc_millis(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc_millis(951_782_400_000), "2000-02-29T00:00:00Z");
        assert_eq!(format_utc_millis(1_796_651_100_999), "2026-12-07T13:45:00Z");
        assert_eq!(format_utc_millis(-1000), "1969-12-31T23:59:59Z");
    }
}
