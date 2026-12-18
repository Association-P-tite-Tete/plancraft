//! Profil pays du projet (S23.2) : `project.set_locale`, `project.get_locale`.
//!
//! Une juridiction choisit les valeurs par défaut de son pack (manifeste, champ `defaults`, du
//! pack le plus général au plus précis, sur la table intégrée du pays). Un champ fixé par
//! l'appelant est rangé dans `overridden` et gardé quand la juridiction change ; `null` le rend au
//! pack. Le pays (`country`) et la langue des documents (`language`) du projet suivent le profil.
//! Rien n'est converti : les longueurs restent en millimètres (INV-8).

use plancraft_model::{
    jurisdiction_country, LocaleDefaults, LocaleField, LocaleProfile, PaperSize, Project,
    UnitSystem,
};
use plancraft_rules::{is_jurisdiction, Referential};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::regulatory::RegulatoryOutput;
use crate::template::present;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Profil d'une juridiction : table intégrée du pays, puis valeurs des packs de la chaîne du plus
/// général au plus précis ; les champs fixés de `current` sont gardés. `None` : aucun pack chargé
/// pour cette juridiction ni pour son pays.
pub fn resolve(
    refs: &Referential,
    jurisdiction: &str,
    current: &LocaleProfile,
) -> Option<LocaleProfile> {
    // Le pack sans pays (S23.3) n'a pas de régions.
    if plancraft_rules::is_no_jurisdiction(jurisdiction)
        && jurisdiction != plancraft_rules::NO_JURISDICTION
    {
        return None;
    }
    let chain = refs.chain(jurisdiction);
    if chain.is_empty() {
        return None;
    }
    let mut p = LocaleProfile::builtin(jurisdiction_country(jurisdiction));
    p.jurisdiction = jurisdiction.to_owned();
    for pack in chain.iter().rev() {
        if let Some(d) = &pack.manifest.defaults {
            p.apply(d);
        }
    }
    for f in &current.overridden {
        p.apply(&current.field(*f));
    }
    p.overridden = current.overridden.clone();
    Some(p)
}

/// Donne au projet le profil `locale`, et en dérive son pays et sa langue des documents.
pub(crate) fn install(p: &mut Project, locale: LocaleProfile) {
    p.country = jurisdiction_country(&locale.jurisdiction).to_owned();
    p.language = locale.document_language();
    p.locale = locale;
}

/// Profil d'un nouveau projet (REQ-01, REQ-04) : celui du pack du pays s'il en existe un.
pub(crate) fn initial(refs: &Referential, p: &mut Project) {
    let current = p.locale.clone();
    if let Some(l) = resolve(refs, &current.jurisdiction, &current) {
        install(p, l);
    }
}

/// Langues des documents disponibles : celles des catalogues de messages.
fn languages() -> Vec<&'static str> {
    crate::i18n::languages().collect()
}

/// Profil pays renvoyé par les commandes.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LocaleView {
    #[serde(flatten)]
    pub profile: LocaleProfile,
    /// Partie française (REQ-07) : profil réglementaire et date de référence de S18.9, pour une
    /// juridiction française.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regulatory: Option<RegulatoryOutput>,
}

/// Sortie de `project.set_locale` et `project.get_locale`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LocaleOutput {
    pub locale: LocaleView,
}

fn output(p: &Project) -> LocaleOutput {
    LocaleOutput {
        locale: LocaleView {
            profile: p.locale.clone(),
            regulatory: (jurisdiction_country(&p.locale.jurisdiction) == "FR")
                .then(|| crate::regulatory::output(p)),
        },
    }
}

// --- project.set_locale ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Document visé.
    pub doc: String,
    /// Juridiction : ISO 3166-1 alpha-2 (`FR`) ou ISO 3166-2 (`CA-QC`), ou `none` (pack sans
    /// pays, juridiction `ZZ`) ; ses valeurs par défaut remplacent les champs non fixés. Absente :
    /// inchangée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<String>,
    /// Langue des documents (`fr`, `en`) ; `null` : celle du pack ; absente : inchangée.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub doc_language: Option<Option<String>>,
    /// Locale des nombres et des dates, BCP 47 (`fr-CA`) ; `null` : celle du pack.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub locale: Option<Option<String>>,
    /// Unités : `metric`, `imperial` ; `null` : celles du pack.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<UnitSystem>")]
    pub units: Option<Option<UnitSystem>>,
    /// Papier : `a4`, `a3`, `letter`, `legal`, `tabloid` ; `null` : celui du pack.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<PaperSize>")]
    pub paper: Option<Option<PaperSize>>,
    /// Monnaie ISO 4217 (`EUR`) ; `null` : celle du pack.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub currency: Option<Option<String>>,
    /// Profil de TVA ; `null` : celui du pack.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub vat_profile: Option<Option<String>>,
    /// Conventions graphiques ; `null` : celles du pack.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub graphic_conventions: Option<Option<String>>,
}

fn invalid(field: &str) -> CommandError {
    crate::wall::invalid(ProjectSetLocale::NAME, &format!("/{field}"))
}

fn bcp47(s: &str) -> bool {
    let mut parts = s.split('-');
    let first = parts.next().unwrap_or("");
    (2..=3).contains(&first.len())
        && first.bytes().all(|c| c.is_ascii_lowercase())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_alphanumeric()))
}

pub struct ProjectSetLocale;
impl CommandInfo for ProjectSetLocale {
    type Input = SetInput;
    type Output = LocaleOutput;
    const NAME: &'static str = "project.set_locale";
    const SUMMARY_KEY: &'static str = "project-set-locale-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "unknown_jurisdiction",
        "unknown_language",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for ProjectSetLocale {
    fn run(
        &self,
        mut input: SetInput,
        ws: &mut Workspace,
    ) -> Result<Done<LocaleOutput>, CommandError> {
        // `none` : pack sans pays (S23.3), juridiction ZZ.
        if let Some(j) = &mut input.jurisdiction {
            *j = plancraft_rules::canonical_jurisdiction(j).to_owned();
        }
        // Contrôles avant toute modification (REQ-05 : profil inchangé en cas d'erreur).
        if let Some(j) = &input.jurisdiction {
            if !is_jurisdiction(j) {
                return Err(invalid("jurisdiction"));
            }
        }
        if let Some(Some(l)) = &input.doc_language {
            if !languages().contains(&l.as_str()) {
                return Err(CommandError::new("unknown_language")
                    .param("language", l.clone())
                    .param("allowed", languages().join(", "))
                    .at("/doc_language"));
            }
        }
        if let Some(Some(l)) = &input.locale {
            if !bcp47(l) {
                return Err(invalid("locale"));
            }
        }
        if let Some(Some(c)) = &input.currency {
            if c.len() != 3 || !c.bytes().all(|b| b.is_ascii_uppercase()) {
                return Err(invalid("currency"));
            }
        }
        for (name, v) in [
            ("vat_profile", &input.vat_profile),
            ("graphic_conventions", &input.graphic_conventions),
        ] {
            if matches!(v, Some(Some(s)) if s.trim().is_empty()) {
                return Err(invalid(name));
            }
        }

        let p = &ws.doc(&input.doc)?.project;
        let before = Restore {
            doc: input.doc.clone(),
            locale: p.locale.clone(),
            country: p.country.clone(),
            language: p.language.clone(),
        };
        // Champs fixés : ajoutés avec leur valeur, retirés par `null`.
        let mut wanted = p.locale.clone();
        let mut set = |f: LocaleField, given: Option<LocaleDefaults>, cleared: bool| {
            if let Some(d) = given {
                let kept = std::mem::take(&mut wanted.overridden);
                wanted.apply(&d);
                wanted.overridden = kept;
                if !wanted.overridden.contains(&f) {
                    wanted.overridden.push(f);
                }
            } else if cleared {
                wanted.overridden.retain(|g| *g != f);
            }
        };
        macro_rules! field {
            ($f:expr, $v:expr, $make:expr) => {
                match $v {
                    Some(Some(x)) => set($f, Some($make(x)), false),
                    Some(None) => set($f, None, true),
                    None => {}
                }
            };
        }
        field!(LocaleField::DocLanguage, input.doc_language, |x| {
            LocaleDefaults {
                doc_language: Some(x),
                ..Default::default()
            }
        });
        field!(LocaleField::Locale, input.locale, |x| LocaleDefaults {
            locale: Some(x),
            ..Default::default()
        });
        field!(LocaleField::Units, input.units, |x| LocaleDefaults {
            units: Some(x),
            ..Default::default()
        });
        field!(LocaleField::Paper, input.paper, |x| LocaleDefaults {
            paper: Some(x),
            ..Default::default()
        });
        field!(LocaleField::Currency, input.currency, |x| LocaleDefaults {
            currency: Some(x),
            ..Default::default()
        });
        field!(LocaleField::VatProfile, input.vat_profile, |x| {
            LocaleDefaults {
                vat_profile: Some(x),
                ..Default::default()
            }
        });
        field!(
            LocaleField::GraphicConventions,
            input.graphic_conventions,
            |x| LocaleDefaults {
                graphic_conventions: Some(x),
                ..Default::default()
            }
        );
        wanted.overridden.sort();
        let jurisdiction = input
            .jurisdiction
            .clone()
            .unwrap_or_else(|| wanted.jurisdiction.clone());
        let locale = resolve(ws.referential(), &jurisdiction, &wanted).ok_or_else(|| {
            CommandError::new("unknown_jurisdiction")
                .param("jurisdiction", jurisdiction.clone())
                .param(
                    "loaded",
                    ws.referential()
                        .packs()
                        .iter()
                        .map(|p| p.jurisdiction().to_owned())
                        .collect::<Vec<_>>()
                        .join(", "),
                )
                .at("/jurisdiction")
        })?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        install(p, locale);
        Ok(Done {
            output: output(p),
            inverse: Inverse::new(ProjectRestoreLocale::NAME, before),
        })
    }
}

// --- project.restore_locale ------------------------------------------------------------------

/// Entrée de `project.restore_locale` : profil, pays et langue à remettre tels quels.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Restore {
    /// Document visé.
    pub doc: String,
    /// Profil complet.
    pub locale: LocaleProfile,
    /// Pays du projet.
    pub country: String,
    /// Langue des documents du projet.
    pub language: String,
}

pub struct ProjectRestoreLocale;
impl CommandInfo for ProjectRestoreLocale {
    type Input = Restore;
    type Output = LocaleOutput;
    const NAME: &'static str = "project.restore_locale";
    const SUMMARY_KEY: &'static str = "project-restore-locale-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Mutation<Workspace> for ProjectRestoreLocale {
    fn run(&self, input: Restore, ws: &mut Workspace) -> Result<Done<LocaleOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = Restore {
            doc: input.doc.clone(),
            locale: std::mem::replace(&mut p.locale, input.locale),
            country: std::mem::replace(&mut p.country, input.country),
            language: std::mem::replace(&mut p.language, input.language),
        };
        Ok(Done {
            output: output(p),
            inverse: Inverse::new(Self::NAME, before),
        })
    }
}

// --- project.get_locale ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Document visé.
    pub doc: String,
}

pub struct ProjectGetLocale;
impl CommandInfo for ProjectGetLocale {
    type Input = GetInput;
    type Output = LocaleOutput;
    const NAME: &'static str = "project.get_locale";
    const SUMMARY_KEY: &'static str = "project-get-locale-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for ProjectGetLocale {
    fn run(&self, input: GetInput, ws: &Workspace) -> Result<LocaleOutput, CommandError> {
        Ok(output(&ws.doc(&input.doc)?.project))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ProjectSetLocale)?;
    reg.register_mutation(ProjectRestoreLocale)?;
    reg.register_query(ProjectGetLocale)
}
