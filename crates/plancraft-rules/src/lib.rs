//! Référentiel de règles sourcées de PlanCraft (S18.1).
//!
//! Toute valeur réglementaire (seuil de hauteur, largeur de passage…) vient d'un fichier de
//! données versionné, jamais du code (INV-7). Une règle porte un identifiant `pays.domaine.nom`,
//! un résumé reformulé par langue et des **versions datées** : chacune a ses paramètres, sa source
//! (texte, article, version, lien), son statut (`verified` / `unverified`) et, si elle est
//! vérifiée, la date et le nom de la personne qui l'a vérifiée.
//!
//! Les règles sont rangées en **packs par juridiction** : `data/rules/<pays>/<domaine>.json`,
//! validés par `data/rules/schema.json`. Le choix de version se fait par date : `valid_from`
//! inclus, `valid_until` exclu. Une règle absente pour un pays ou une date n'a **jamais** de
//! valeur par défaut (`rule_missing_for_country`).
//!
//! Sans dépendance au système : compile pour le navigateur (packs embarqués).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use plancraft_model::{Project, ProjectId, RegulatoryProfile};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Schéma des fichiers de règles.
pub const SCHEMA: &str = include_str!("../../../data/rules/schema.json");

/// Packs embarqués : `(chemin sous data/rules/, contenu)`. Tout fichier ajouté sous
/// `data/rules/` doit figurer ici (vérifié par les tests).
pub const BUILTIN_FILES: &[(&str, &str)] = &[
    (
        "fr/decence.json",
        include_str!("../../../data/rules/fr/decence.json"),
    ),
    (
        "fr/safety.json",
        include_str!("../../../data/rules/fr/safety.json"),
    ),
    (
        "fr/stairs.json",
        include_str!("../../../data/rules/fr/stairs.json"),
    ),
    (
        "fr/surface.json",
        include_str!("../../../data/rules/fr/surface.json"),
    ),
];

/// Statut de vérification d'une version de règle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Vérifiée sur le texte officiel par une personne nommée.
    Verified,
    /// Saisie mais pas encore vérifiée : tout résultat qui l'utilise porte `rule_unverified`.
    Unverified,
}

/// Nature d'une règle : texte réglementaire, ou règle de l'art (usage de la profession, non
/// obligatoire pour une maison individuelle).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Nature {
    #[default]
    Regulation,
    Practice,
}

impl Nature {
    fn is_regulation(&self) -> bool {
        *self == Nature::Regulation
    }
}

/// Paramètre d'une règle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    /// Nombre, texte ou booléen.
    pub value: Value,
    /// Unité (`mm`, `m2`, `deg`…) ; absente : sans unité.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// Source officielle d'une version de règle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Texte officiel (code, décret, arrêté, norme citée par référence).
    pub text: String,
    pub article: String,
    /// Version du texte.
    pub version: String,
    /// Lien public vers le texte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Date de consultation du texte (`AAAA-MM-JJ`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consulted_on: Option<String>,
    /// Comment le texte a été lu, quand ce n'est pas sur le texte officiel lui-même.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consulted_via: Option<String>,
}

/// Version datée d'une règle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Version {
    /// Premier jour de validité (`AAAA-MM-JJ`), inclus.
    pub valid_from: String,
    /// Fin de validité, exclue ; absente : toujours en vigueur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
    pub parameters: BTreeMap<String, Parameter>,
    pub source: Source,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_by: Option<String>,
}

impl Version {
    /// En vigueur à la date `date` (`AAAA-MM-JJ`).
    pub fn valid_on(&self, date: &str) -> bool {
        self.valid_from.as_str() <= date && self.valid_until.as_deref().is_none_or(|u| date < u)
    }
}

/// Évaluateur générique d'un contrôle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Evaluator {
    /// La propriété doit être au moins égale au paramètre.
    Min,
    /// La propriété doit être au plus égale au paramètre.
    Max,
}

/// Objets contrôlables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    Door,
    Window,
    Wall,
}

/// Gravité d'un écart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// Contrôle évalué par `rules.check`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub evaluator: Evaluator,
    pub object: ObjectKind,
    /// `width`, `clear_width`, `height`, `sill`, `thickness`.
    pub property: String,
    /// Nom du paramètre de la règle qui donne la limite.
    pub parameter: String,
    pub severity: Severity,
}

/// Règle sourcée.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// `pays.domaine.nom`.
    pub id: String,
    /// Code ISO 3166-1 alpha-2.
    pub country: String,
    pub domain: String,
    /// Résumé reformulé, par langue.
    pub summary: BTreeMap<String, String>,
    /// `regulation` (par défaut) ou `practice` (règle de l'art).
    #[serde(default, skip_serializing_if = "Nature::is_regulation")]
    pub nature: Nature,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<Check>,
    /// Profils réglementaires auxquels la règle s'applique (S18.9) ; vide : tous.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<RegulatoryProfile>,
    pub versions: Vec<Version>,
}

impl Rule {
    /// S'applique à un projet de ce profil (S18.9/REQ-04) : toujours si la règle ne limite pas
    /// ses profils ou si le projet n'a pas de profil (REQ-05).
    pub fn applies_to(&self, profile: Option<RegulatoryProfile>) -> bool {
        match profile {
            Some(p) => self.profiles.is_empty() || self.profiles.contains(&p),
            None => true,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    #[serde(default)]
    #[allow(dead_code)]
    comment: Option<String>,
    rules: Vec<Rule>,
}

/// Erreur du référentiel : code stable, paramètres pour le message traduit.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleError {
    /// `invalid_rule_file`, `rule_not_found`, `rule_missing_for_country`.
    pub code: &'static str,
    pub params: BTreeMap<String, Value>,
}

impl RuleError {
    pub const INVALID_RULE_FILE: &'static str = "invalid_rule_file";
    pub const RULE_NOT_FOUND: &'static str = "rule_not_found";
    pub const RULE_MISSING_FOR_COUNTRY: &'static str = "rule_missing_for_country";

    fn new(code: &'static str) -> Self {
        Self {
            code,
            params: BTreeMap::new(),
        }
    }

    fn param(mut self, k: &str, v: impl Into<Value>) -> Self {
        self.params.insert(k.to_owned(), v.into());
        self
    }

    fn invalid(file: &str, detail: impl Into<String>) -> Self {
        Self::new(Self::INVALID_RULE_FILE)
            .param("file", file)
            .param("detail", detail.into())
    }
}

/// Avertissement attaché à un résultat calculé avec une règle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RuleWarning {
    /// `rule_unverified`, `translation_missing` ou `profile_missing` (S18.9).
    pub code: String,
    /// Règle visée ; vide pour un avertissement qui ne vise aucune règle (`profile_missing`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rule_id: String,
}

/// Langue d'origine d'un pays (sous-étiquette principale), pour le résumé de repli.
pub fn origin_language(country: &str) -> &'static str {
    let (lang, _) = plancraft_model::country_defaults(country);
    &lang[..lang.find('-').unwrap_or(lang.len())]
}

/// Règle et version retenues pour une date.
#[derive(Debug, Clone, Copy)]
pub struct Resolved<'a> {
    pub rule: &'a Rule,
    pub version: &'a Version,
}

impl Resolved<'_> {
    /// Valeur numérique d'un paramètre.
    pub fn number(&self, name: &str) -> Option<f64> {
        self.version.parameters.get(name)?.value.as_f64()
    }

    /// Avertissement à porter par tout résultat calculé avec cette version (REQ-05).
    pub fn warning(&self) -> Option<RuleWarning> {
        (self.version.status == Status::Unverified).then(|| RuleWarning {
            code: "rule_unverified".to_owned(),
            rule_id: self.rule.id.clone(),
        })
    }
}

/// Ensemble de règles chargées.
#[derive(Debug, Clone, Default)]
pub struct Referential {
    rules: Vec<Rule>,
}

impl Referential {
    /// Packs embarqués (toutes juridictions livrées).
    pub fn builtin() -> &'static Referential {
        static R: OnceLock<Referential> = OnceLock::new();
        R.get_or_init(|| Self::load(BUILTIN_FILES).expect("packs de règles embarqués valides"))
    }

    /// Charge des fichiers de règles `(nom, contenu JSON)` : schéma, puis contrôles de cohérence
    /// (identifiant = pays + domaine, langue du pays présente, versions sans chevauchement,
    /// paramètre du contrôle présent dans chaque version, identifiants uniques).
    pub fn load(files: &[(&str, &str)]) -> Result<Self, RuleError> {
        let schema: Value = serde_json::from_str(SCHEMA).expect("schéma des règles");
        let validator = jsonschema::draft202012::new(&schema).expect("schéma des règles valide");
        let mut rules: Vec<Rule> = Vec::new();
        for (name, text) in files {
            let value: Value =
                serde_json::from_str(text).map_err(|e| RuleError::invalid(name, e.to_string()))?;
            if let Some(err) = validator.iter_errors(&value).next() {
                return Err(RuleError::invalid(
                    name,
                    format!("{} : {err}", err.instance_path().as_str()),
                ));
            }
            let file: RuleFile = serde_json::from_value(value)
                .map_err(|e| RuleError::invalid(name, e.to_string()))?;
            for r in file.rules {
                check_rule(name, &r)?;
                if rules.iter().any(|o| o.id == r.id) {
                    return Err(RuleError::invalid(
                        name,
                        format!("{} : identifiant en double", r.id),
                    ));
                }
                rules.push(r);
            }
        }
        rules.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Self { rules })
    }

    /// Toutes les règles, triées par identifiant.
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// Règle `id` dans sa version en vigueur à `date` (REQ-04).
    pub fn get(&self, id: &str, date: &str) -> Result<Resolved<'_>, RuleError> {
        let rule = self
            .rules
            .iter()
            .find(|r| r.id == id)
            .ok_or_else(|| RuleError::new(RuleError::RULE_NOT_FOUND).param("id", id))?;
        let version = rule
            .versions
            .iter()
            .find(|v| v.valid_on(date))
            .ok_or_else(|| {
                RuleError::new(RuleError::RULE_MISSING_FOR_COUNTRY)
                    .param("country", rule.country.clone())
                    .param("id", id)
                    .param("date", date)
            })?;
        Ok(Resolved { rule, version })
    }

    /// Règle `nom` du domaine pour un pays à une date, sans valeur par défaut (REQ-04, REQ-06).
    pub fn find(
        &self,
        country: &str,
        domain: &str,
        name: &str,
        date: &str,
    ) -> Result<Resolved<'_>, RuleError> {
        let id = format!("{}.{domain}.{name}", country.to_lowercase());
        self.get(&id, date).map_err(|e| {
            if e.code == RuleError::RULE_NOT_FOUND {
                RuleError::new(RuleError::RULE_MISSING_FOR_COUNTRY)
                    .param("country", country)
                    .param("id", id)
                    .param("date", date)
            } else {
                e
            }
        })
    }

    /// Règles en vigueur à `date` d'un pays et éventuellement de quelques domaines.
    pub fn in_force<'a>(
        &'a self,
        country: &'a str,
        domains: Option<&'a [String]>,
        date: &'a str,
    ) -> impl Iterator<Item = Resolved<'a>> + 'a {
        self.rules
            .iter()
            .filter(move |r| r.country == country)
            .filter(move |r| domains.is_none_or(|d| d.contains(&r.domain)))
            .filter_map(move |r| {
                r.versions
                    .iter()
                    .find(|v| v.valid_on(date))
                    .map(|version| Resolved { rule: r, version })
            })
    }
}

fn check_rule(file: &str, r: &Rule) -> Result<(), RuleError> {
    let bad = |d: String| Err(RuleError::invalid(file, format!("{} : {d}", r.id)));
    let prefix = format!("{}.{}.", r.country.to_lowercase(), r.domain);
    if !r.id.starts_with(&prefix) {
        return bad(format!("l'identifiant doit commencer par {prefix}"));
    }
    if !r.summary.contains_key(origin_language(&r.country)) {
        return bad(format!(
            "résumé dans la langue du pays ({}) manquant",
            origin_language(&r.country)
        ));
    }
    let mut versions: Vec<&Version> = r.versions.iter().collect();
    versions.sort_by(|a, b| a.valid_from.cmp(&b.valid_from));
    for (i, v) in versions.iter().enumerate() {
        if v.valid_until.as_ref().is_some_and(|u| *u <= v.valid_from) {
            return bad(format!("version du {} : fin avant le début", v.valid_from));
        }
        if let Some(next) = versions.get(i + 1) {
            match &v.valid_until {
                Some(u) if *u <= next.valid_from => {}
                _ => {
                    return bad(format!(
                        "versions du {} et du {} qui se chevauchent",
                        v.valid_from, next.valid_from
                    ))
                }
            }
        }
        if let Some(c) = &r.check {
            if v.parameters
                .get(&c.parameter)
                .and_then(|p| p.value.as_f64())
                .is_none()
            {
                return bad(format!(
                    "version du {} : paramètre numérique {} absent",
                    v.valid_from, c.parameter
                ));
            }
        }
    }
    Ok(())
}

/// Écart relevé par un contrôle (REQ-07).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Finding {
    pub rule_id: String,
    pub severity: Severity,
    /// `finding-below-min` ou `finding-above-max`.
    pub message_key: String,
    pub object_ids: Vec<ProjectId>,
    /// `{property, value, limit, unit?}`.
    pub values: Value,
}

/// Résultat des contrôles d'un projet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, JsonSchema)]
pub struct CheckReport {
    pub findings: Vec<Finding>,
    /// `rule_unverified` pour chaque règle non vérifiée utilisée (REQ-05).
    pub warnings: Vec<RuleWarning>,
}

/// Objets d'un type et leurs propriétés en mm.
fn objects(p: &Project, kind: ObjectKind, property: &str) -> Vec<(ProjectId, f64)> {
    let mut out = Vec::new();
    for w in p.levels.iter().flat_map(|l| &l.walls) {
        match kind {
            ObjectKind::Wall => {
                let v = match property {
                    "thickness" => Some(w.thickness),
                    "height" => Some(w.height),
                    _ => None,
                };
                out.extend(v.map(|v| (w.id, v)));
            }
            ObjectKind::Door | ObjectKind::Window => {
                for o in &w.openings {
                    // Une porte-fenêtre compte comme fenêtre (S03.5).
                    if o.kind.is_window() != (kind == ObjectKind::Window) {
                        continue;
                    }
                    let v = match property {
                        "width" => Some(o.width),
                        "clear_width" => Some(o.clear_width()),
                        "height" => Some(o.height),
                        "sill" => Some(o.sill),
                        _ => None,
                    };
                    out.extend(v.map(|v| (o.id, v)));
                }
            }
        }
    }
    out
}

/// Avertissement d'un contrôle fait sans profil réglementaire (S18.9/REQ-05) : toutes les règles
/// ont été appliquées. Ne vise aucune règle (`rule_id` vide).
pub const PROFILE_MISSING: &str = "profile_missing";

/// `profile_missing` si le projet n'a pas de profil réglementaire (S18.9/REQ-05).
pub fn profile_warning(project: &Project) -> Option<RuleWarning> {
    project
        .info
        .regulatory
        .profile
        .is_none()
        .then(|| RuleWarning {
            code: PROFILE_MISSING.to_owned(),
            rule_id: String::new(),
        })
}

/// Évalue les contrôles des règles du pays du projet en vigueur à `date` (REQ-07), limitées à
/// celles du profil réglementaire du projet (S18.9/REQ-04) ; sans profil, toutes.
pub fn check(
    referential: &Referential,
    project: &Project,
    domains: Option<&[String]>,
    date: &str,
) -> CheckReport {
    let mut report = CheckReport::default();
    let profile = project.info.regulatory.profile;
    for r in referential
        .in_force(&project.country, domains, date)
        .filter(|r| r.rule.applies_to(profile))
    {
        let Some(c) = &r.rule.check else {
            continue;
        };
        let Some(limit) = r.number(&c.parameter) else {
            continue;
        };
        let unit = r.version.parameters[&c.parameter].unit.clone();
        let mut used = false;
        for (id, value) in objects(project, c.object, &c.property) {
            used = true;
            let (bad, key) = match c.evaluator {
                Evaluator::Min => (value < limit, "finding-below-min"),
                Evaluator::Max => (value > limit, "finding-above-max"),
            };
            if bad {
                let mut values = serde_json::json!({
                    "property": c.property, "value": value, "limit": limit,
                });
                if let Some(u) = &unit {
                    values["unit"] = Value::String(u.clone());
                }
                report.findings.push(Finding {
                    rule_id: r.rule.id.clone(),
                    severity: c.severity,
                    message_key: key.to_owned(),
                    object_ids: vec![id],
                    values,
                });
            }
        }
        if used {
            report.warnings.extend(r.warning());
        }
    }
    report
}
