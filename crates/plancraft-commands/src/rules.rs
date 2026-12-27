//! Référentiel de règles sourcées (S18.1) : `rules.list`, `rules.get`, `rules.check`,
//! `rules.explain` ; packs par juridiction (S23.1) : `rules.packs.list`, `rules.packs.load`.
//!
//! Les règles viennent des packs de `plancraft-rules` (`data/rules/<juridiction>/`, embarqués)
//! et des packs chargés à chaud dans la session. La date de référence est celle du jour (horloge
//! de l'hôte), sauf pour `rules.check` qui lit les règles à la date de référence du projet et
//! selon son profil réglementaire (S18.9). Tout résultat qui
//! utilise une règle non vérifiée porte `rule_unverified`. `rules.check` dit aussi combien de règles
//! il a comparées au projet et lesquelles il n'évalue pas : une liste d'écarts vide ne vaut pas
//! « conforme ».

use std::collections::BTreeMap;

use plancraft_rules::{
    is_jurisdiction, Pack, Parameter, Resolved, RuleError, RuleWarning, RulesReport, Source, Status,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry, Session};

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

/// Règle `id` pour une juridiction donnée, ou pour le pays du préfixe de l'identifiant.
fn resolve<'a>(
    ws: &'a Workspace,
    id: &str,
    jurisdiction: Option<&str>,
    date: &str,
    command: &str,
) -> Result<Resolved<'a>, CommandError> {
    let refs = ws.referential();
    let jurisdiction = jurisdiction.map(plancraft_rules::canonical_jurisdiction);
    if jurisdiction.is_some_and(|j| !is_jurisdiction(j)) {
        return Err(crate::wall::invalid(command, "/jurisdiction"));
    }
    match jurisdiction {
        Some(j) => refs.resolve(j, id, date),
        None => refs.get(id, date),
    }
    .map_err(|e| command_error(e, "/id"))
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
    /// Seulement les règles du pack de cette juridiction (S23.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<String>,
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
    /// Juridiction du pack qui porte la règle (S23.1).
    pub jurisdiction: String,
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
        let rules =
            ws.referential()
                .packs()
                .iter()
                .filter(|p| {
                    input.jurisdiction.as_ref().is_none_or(|j| {
                        plancraft_rules::canonical_jurisdiction(j) == p.jurisdiction()
                    })
                })
                .flat_map(|p| p.rules().iter().map(move |r| (p.jurisdiction(), r)))
                .filter(|(_, r)| input.country.as_ref().is_none_or(|c| *c == r.country))
                .filter(|(_, r)| input.domain.as_ref().is_none_or(|d| *d == r.domain))
                .filter_map(|(jurisdiction, r)| {
                    let v = r.versions.iter().find(|v| v.valid_on(&date)).or_else(|| {
                        r.versions
                            .iter()
                            .max_by(|a, b| a.valid_from.cmp(&b.valid_from))
                    })?;
                    (input.status.is_none_or(|s| s == v.status)).then(|| ListedRule {
                        id: r.id.clone(),
                        country: r.country.clone(),
                        jurisdiction: jurisdiction.to_owned(),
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
    /// Juridiction (ISO 3166-1 alpha-2 ou ISO 3166-2) ; par défaut le pays du préfixe de
    /// l'identifiant. Une région hérite des règles de son parent (S23.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<String>,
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
    /// Juridiction du pack qui a servi la règle (S23.1).
    pub jurisdiction: String,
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
            jurisdiction: r.jurisdiction.to_owned(),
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
        let r = resolve(
            ws,
            &input.id,
            input.jurisdiction.as_deref(),
            &date,
            Self::NAME,
        )?;
        Ok(GetOutput {
            warnings: r.warning().into_iter().collect(),
            rule: r.into(),
        })
    }
}

// --- rules.check -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("x-plancraft-check" = {"output": "findings"}))]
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
    type Output = RulesReport;
    const NAME: &'static str = "rules.check";
    const SUMMARY_KEY: &'static str = "rules-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for RulesCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<RulesReport, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        // Date de référence et profil du projet (S18.9) ; sans profil, `profile_missing`.
        let mut report = crate::rule_measure::check(p, ws.referential(), input.domains.as_deref())?;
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
    /// Juridiction ; par défaut le pays du préfixe de l'identifiant (S23.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<String>,
    /// Langue du résumé (BCP 47) ; par défaut celle du pays de la règle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExplainOutput {
    pub id: String,
    /// Juridiction du pack qui a servi la règle (S23.1).
    pub jurisdiction: String,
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
    const ERRORS: &'static [&'static str] = &[
        "rule_not_found",
        "rule_missing_for_country",
        "invalid_input",
    ];
}

impl Query<Workspace> for RulesExplain {
    fn run(&self, input: ExplainInput, ws: &Workspace) -> Result<ExplainOutput, CommandError> {
        let r = resolve(
            ws,
            &input.id,
            input.jurisdiction.as_deref(),
            &today(ws),
            Self::NAME,
        )?;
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
            jurisdiction: r.jurisdiction.to_owned(),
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

// --- rules.packs.list ------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PacksListInput {}

/// Pack chargé.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedPack {
    /// ISO 3166-1 alpha-2 (pays) ou ISO 3166-2 (région) ; `ZZ` pour le pack sans pays.
    pub jurisdiction: String,
    /// Autre nom du pack : `none` pour le pack sans pays (S23.3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    /// Pack parent déclaré par le manifeste.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub version: String,
    /// Date de publication `AAAA-MM-JJ`.
    pub published_on: String,
    pub languages: Vec<String>,
    pub domains: Vec<String>,
    /// Nombre de règles du pack.
    pub rules: usize,
    /// Nombre de règles dont la version en vigueur aujourd'hui est vérifiée.
    pub verified: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PacksListOutput {
    /// Packs embarqués et chargés à chaud, triés par juridiction.
    pub packs: Vec<ListedPack>,
}

pub struct RulesPacksList;
impl CommandInfo for RulesPacksList {
    type Input = PacksListInput;
    type Output = PacksListOutput;
    const NAME: &'static str = "rules.packs.list";
    const SUMMARY_KEY: &'static str = "rules-packs-list-summary";
}

impl Query<Workspace> for RulesPacksList {
    fn run(&self, _: PacksListInput, ws: &Workspace) -> Result<PacksListOutput, CommandError> {
        let date = today(ws);
        let packs = ws
            .referential()
            .packs()
            .iter()
            .map(|p| ListedPack {
                jurisdiction: p.manifest.jurisdiction.clone(),
                alias: plancraft_rules::is_no_jurisdiction(p.jurisdiction())
                    .then(|| plancraft_rules::NO_JURISDICTION_ALIAS.to_owned()),
                parent: p.manifest.parent.clone(),
                version: p.manifest.version.clone(),
                published_on: p.manifest.published_on.clone(),
                languages: p.manifest.languages.clone(),
                domains: p.manifest.domains.clone(),
                rules: p.rules().len(),
                verified: p.verified(&date),
            })
            .collect();
        Ok(PacksListOutput { packs })
    }
}

// --- rules.packs.load ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PacksLoadInput {
    /// Dossier du pack (`…/<juridiction>/`, avec `pack.json` et un `<domaine>.json` par domaine).
    #[schemars(length(min = 1))]
    pub path: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PacksLoadOutput {
    pub jurisdiction: String,
    /// Nombre de règles chargées.
    pub rules: usize,
}

pub struct RulesPacksLoad;
impl CommandInfo for RulesPacksLoad {
    type Input = PacksLoadInput;
    type Output = PacksLoadOutput;
    const NAME: &'static str = "rules.packs.load";
    const SUMMARY_KEY: &'static str = "rules-packs-load-summary";
    const ERRORS: &'static [&'static str] = &[
        "invalid_pack",
        "pack_conflict",
        "file_not_found",
        "io_error",
    ];
}

impl Session<Workspace> for RulesPacksLoad {
    fn run(
        &self,
        input: PacksLoadInput,
        ws: &mut Workspace,
    ) -> Result<PacksLoadOutput, CommandError> {
        let dir = input.path.trim_end_matches(['/', '\\']);
        let base = dir.rsplit(['/', '\\']).next().unwrap_or(dir).to_owned();
        let env = ws.env();
        let mut read = |name: &str| -> Result<String, RuleError> {
            let path = format!("{dir}/{name}");
            let bytes = env.read_file(&path).map_err(|e| {
                RuleError::new(e.code)
                    .param("path", e.path)
                    .param("detail", e.detail)
            })?;
            String::from_utf8(bytes).map_err(|e| RuleError::invalid_pack(&path, "", e.to_string()))
        };
        let manifest = read(plancraft_rules::MANIFEST).map_err(|e| command_error(e, "/path"))?;
        let pack = Pack::parse(dir, &manifest, &mut read).map_err(|e| command_error(e, "/path"))?;
        if !pack.jurisdiction().eq_ignore_ascii_case(&base) {
            return Err(command_error(
                RuleError::invalid_pack(
                    &format!("{dir}/{}", plancraft_rules::MANIFEST),
                    "/jurisdiction",
                    format!("le dossier {base} ne porte pas le nom de sa juridiction"),
                ),
                "/path",
            ));
        }
        let out = PacksLoadOutput {
            jurisdiction: pack.jurisdiction().to_owned(),
            rules: pack.rules().len(),
        };
        ws.add_rule_pack(pack)
            .map_err(|e| command_error(e, "/path"))?;
        Ok(out)
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(RulesList)?;
    reg.register_query(RulesGet)?;
    reg.register_query(RulesCheck)?;
    reg.register_query(RulesExplain)?;
    reg.register_query(RulesPacksList)?;
    reg.register_session(RulesPacksLoad)
}
