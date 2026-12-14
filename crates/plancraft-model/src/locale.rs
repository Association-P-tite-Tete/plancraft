//! Profil pays du projet (S23.2) : juridiction, langue des documents, locale, unités, papier,
//! monnaie, profil de TVA et conventions graphiques.
//!
//! Les valeurs par défaut viennent du pack de règles de la juridiction (manifeste, champ
//! `defaults`), complétées par une table intégrée par pays ; un champ fixé par l'utilisateur est
//! rangé dans `overridden` et survit aux changements de juridiction (REQ-03). Le profil ne
//! convertit jamais les longueurs stockées (INV-8) : il ne règle que l'affichage et les documents.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Système d'unités affiché.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnitSystem {
    /// Mètres, centimètres, mètres carrés.
    Metric,
    /// Pieds, pouces, pieds carrés.
    Imperial,
}

/// Format de papier par défaut des documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaperSize {
    /// ISO 216, 210 × 297 mm.
    A4,
    /// ISO 216, 297 × 420 mm.
    A3,
    /// 8,5 × 11 pouces.
    Letter,
    /// 8,5 × 14 pouces.
    Legal,
    /// 11 × 17 pouces.
    Tabloid,
}

/// Champ du profil pays.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LocaleField {
    DocLanguage,
    Locale,
    Units,
    Paper,
    Currency,
    VatProfile,
    GraphicConventions,
}

impl LocaleField {
    /// Champs réglables, dans l'ordre du profil.
    pub const ALL: [LocaleField; 7] = [
        Self::DocLanguage,
        Self::Locale,
        Self::Units,
        Self::Paper,
        Self::Currency,
        Self::VatProfile,
        Self::GraphicConventions,
    ];
}

/// Profil pays du projet (REQ-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LocaleProfile {
    /// Juridiction : ISO 3166-1 alpha-2 (pays) ou ISO 3166-2 (région, ex. `CA-QC`).
    #[schemars(regex(pattern = r"^[A-Z]{2}(-[A-Z0-9]{1,3})?$"))]
    pub jurisdiction: String,
    /// Langue des documents produits, code ISO 639 (ex. `fr`).
    #[schemars(regex(pattern = r"^[a-z]{2,3}$"))]
    pub doc_language: String,
    /// Locale des nombres et des dates, BCP 47 (ex. `fr-CA`).
    #[schemars(regex(pattern = r"^[a-z]{2,3}(-[A-Za-z0-9]{1,8})*$"))]
    pub locale: String,
    /// Système d'unités affiché.
    pub units: UnitSystem,
    /// Papier par défaut.
    pub paper: PaperSize,
    /// Monnaie, code ISO 4217 (ex. `EUR`).
    #[schemars(regex(pattern = r"^[A-Z]{3}$"))]
    pub currency: String,
    /// Profil de TVA (taux et mentions), identifiant du pays (ex. `fr`).
    #[schemars(length(min = 1))]
    pub vat_profile: String,
    /// Conventions graphiques (`data/graphics/<id>.json`, ex. `fr`).
    #[schemars(length(min = 1))]
    pub graphic_conventions: String,
    /// Champs fixés par l'utilisateur : gardés quand la juridiction change (REQ-03).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overridden: Vec<LocaleField>,
}

/// Valeurs par défaut d'un pack (manifeste `pack.json`, champ `defaults`) : chaque champ absent
/// est repris du pack parent, puis de la table intégrée du pays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LocaleDefaults {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<UnitSystem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<PaperSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vat_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphic_conventions: Option<String>,
}

/// Pays d'une juridiction : `CA-QC` → `CA`.
pub fn jurisdiction_country(jurisdiction: &str) -> &str {
    jurisdiction.split('-').next().unwrap_or(jurisdiction)
}

/// Langue (sous-étiquette primaire) d'une étiquette BCP 47 : `fr-CA` → `fr`.
pub fn primary_language(tag: &str) -> &str {
    tag.split('-').next().unwrap_or(tag)
}

impl LocaleProfile {
    /// Profil intégré d'un pays, sans pack : table de repli (les packs la précisent).
    pub fn builtin(country: &str) -> Self {
        let (locale, units, paper, currency) = match country {
            "FR" => ("fr-FR", UnitSystem::Metric, PaperSize::A4, "EUR"),
            "BE" => ("fr-BE", UnitSystem::Metric, PaperSize::A4, "EUR"),
            "LU" => ("fr-LU", UnitSystem::Metric, PaperSize::A4, "EUR"),
            "CH" => ("fr-CH", UnitSystem::Metric, PaperSize::A4, "CHF"),
            "CA" => ("fr-CA", UnitSystem::Metric, PaperSize::Letter, "CAD"),
            "US" => ("en-US", UnitSystem::Imperial, PaperSize::Letter, "USD"),
            "GB" => ("en-GB", UnitSystem::Metric, PaperSize::A4, "GBP"),
            _ => ("en", UnitSystem::Metric, PaperSize::A4, "EUR"),
        };
        let id = country.to_ascii_lowercase();
        Self {
            jurisdiction: country.to_owned(),
            doc_language: primary_language(locale).to_owned(),
            locale: locale.to_owned(),
            units,
            paper,
            currency: currency.to_owned(),
            vat_profile: id.clone(),
            graphic_conventions: id,
            overridden: Vec::new(),
        }
    }

    /// Profil d'un projet créé avec `country` et `language` (S23.2/REQ-04) : profil intégré du
    /// pays ; une langue qui diffère de la sienne est un choix de l'utilisateur.
    pub fn for_project(country: &str, language: &str) -> Self {
        let mut p = Self::builtin(country);
        if primary_language(language) != p.doc_language {
            p.doc_language = primary_language(language).to_owned();
            p.overridden.push(LocaleField::DocLanguage);
        }
        if language.contains('-') && language != p.locale {
            p.locale = language.to_owned();
            p.overridden.push(LocaleField::Locale);
        }
        p
    }

    /// Applique les valeurs d'un pack aux champs qui ne sont pas fixés par l'utilisateur.
    pub fn apply(&mut self, d: &LocaleDefaults) {
        let free = |f: LocaleField, overridden: &[LocaleField]| !overridden.contains(&f);
        let o = self.overridden.clone();
        if let (Some(v), true) = (&d.doc_language, free(LocaleField::DocLanguage, &o)) {
            self.doc_language = v.clone();
        }
        if let (Some(v), true) = (&d.locale, free(LocaleField::Locale, &o)) {
            self.locale = v.clone();
        }
        if let (Some(v), true) = (d.units, free(LocaleField::Units, &o)) {
            self.units = v;
        }
        if let (Some(v), true) = (d.paper, free(LocaleField::Paper, &o)) {
            self.paper = v;
        }
        if let (Some(v), true) = (&d.currency, free(LocaleField::Currency, &o)) {
            self.currency = v.clone();
        }
        if let (Some(v), true) = (&d.vat_profile, free(LocaleField::VatProfile, &o)) {
            self.vat_profile = v.clone();
        }
        if let (Some(v), true) = (
            &d.graphic_conventions,
            free(LocaleField::GraphicConventions, &o),
        ) {
            self.graphic_conventions = v.clone();
        }
    }

    /// Valeur d'un champ sous forme de valeurs par défaut (un seul champ renseigné).
    pub fn field(&self, f: LocaleField) -> LocaleDefaults {
        let mut d = LocaleDefaults::default();
        match f {
            LocaleField::DocLanguage => d.doc_language = Some(self.doc_language.clone()),
            LocaleField::Locale => d.locale = Some(self.locale.clone()),
            LocaleField::Units => d.units = Some(self.units),
            LocaleField::Paper => d.paper = Some(self.paper),
            LocaleField::Currency => d.currency = Some(self.currency.clone()),
            LocaleField::VatProfile => d.vat_profile = Some(self.vat_profile.clone()),
            LocaleField::GraphicConventions => {
                d.graphic_conventions = Some(self.graphic_conventions.clone())
            }
        }
        d
    }

    /// Langue des documents au format de `Project.language` : la locale si elle est de la même
    /// langue, sinon la langue seule.
    pub fn document_language(&self) -> String {
        if primary_language(&self.locale) == self.doc_language {
            self.locale.clone()
        } else {
            self.doc_language.clone()
        }
    }
}
