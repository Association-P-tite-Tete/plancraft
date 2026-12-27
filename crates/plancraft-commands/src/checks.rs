//! Contrôles réunis (S24.13) : `checks.run` exécute chaque commande de contrôle du registre et
//! rend leurs résultats dans un format commun.
//!
//! Une commande de contrôle se déclare par la marque [`MARK`] posée sur le schéma de son entrée
//! (`#[schemars(extend("x-plancraft-check" = {...}))]`) : `output` nomme la forme de sa sortie
//! (`findings` de `rules.check` et `elec.check`, `issues` de `plumb.check` et `kitchen.check`, `checks` de
//! `stair.check`), `each` le champ d'identifiant à itérer sur les objets d'une catégorie
//! (`stair_id`), `severity` la gravité d'un contrôle en échec quand la sortie n'en donne pas.
//! `warnings_if` nomme le champ booléen de la sortie qui dit que le contrôle a eu quelque chose à
//! contrôler : ses avertissements sont alors repris, regroupés par code. Un rapport sans écart
//! montre ainsi que ses règles ne sont pas vérifiées.
//! `checks.run` n'a aucune liste de contrôles (REQ-03) ni aucun seuil (INV-7) : il relaie les
//! valeurs et limites des contrôles, et le statut des règles du référentiel.

use std::collections::{BTreeMap, BTreeSet};

use plancraft_model::ProjectId;
use plancraft_rules::{
    is_no_jurisdiction, EvaluatedRule, NotEvaluatedRule, OutOfProfileRule, NOTHING_EVALUATED,
    NO_REGULATORY_CHECK, PROFILE_MISSING,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::command::Kind;
use crate::{CommandError, CommandInfo, Example, Registry, Workspace};

/// Marque de schéma d'une commande de contrôle.
pub const MARK: &str = "x-plancraft-check";

/// Gravité commune, de la moins à la plus forte.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Conseil (ergonomie, bonne pratique).
    Advice,
    Warning,
    Error,
}

impl Severity {
    /// Gravité d'un contrôle : `error`, `warning`, sinon conseil (`info`, `recommendation`).
    fn parse(s: &str) -> Self {
        match s {
            "error" => Self::Error,
            "warning" => Self::Warning,
            _ => Self::Advice,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunInput {
    /// Document visé.
    pub doc: String,
    /// Seulement ces commandes de contrôle (`stair.check`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<String>>,
    /// Gravité minimale gardée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity_min: Option<Severity>,
    /// Seulement ce niveau : transmis aux contrôles qui le prennent, résultats d'autres niveaux
    /// écartés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

/// Résultat commun (REQ-02).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Finding {
    /// Commande de contrôle d'origine.
    pub source: String,
    pub severity: Severity,
    /// Clé de traduction du message.
    pub message_key: String,
    /// Paramètres du message (`value`, `limit`, `unit`, `property`…).
    pub params: Map<String, Value>,
    pub object_ids: Vec<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    /// `verified` ou `unverified` (REQ-07).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// Contrôle qui a renvoyé une erreur (REQ-06).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FailedCheck {
    pub source: String,
    pub code: String,
}

/// Règles du pays : comparées au projet, en vigueur sans contrôle automatique, ou écartées par le
/// profil du projet (`rules.check`).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct RulesCoverage {
    pub evaluated: Vec<EvaluatedRule>,
    pub not_evaluated: Vec<NotEvaluatedRule>,
    pub out_of_profile: Vec<OutOfProfileRule>,
}

/// Avertissement général : `no_regulatory_check` quand le projet est sans pays (conseils
/// seulement) ou que le référentiel n'a aucune règle pour sa juridiction (REQ-13), `nothing_evaluated` quand aucun objet du projet n'a été comparé
/// à une règle, sinon `profile_missing` quand toutes les règles ont servi faute de profil.
/// Avec `source` : avertissement repris d'un contrôle (`rule_unverified`, `edition_to_determine`,
/// `rule_missing_for_country`).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RunWarning {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<String>,
    /// Contrôle qui a donné l'avertissement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Règles concernées.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rule_ids: Vec<String>,
    /// Édition des règles appliquée par le contrôle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edition: Option<String>,
}

impl RunWarning {
    fn general(code: &str, jurisdiction: Option<String>) -> Self {
        Self {
            code: code.into(),
            jurisdiction,
            source: None,
            rule_ids: Vec::new(),
            edition: None,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RunOutput {
    pub findings: Vec<Finding>,
    pub failed_checks: Vec<FailedCheck>,
    /// Contrôles exécutés.
    pub ran: Vec<String>,
    pub warnings: Vec<RunWarning>,
    /// Présent quand `rules.check` a été exécuté.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<RulesCoverage>,
}

pub struct ChecksRun;
impl CommandInfo for ChecksRun {
    type Input = RunInput;
    type Output = RunOutput;
    const NAME: &'static str = "checks.run";
    const SUMMARY_KEY: &'static str = "checks-run-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "sources": ["stair.check"]}"#,
        output: r#"{"findings": [], "failed_checks": [], "ran": ["stair.check"], "warnings": []}"#,
    }];
}

/// Commandes marquées du registre, triées par nom, avec leur marque (REQ-03).
pub fn discovered(reg: &Registry<Workspace>) -> Vec<(&'static str, Value)> {
    let mut out: Vec<(&'static str, Value)> = reg
        .names()
        .into_iter()
        .filter_map(|n| {
            let mark = reg.input_schema(n).ok()?.get(MARK)?.clone();
            Some((n, mark))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(b.0));
    out
}

fn ids(v: &Value) -> Vec<ProjectId> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| serde_json::from_value(x.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn id(v: &Value) -> Option<ProjectId> {
    serde_json::from_value(v.clone()).ok()
}

/// Objets d'un résultat : `object_ids`, `objects`, sinon les champs `*_id` (hors niveau et
/// règle).
fn objects_of(item: &Value) -> Vec<ProjectId> {
    for key in ["object_ids", "objects"] {
        if let Some(v) = item.get(key) {
            return ids(v);
        }
    }
    item.as_object()
        .map(|o| {
            o.iter()
                .filter(|(k, _)| k.ends_with("_id") && *k != "level_id" && *k != "rule_id")
                .filter_map(|(_, v)| id(v))
                .collect()
        })
        .unwrap_or_default()
}

/// Clé de message d'un contrôle sans clé propre : `checks-<domaine>-<code>` (`stair_riser_too_high`
/// de `stair.check` → `checks-stair-riser-too-high`).
fn key(source: &str, code: &str) -> String {
    let domain = source.split('.').next().unwrap_or(source);
    let code = code
        .strip_prefix(domain)
        .and_then(|c| c.strip_prefix('_'))
        .unwrap_or(code);
    format!("checks-{domain}-{}", code.replace('_', "-"))
}

fn num(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64)
}

fn params(value: Option<f64>, limit: Option<f64>, unit: Option<&str>) -> Map<String, Value> {
    let mut p = Map::new();
    if let Some(v) = value {
        p.insert("value".into(), json!(v));
    }
    if let Some(l) = limit {
        p.insert("limit".into(), json!(l));
    }
    if let Some(u) = unit {
        p.insert("unit".into(), json!(u));
    }
    p
}

/// Résultats d'une sortie de contrôle, selon la forme déclarée par la marque.
fn adapt(source: &str, mark: &Value, out: &Value, level: Option<ProjectId>) -> Vec<Finding> {
    let default = Severity::parse(mark["severity"].as_str().unwrap_or("error"));
    match mark["output"].as_str().unwrap_or("findings") {
        "findings" => out["findings"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|f| {
                let values = &f["values"];
                // `elec.check` donne la valeur trouvée et la valeur exigée sans les nommer autrement.
                let value = num(values.get("value")).or(num(f.get("found")));
                let limit = num(values.get("limit")).or(num(f.get("required")));
                let unit = values.get("unit").and_then(Value::as_str);
                let mut p = params(value, limit, unit);
                if let Some(prop) = values.get("property") {
                    p.insert("property".into(), prop.clone());
                }
                if let Some(name) = f.get("name") {
                    p.insert("name".into(), name.clone());
                }
                Finding {
                    source: source.into(),
                    severity: Severity::parse(f["severity"].as_str().unwrap_or("error")),
                    message_key: f["message_key"].as_str().unwrap_or_default().into(),
                    params: p,
                    object_ids: objects_of(f),
                    level_id: f.get("level_id").and_then(id).or(level),
                    rule_id: f["rule_id"].as_str().map(Into::into),
                    rule_status: None,
                    value,
                    limit,
                    unit: unit.map(Into::into),
                }
            })
            .collect(),
        "issues" => out["issues"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|i| {
                let value = num(i.get("value"));
                let limit = num(i.get("limit")).or(num(i.get("expected")));
                let code = i["kind"].as_str().or(i["code"].as_str()).unwrap_or("issue");
                Finding {
                    source: source.into(),
                    severity: i["severity"]
                        .as_str()
                        .map(Severity::parse)
                        .unwrap_or(default),
                    message_key: key(source, code),
                    params: params(value, limit, None),
                    object_ids: objects_of(i),
                    level_id: i.get("level_id").and_then(id).or(level),
                    rule_id: i["rule_id"].as_str().map(Into::into),
                    rule_status: None,
                    value,
                    limit,
                    unit: None,
                }
            })
            .collect(),
        // Contrôles avec statut (`stair.check`) : seuls ceux en échec deviennent des résultats.
        _ => {
            let owner = objects_of(out);
            out["checks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|c| c["status"] == "fail")
                .map(|c| {
                    let value = num(c.get("value"));
                    let (min, max) = (num(c.get("min")), num(c.get("max")));
                    // Borne franchie : le maximum si la valeur le dépasse, sinon le minimum.
                    let limit = match (value, min, max) {
                        (Some(v), _, Some(hi)) if v > hi => Some(hi),
                        (_, Some(lo), _) => Some(lo),
                        (_, None, hi) => hi,
                    };
                    let code = c["code"].as_str().or(c["id"].as_str()).unwrap_or("fail");
                    Finding {
                        source: source.into(),
                        severity: default,
                        message_key: key(source, code),
                        params: params(value, limit, Some("mm")),
                        object_ids: owner.clone(),
                        level_id: level,
                        rule_id: c["rule_id"].as_str().map(Into::into),
                        rule_status: None,
                        value,
                        limit,
                        unit: Some("mm".into()),
                    }
                })
                .collect()
        }
    }
}

/// Règles évaluées et non évaluées, pour un contrôle qui les donne.
fn coverage(out: &Value) -> Option<RulesCoverage> {
    let list = |key: &str| out.get(key).cloned();
    Some(RulesCoverage {
        evaluated: serde_json::from_value(list("evaluated")?).ok()?,
        not_evaluated: serde_json::from_value(list("not_evaluated")?).ok()?,
        out_of_profile: serde_json::from_value(list("out_of_profile")?).ok()?,
    })
}

/// Avertissements d'un contrôle à reprendre (`warnings_if` de sa marque), un par code.
fn relayed(source: &str, mark: &Value, out: &Value) -> Vec<RunWarning> {
    let mut list: Vec<RunWarning> = Vec::new();
    if !mark["warnings_if"]
        .as_str()
        .is_some_and(|field| out[field] == true)
    {
        return list;
    }
    for w in out["warnings"].as_array().into_iter().flatten() {
        let Some(code) = w["code"].as_str() else {
            continue;
        };
        let rule = w["rule_id"].as_str().map(str::to_owned);
        match list.iter_mut().find(|x| x.code == code) {
            Some(x) => x.rule_ids.extend(rule),
            None => list.push(RunWarning {
                source: Some(source.to_owned()),
                rule_ids: rule.into_iter().collect(),
                edition: out["edition"]
                    .as_str()
                    .filter(|e| !e.is_empty())
                    .map(str::to_owned),
                ..RunWarning::general(code, None)
            }),
        }
    }
    list
}

/// Objets d'une catégorie à itérer (`each`) : identifiant et niveau.
fn each_of(
    ws: &Workspace,
    doc: &str,
    field: &str,
) -> Result<Vec<(ProjectId, ProjectId)>, CommandError> {
    let p = &ws.doc(doc)?.project;
    Ok(match field {
        "stair_id" => p
            .levels
            .iter()
            .flat_map(|l| l.stairs.iter().map(move |s| (s.id, l.id)))
            .collect(),
        _ => Vec::new(),
    })
}

fn run(reg: &Registry<Workspace>, input: Value, ws: &mut Workspace) -> Result<Value, CommandError> {
    let input: RunInput = serde_json::from_value(input).map_err(|e| {
        CommandError::new(crate::codes::INVALID_INPUT)
            .param("command", ChecksRun::NAME)
            .param("field", "/")
            .param("detail", e.to_string())
    })?;
    let jurisdiction = ws.doc(&input.doc)?.project.locale.jurisdiction.clone();
    let mut findings = Vec::new();
    let mut failed = Vec::new();
    let mut ran = Vec::new();
    let mut from_checks = Vec::new();
    let mut rules = None;
    let mut nothing = false;
    let mut no_profile = false;
    for (name, mark) in discovered(reg) {
        if input
            .sources
            .as_ref()
            .is_some_and(|s| !s.iter().any(|x| x == name))
        {
            continue;
        }
        ran.push(name.to_owned());
        let schema = reg.input_schema(name)?;
        let takes_level = schema["properties"].get("level_id").is_some();
        let mut calls: Vec<(Value, Option<ProjectId>)> = Vec::new();
        match mark["each"].as_str() {
            Some(field) => {
                for (object, level) in each_of(ws, &input.doc, field)? {
                    if input.level_id.is_some_and(|l| l != level) {
                        continue;
                    }
                    calls.push((json!({ "doc": input.doc, field: object }), Some(level)));
                }
            }
            None => {
                let mut call = json!({ "doc": input.doc });
                if let (true, Some(l)) = (takes_level, input.level_id) {
                    call["level_id"] = json!(l);
                }
                calls.push((call, None));
            }
        }
        for (call, level) in calls {
            match reg.execute_unrecorded(name, call, ws) {
                Ok(out) => {
                    findings.extend(adapt(name, &mark, &out.output, level));
                    from_checks.extend(relayed(name, &mark, &out.output));
                    if let Some(c) = coverage(&out.output) {
                        nothing = c.evaluated.iter().all(|e| e.objects == 0);
                        no_profile = out.output["warnings"]
                            .as_array()
                            .is_some_and(|w| w.iter().any(|x| x["code"] == PROFILE_MISSING));
                        rules = Some(c);
                    }
                }
                Err(e) => failed.push(FailedCheck {
                    source: name.to_owned(),
                    code: e.code.clone(),
                }),
            }
        }
    }
    // Statut des règles citées (REQ-07) et juridiction sans règle (REQ-13), lus au référentiel.
    let listed = reg.execute_unrecorded("rules.list", json!({}), ws)?.output;
    let mut status: BTreeMap<String, String> = BTreeMap::new();
    let mut jurisdictions = BTreeSet::new();
    for r in listed["rules"].as_array().into_iter().flatten() {
        if let (Some(id), Some(s)) = (r["id"].as_str(), r["status"].as_str()) {
            status.entry(id.to_owned()).or_insert_with(|| s.to_owned());
        }
        if let Some(j) = r["jurisdiction"].as_str() {
            jurisdictions.insert(j.to_uppercase());
        }
    }
    for f in &mut findings {
        f.rule_status = f.rule_id.as_ref().and_then(|r| status.get(r).cloned());
    }
    let country = jurisdiction
        .split('-')
        .next()
        .unwrap_or_default()
        .to_uppercase();
    let mut warnings = Vec::new();
    // Le pack sans pays ne contient que des conseils : ce n'est pas un contrôle réglementaire.
    if is_no_jurisdiction(&jurisdiction)
        || (!jurisdictions.contains(&jurisdiction.to_uppercase())
            && !jurisdictions.contains(&country))
    {
        warnings.push(RunWarning::general(NO_REGULATORY_CHECK, Some(jurisdiction)));
    } else if nothing {
        warnings.push(RunWarning::general(NOTHING_EVALUATED, None));
    } else if no_profile {
        // Toutes les règles ont servi, même celles d'un autre profil (S18.9/REQ-05).
        warnings.push(RunWarning::general(PROFILE_MISSING, None));
    }
    warnings.extend(from_checks);
    findings.retain(|f| {
        input.severity_min.is_none_or(|m| f.severity >= m)
            && input
                .level_id
                .is_none_or(|l| f.level_id.is_none_or(|fl| fl == l))
    });
    // Erreurs d'abord, puis avertissements, puis conseils ; ordre des contrôles gardé.
    findings.sort_by_key(|f| std::cmp::Reverse(f.severity));
    Ok(serde_json::to_value(RunOutput {
        findings,
        failed_checks: failed,
        ran,
        warnings,
        rules,
    })
    .expect("résultats sérialisables"))
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_meta::<ChecksRun>(Kind::Read, run)
}
