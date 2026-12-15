//! Langue de l'interface (S14.1/REQ-10) : celle du système si un catalogue existe, sinon le
//! français.

/// Langue de l'interface pour la langue système `locale` (`en-US`, `en_GB.UTF-8`, `de`…).
pub fn ui_language(locale: Option<&str>) -> String {
    let wanted = locale
        .map(|l| {
            l.split(['-', '_', '.', '@'])
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase()
        })
        .unwrap_or_default();
    if plancraft_i18n::languages().any(|l| l == wanted) {
        wanted
    } else {
        plancraft_i18n::DEFAULT_LANG.to_owned()
    }
}
