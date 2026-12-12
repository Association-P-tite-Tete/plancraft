//! Référentiel de règles sourcées (S18.1) : `rules.list`, `rules.get`, `rules.check`,
//! `rules.explain`.
//!
//! Les règles viennent des packs embarqués de `plancraft-rules` (`data/rules/<pays>/`). La date
//! de référence est celle du jour (horloge de l'hôte), sauf pour `rules.check` qui lit les règles
//! à la date de référence du projet et selon son profil réglementaire (S18.9). Tout résultat qui
//! utilise une règle non vérifiée porte `rule_unverified`.

use std::collections::BTreeMap;

use plancraft_rules::{
    CheckReport, Parameter, Referential, Resolved, RuleError, RuleWarning, Source, Status,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry};

/// Date du jour `AAAA-MM-JJ`.
fn today(ws: &Workspace) -> String {
    ws.now().0[..10].to_owned()
}

fn command_error(e: RuleError, path: &str) -> CommandError {
    let mut c = CommandError::new(e.code);
    for (k, v) in e.params {
        c = c.param(&k, v);
    }
    c.at(path)
}

fn date_ok(d: &str) -> bool {
    d.len() == 10
        && d.chars().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                c == '-'
            } else {
                c.is_ascii_digit()
            }
        })
}

// --- rules.list ------------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Pays (ISO 3166-1 alpha-2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// Statut de la version en vigueur aujourd'hui.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedRule {
    pub id: String,
    pub country: String,
    pub domain: String,
    /// Statut de la version en vigueur aujourd'hui (sinon de la plus récente).
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verified_on: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub rules: Vec<ListedRule>,
}

pub struct RulesList;
impl CommandInfo for RulesList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "rules.list";
    const SUMMARY_KEY: &'static str = "rules-list-summary";
}

impl Query<Workspace> for RulesList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let date = today(ws);
        let rules = Referential::builtin()
            .rules()
            .iter()
            .filter(|r| input.country.as_ref().is_none_or(|c| *c == r.country))
            .filter(|r| input.domain.as_ref().is_none_or(|d| *d == r.domain))
            .filter_map(|r| {
                let v = r.versions.iter().find(|v| v.valid_on(&date)).or_else(|| {
                    r.versions
                        .iter()
                        .max_by(|a, b| a.valid_from.cmp(&b.valid_from))
                })?;
                (input.status.is_none_or(|s| s == v.status)).then(|| ListedRule {
                    id: r.id.clone(),
                    country: r.country.clone(),
                    domain: r.domain.clone(),
                    status: v.status,
                    verified_on: v.verified_on.clone(),
                })
            })
            .collect();
        Ok(ListOutput { rules })
    }
}

// --- rules.get -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Identifiant `pays.domaine.nom`.
    pub id: String,
    /// Date `AAAA-MM-JJ` ; par défaut aujourd'hui.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^\d{4}-\d{2}-\d{2}$"))]
    pub date: Option<String>,
}

/// Règle dans sa version en vigueur à une date.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RuleAtDate {
    pub id: String,
    pub country: String,
    pub domain: String,
    /// `regulation` ou `practice` (règle de l'art, non obligatoire).
    pub nature: plancraft_rules::Nature,
    pub valid_from: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
    pub parameters: BTreeMap<String, Parameter>,
    pub source: Source,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verified_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verified_by: Option<String>,
}

impl From<Resolved<'_>> for RuleAtDate {
    fn from(r: Resolved<'_>) -> Self {
        let v = r.version;
        Self {
            id: r.rule.id.clone(),
            country: r.rule.country.clone(),
            domain: r.rule.domain.clone(),
            nature: r.rule.nature,
            valid_from: v.valid_from.clone(),
            valid_until: v.valid_until.clone(),
            parameters: v.parameters.clone(),
            source: v.source.clone(),
            status: v.status,
            verified_on: v.verified_on.clone(),
            verified_by: v.verified_by.clone(),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct GetOutput {
    pub rule: RuleAtDate,
    /// `rule_unverified` si la version n'est pas vérifiée.
    pub warnings: Vec<RuleWarning>,
}

pub struct RulesGet;
impl CommandInfo for RulesGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "rules.get";
    const SUMMARY_KEY: &'static str = "rules-get-summary";
    const ERRORS: &'static [&'static str] = &[
        "rule_not_found",
        "rule_missing_for_country",
        "invalid_input",
    ];
}

impl Query<Workspace> for RulesGet {
    fn run(&self, input: GetInput, ws: &Workspace) -> Result<GetOutput, CommandError> {
        let date = input.date.unwrap_or_else(|| today(ws));
        if !date_ok(&date) {
            return Err(crate::wall::invalid(Self::NAME, "/date"));
        }
        let r = Referential::builtin()
            .get(&input.id, &date)
            .map_err(|e| command_error(e, "/id"))?;
        Ok(GetOutput {
            warnings: r.warning().into_iter().collect(),
            rule: r.into(),
        })
    }
}

// --- rules.check -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckInput {
    /// Document visé.
    pub doc: String,
    /// Seulement ces domaines (`surface`, `accessibility`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domains: Option<Vec<String>>,
}

pub struct RulesCheck;
impl CommandInfo for RulesCheck {
    type Input = CheckInput;
    type Output = CheckReport;
    const NAME: &'static str = "rules.check";
    const SUMMARY_KEY: &'static str = "rules-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for RulesCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckReport, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        // Date de référence et profil du projet (S18.9) ; sans profil, `profile_missing`.
        let mut report = plancraft_rules::check(
            Referential::builtin(),
            p,
            input.domains.as_deref(),
            p.reference_date(),
        );
        report
            .warnings
            .splice(0..0, plancraft_rules::profile_warning(p));
        Ok(report)
    }
}

// --- rules.explain ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExplainInput {
    pub id: String,
    /// Langue du résumé (BCP 47) ; par défaut celle du pays de la règle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExplainOutput {
    pub id: String,
    /// Résumé reformulé (jamais un extrait de norme payante).
    pub summary: String,
    /// Langue du résumé rendu.
    pub language: String,
    pub parameters: BTreeMap<String, Parameter>,
    pub source: Source,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verified_on: Option<String>,
    pub status: Status,
    /// `rule_unverified`, et `translation_missing` si le résumé est dans la langue du pays faute
    /// de traduction.
    pub warnings: Vec<RuleWarning>,
}

pub struct RulesExplain;
impl CommandInfo for RulesExplain {
    type Input = ExplainInput;
    type Output = ExplainOutput;
    const NAME: &'static str = "rules.explain";
    const SUMMARY_KEY: &'static str = "rules-explain-summary";
    const ERRORS: &'static [&'static str] = &["rule_not_found", "rule_missing_for_country"];
}

impl Query<Workspace> for RulesExplain {
    fn run(&self, input: ExplainInput, ws: &Workspace) -> Result<ExplainOutput, CommandError> {
        let r = Referential::builtin()
            .get(&input.id, &today(ws))
            .map_err(|e| command_error(e, "/id"))?;
        let origin = plancraft_rules::origin_language(&r.rule.country);
        let wanted = input
            .language
            .as_deref()
            .map_or(origin, |l| l.split('-').next().unwrap_or(l));
        let mut warnings: Vec<RuleWarning> = r.warning().into_iter().collect();
        let (language, summary) = match r.rule.summary.get(wanted) {
            Some(s) => (wanted, s),
            None => {
                warnings.push(RuleWarning {
                    code: "translation_missing".to_owned(),
                    rule_id: r.rule.id.clone(),
                });
                (origin, &r.rule.summary[origin])
            }
        };
        Ok(ExplainOutput {
            id: r.rule.id.clone(),
            summary: summary.clone(),
            language: language.to_owned(),
            parameters: r.version.parameters.clone(),
            source: r.version.source.clone(),
            verified_on: r.version.verified_on.clone(),
            status: r.version.status,
            warnings,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(RulesList)?;
    reg.register_query(RulesGet)?;
    reg.register_query(RulesCheck)?;
    reg.register_query(RulesExplain)
}
