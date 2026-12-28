//! Diagnostics immobiliers rattachés au projet (S21.1) : `diagnostic.add`, `diagnostic.update`,
//! `diagnostic.delete`, `diagnostic.list`, `diagnostic.restore`.
//!
//! La fin de validité se calcule à la lecture avec la règle `<pays>.diagnostics.<type>` du
//! référentiel (S18.14), selon l'usage et le résultat : elle n'est jamais enregistrée, une
//! correction du référentiel s'applique donc aux diagnostics déjà saisis (INV-7). La fin rendue
//! est exclue : le diagnostic n'est plus valable ce jour-là (limite « établi depuis moins de »).

use std::collections::BTreeMap;
use std::sync::Arc;

use plancraft_model::{
    sha256_hex, Asset, Diagnostic, DiagnosticKind, DiagnosticUsage, Project, ProjectId,
};
use plancraft_rules::{Referential, Resolved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::Inverse;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Mutation, Query, Registry};

/// Alerte quand la fin de validité est à moins de ce nombre de jours (REQ-04).
pub const ALERT_DAYS: i64 = 30;

fn diagnostic_not_found(id: ProjectId) -> CommandError {
    CommandError::new("diagnostic_not_found")
        .param("diagnostic_id", id.to_string())
        .at("/diagnostic_id")
}

fn invalid(path: &str, reason: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("reason", reason.to_owned())
        .at(path.to_owned())
}

fn kind_of(s: &str) -> Result<DiagnosticKind, CommandError> {
    DiagnosticKind::parse(s).ok_or_else(|| {
        CommandError::new("unknown_diagnostic_type")
            .param("type", s.to_owned())
            .at("/type")
    })
}

fn clean(s: Option<String>) -> Option<String> {
    s.map(|c| c.trim().to_owned()).filter(|c| !c.is_empty())
}

// --- Dates -----------------------------------------------------------------------------------

/// `(année, mois, jour)` d'une date `AAAA-MM-JJ` qui existe au calendrier.
fn parse_date(s: &str) -> Option<(i64, i64, i64)> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y: i64 = s[..4].parse().ok()?;
    let m: i64 = s[5..7].parse().ok()?;
    let d: i64 = s[8..].parse().ok()?;
    ((1..=12).contains(&m) && d >= 1 && d <= month_len(y, m)).then_some((y, m, d))
}

fn month_len(y: i64, m: i64) -> i64 {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Date + `months` mois calendaires ; un jour absent du mois d'arrivée devient son dernier jour.
pub fn add_months(date: &str, months: i64) -> Option<String> {
    let (y, m, d) = parse_date(date)?;
    let total = y * 12 + (m - 1) + months;
    let (ny, nm) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    Some(format!("{ny:04}-{nm:02}-{:02}", d.min(month_len(ny, nm))))
}

/// Jours depuis le 1970-01-01 (algorithme public « days_from_civil » de H. Hinnant).
fn days(date: &str) -> Option<i64> {
    let (y, m, d) = parse_date(date)?;
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Lendemain d'une date.
fn next_day(date: &str) -> Option<String> {
    let (y, m, d) = parse_date(date)?;
    Some(if d < month_len(y, m) {
        format!("{y:04}-{m:02}-{:02}", d + 1)
    } else if m < 12 {
        format!("{y:04}-{:02}-01", m + 1)
    } else {
        format!("{:04}-01-01", y + 1)
    })
}

/// Date du jour (UTC) donnée par l'horloge de l'environnement.
fn today(ws: &Workspace) -> String {
    plancraft_model::format_utc_millis(ws.env().now_millis())[..10].to_owned()
}

// --- Validité --------------------------------------------------------------------------------

/// État d'un diagnostic à une date (REQ-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Valable, sans fin proche.
    Valid,
    /// Fin de validité dans moins de 30 jours (REQ-04).
    ExpiringSoon,
    /// Plus valable.
    Expired,
    /// Pas exigé pour cet usage (termites ou assainissement en location).
    NotRequired,
    /// Pas de règle dans le référentiel pour ce pays : validité inconnue.
    Unknown,
}

/// Fin de validité et sa justification.
#[derive(Debug, Clone, PartialEq)]
pub struct Validity {
    /// Fin exclue `AAAA-MM-JJ` ; `None` : sans limite de durée, non exigé ou inconnu.
    pub valid_until: Option<String>,
    /// Le diagnostic doit être refait quelle que soit la date du jour.
    pub renew: bool,
    pub not_required: bool,
    /// Identifiant de la règle appliquée.
    pub rule_id: Option<String>,
    /// Précision : `below_threshold`, `no_fixed_term`, `renew_required`, `legacy_dpe`.
    pub note: Option<&'static str>,
}

fn param<'a>(r: &'a Resolved<'_>, name: &str) -> Option<&'a Value> {
    r.version.parameters.get(name).map(|p| &p.value)
}

/// Règle du type pour un diagnostic fait le `made_on` : la version en vigueur ce jour-là, à
/// défaut la version en vigueur à `on` (diagnostic antérieur à la première version, comme les
/// anciens DPE dont les bornes sont portées par la version de 2021).
fn rule<'a>(
    refs: &'a Referential,
    jurisdiction: &str,
    kind: DiagnosticKind,
    made_on: &str,
    on: &str,
) -> Option<Resolved<'a>> {
    refs.find(jurisdiction, "diagnostics", kind.as_str(), made_on)
        .or_else(|_| refs.find(jurisdiction, "diagnostics", kind.as_str(), on))
        .ok()
}

/// Fin de validité d'un diagnostic d'après le référentiel (REQ-03).
pub fn validity(refs: &Referential, jurisdiction: &str, d: &Diagnostic, on: &str) -> Validity {
    let mut v = Validity {
        valid_until: None,
        renew: false,
        not_required: false,
        rule_id: None,
        note: None,
    };
    let Some(r) = rule(refs, jurisdiction, d.kind, &d.date, on) else {
        return v;
    };
    v.rule_id = Some(r.rule.id.clone());
    let rental = d.usage == DiagnosticUsage::Rental;
    if rental && param(&r, "required_for_rental") == Some(&Value::Bool(false)) {
        v.not_required = true;
        return v;
    }
    // Plomb : sans valeur au-dessus des seuils, réutilisable sans limite (exception prioritaire).
    if d.below_threshold && param(&r, "unlimited_if_below_threshold") == Some(&Value::Bool(true)) {
        v.note = Some("below_threshold");
        return v;
    }
    // Amiante : à refaire pour une vente s'il a été fait avant la date du référentiel.
    if !rental {
        if let Some(before) = param(&r, "sale_renew_if_made_before").and_then(Value::as_str) {
            if d.date.as_str() < before {
                v.renew = true;
                v.note = Some("renew_required");
                return v;
            }
        }
    }
    // DPE faits avant le 1er juillet 2021 : bornes fixes, dernier jour valable compris.
    if d.kind == DiagnosticKind::Dpe && d.date.as_str() >= "2013-01-01" {
        let key = if d.date.as_str() < "2018-01-01" {
            Some("legacy_made_2013_2017_valid_until")
        } else if d.date.as_str() < "2021-07-01" {
            Some("legacy_made_2018_to_2021_06_30_valid_until")
        } else {
            None
        };
        if let Some(last) = key
            .and_then(|k| param(&r, k))
            .and_then(Value::as_str)
            .and_then(next_day)
        {
            v.valid_until = Some(last);
            v.note = Some("legacy_dpe");
            return v;
        }
    }
    let key = if rental {
        "validity_months_rental"
    } else {
        "validity_months_sale"
    };
    let months = param(&r, key).or_else(|| param(&r, "validity_months"));
    match months.and_then(Value::as_i64) {
        Some(m) => v.valid_until = add_months(&d.date, m),
        // Amiante (sans terme fixe), mesurage (sans terme légal).
        None => v.note = Some("no_fixed_term"),
    }
    v
}

/// État à la date `on` (REQ-04, REQ-05) et nombre de jours restants.
pub fn status(v: &Validity, on: &str) -> (Status, Option<i64>) {
    if v.not_required {
        return (Status::NotRequired, None);
    }
    if v.renew {
        return (Status::Expired, None);
    }
    if v.rule_id.is_none() {
        return (Status::Unknown, None);
    }
    let Some(until) = &v.valid_until else {
        return (Status::Valid, None);
    };
    let left = days(until).zip(days(on)).map(|(u, o)| u - o);
    match left {
        Some(l) if l <= 0 => (Status::Expired, Some(l)),
        Some(l) if l < ALERT_DAYS => (Status::ExpiringSoon, Some(l)),
        l => (Status::Valid, l),
    }
}

// --- Fichier joint ---------------------------------------------------------------------------

/// Lit, contrôle et range le rapport `path` dans le document (REQ-06) ; rend sa ressource.
fn store_file(
    ws: &mut Workspace,
    doc: &str,
    path: Option<&str>,
    asset_id: Option<&str>,
) -> Result<Option<String>, CommandError> {
    if let Some(id) = asset_id {
        // Rejeu ou fichier déjà dans le projet : les octets sont gardés dans le paquet ; la
        // fiche de la ressource est refaite si une annulation l'a retirée.
        let d = ws.doc_mut(doc)?;
        let kind = d
            .assets
            .get(id)
            .and_then(|b| plancraft_io::underlay::sniff(b).map(|k| (k, b.len() as u64)))
            .filter(|(k, _)| plancraft_model::asset_extension(k.media_type()).is_some());
        let Some((kind, size)) = kind else {
            return Err(CommandError::new("asset_not_found")
                .param("asset_id", id.to_owned())
                .at("/asset_id"));
        };
        d.project.assets.entry(id.to_owned()).or_insert(Asset {
            media_type: kind.media_type().to_owned(),
            size,
            name: None,
        });
        return Ok(Some(id.to_owned()));
    }
    let Some(path) = path else {
        return Ok(None);
    };
    let bytes = ws
        .env()
        .read_file(path)
        .map_err(|e| e.into_command_error().at("/file_path"))?;
    let media_type = plancraft_io::underlay::sniff(&bytes)
        .map(|k| k.media_type())
        .filter(|m| plancraft_model::asset_extension(m).is_some())
        .ok_or_else(|| {
            CommandError::new("unsupported_media_type")
                .param(
                    "media_type",
                    path.rsplit('.').next().unwrap_or("").to_owned(),
                )
                .at("/file_path")
        })?;
    let max = ws.max_asset_bytes;
    if bytes.len() as u64 > max {
        return Err(CommandError::new("asset_too_large")
            .param("size", bytes.len() as u64)
            .param("max", max)
            .at("/file_path"));
    }
    // Rapport photographié : sans la position ni l'appareil.
    let bytes = plancraft_io::metadata::strip(&bytes, false).map_err(|_| {
        CommandError::new("unsupported_image")
            .param("path", path.to_owned())
            .at("/file_path")
    })?;
    let id = sha256_hex(&bytes);
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .filter(|n| !n.is_empty())
        .map(str::to_owned);
    let size = bytes.len() as u64;
    let d = ws.doc_mut(doc)?;
    d.assets
        .entry(id.clone())
        .or_insert_with(|| Arc::new(bytes));
    d.project.assets.entry(id.clone()).or_insert(Asset {
        media_type: media_type.to_owned(),
        size,
        name,
    });
    Ok(Some(id))
}

fn check_date(date: &str) -> Result<(), CommandError> {
    parse_date(date)
        .map(|_| ())
        .ok_or_else(|| invalid("/date", "date_expected"))
}

fn check_lot(p: &Project, lot: Option<ProjectId>) -> Result<(), CommandError> {
    match lot {
        Some(id) if !p.lots.iter().any(|l| l.id == id) => Err(CommandError::new("lot_not_found")
            .param("lot_id", id.to_string())
            .at("/lot_id")),
        _ => Ok(()),
    }
}

fn find(p: &Project, id: ProjectId) -> Result<usize, CommandError> {
    p.diagnostics
        .iter()
        .position(|d| d.id == id)
        .ok_or_else(|| diagnostic_not_found(id))
}

/// Annulation : remet les diagnostics et les ressources du projet.
fn restore(ws: &Workspace, doc: &str) -> Result<Inverse, CommandError> {
    let p = &ws.doc(doc)?.project;
    Ok(Inverse::new(
        DiagnosticRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            diagnostics: p.diagnostics.clone(),
            assets: p.assets.clone(),
        },
    ))
}

/// Fin de validité d'un diagnostic du projet, à la date du jour.
fn valid_until(ws: &Workspace, p: &Project, d: &Diagnostic) -> Option<String> {
    validity(ws.referential(), &p.locale.jurisdiction, d, &today(ws)).valid_until
}

// --- diagnostic.restore ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub diagnostics: Vec<Diagnostic>,
    /// Ressources du projet à remettre.
    pub assets: BTreeMap<String, Asset>,
}

/// `diagnostic.restore` : remet les diagnostics et les ressources (annulation des commandes
/// `diagnostic.*`).
pub struct DiagnosticRestore;
impl CommandInfo for DiagnosticRestore {
    type Input = RestoreInput;
    type Output = crate::file::Nothing;
    const NAME: &'static str = "diagnostic.restore";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "diagnostics": [], "assets": {}}"#,
        output: r#"{}"#,
    }];
    const SUMMARY_KEY: &'static str = "diagnostic-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for DiagnosticRestore {
    fn run(
        &self,
        input: RestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<crate::file::Nothing>, CommandError> {
        let inverse = restore(ws, &input.doc)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        p.diagnostics = input.diagnostics;
        p.assets = input.assets;
        Ok(Done {
            output: crate::file::Nothing {},
            inverse,
        })
    }
}

// --- diagnostic.add --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddInput {
    /// Document visé.
    pub doc: String,
    /// Type de diagnostic : `asbestos`, `lead`, `termites`, `electrical`, `gas`, `dpe`, `risks`,
    /// `sanitation` ou `measurement` ; un autre type est refusé (`unknown_diagnostic_type`).
    #[serde(rename = "type")]
    pub kind: String,
    /// Date de réalisation `AAAA-MM-JJ`.
    pub date: String,
    /// Résultat résumé, en texte libre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// Aucune valeur au-dessus des seuils (plomb : validité sans limite de durée).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub below_threshold: bool,
    /// Lot concerné ; absent : tout le bien.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    /// Rapport à joindre : fichier de l'hôte (PDF, PNG, JPEG, WebP).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    /// Rapport déjà dans le projet (`asset.add`), à la place de `file_path`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    /// Usage ; absent : vente.
    #[serde(default)]
    pub usage: DiagnosticUsage,
    /// Identifiant imposé (rejeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostic_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AddOutput {
    pub diagnostic_id: ProjectId,
    /// Fin de validité (exclue) à la date du jour ; absente : sans limite de durée, non exigé
    /// pour cet usage ou sans règle pour ce pays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
    /// Rapport joint (ressource du projet).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// `diagnostic.add` : rattache un diagnostic au projet (REQ-01) et rend sa fin de validité
/// (REQ-03).
pub struct DiagnosticAdd;
impl CommandInfo for DiagnosticAdd {
    type Input = AddInput;
    type Output = AddOutput;
    const NAME: &'static str = "diagnostic.add";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "type": "electrical", "date": "2025-01-10", "usage": "sale"}"#,
        output: r#"{"diagnostic_id": "01a24f84-4c00-7000-8000-000000000003", "valid_until": "2028-01-10"}"#,
    }];
    const SUMMARY_KEY: &'static str = "diagnostic-add-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "unknown_diagnostic_type",
        "lot_not_found",
        "unsupported_media_type",
        "unsupported_image",
        "asset_not_found",
        "asset_too_large",
        "file_not_found",
        "io_error",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for DiagnosticAdd {
    fn run(&self, input: AddInput, ws: &mut Workspace) -> Result<Done<AddOutput>, CommandError> {
        let kind = kind_of(&input.kind)?;
        check_date(&input.date)?;
        let p = &ws.doc(&input.doc)?.project;
        check_lot(p, input.lot_id)?;
        let id = input.diagnostic_id.unwrap_or_else(|| ws.new_id());
        if ws
            .doc(&input.doc)?
            .project
            .diagnostics
            .iter()
            .any(|d| d.id == id)
        {
            return Err(invalid("/diagnostic_id", "id_taken"));
        }
        let inverse = restore(ws, &input.doc)?;
        let file = store_file(
            ws,
            &input.doc,
            input.file_path.as_deref(),
            input.asset_id.as_deref(),
        )?;
        let d = Diagnostic {
            id,
            kind,
            date: input.date,
            usage: input.usage,
            result: clean(input.result),
            below_threshold: input.below_threshold,
            lot_id: input.lot_id,
            file: file.clone(),
        };
        let p = &ws.doc(&input.doc)?.project;
        let until = valid_until(ws, p, &d);
        ws.doc_mut(&input.doc)?.project.diagnostics.push(d);
        Ok(Done {
            output: AddOutput {
                diagnostic_id: id,
                valid_until: until,
                file,
            },
            inverse,
        })
    }

    /// Rejeu sans relire le fichier : le rapport est désigné par sa ressource.
    fn recorded_input(&self, input: &Value, output: &AddOutput) -> Value {
        let mut v = input.clone();
        if let Some(o) = v.as_object_mut() {
            o.remove("file_path");
            if let Some(f) = &output.file {
                o.insert("asset_id".into(), f.clone().into());
            }
            o.insert(
                "diagnostic_id".into(),
                output.diagnostic_id.to_string().into(),
            );
        }
        v
    }
}

// --- diagnostic.update -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub diagnostic_id: ProjectId,
    /// Type de diagnostic (voir `diagnostic.add`).
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<DiagnosticUsage>,
    /// Résultat résumé ; vide : effacé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below_threshold: Option<bool>,
    /// Lot ; `null` : tout le bien.
    #[serde(
        default,
        deserialize_with = "crate::template::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub lot_id: Option<Option<ProjectId>>,
    /// Nouveau rapport : fichier de l'hôte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    /// Nouveau rapport, déjà dans le projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    /// Retire le rapport joint.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remove_file: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DiagnosticOutput {
    pub diagnostic_id: ProjectId,
    /// Rapport joint après modification (ressource du projet).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// `diagnostic.update` : modifie un diagnostic.
pub struct DiagnosticUpdate;
impl CommandInfo for DiagnosticUpdate {
    type Input = UpdateInput;
    type Output = DiagnosticOutput;
    const NAME: &'static str = "diagnostic.update";
    const SUMMARY_KEY: &'static str = "diagnostic-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "diagnostic_not_found",
        "unknown_diagnostic_type",
        "lot_not_found",
        "unsupported_media_type",
        "unsupported_image",
        "asset_not_found",
        "asset_too_large",
        "file_not_found",
        "io_error",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for DiagnosticUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<DiagnosticOutput>, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let i = find(p, input.diagnostic_id)?;
        let kind = input.kind.as_deref().map(kind_of).transpose()?;
        if let Some(date) = &input.date {
            check_date(date)?;
        }
        if let Some(lot) = input.lot_id {
            check_lot(p, lot)?;
        }
        if input.remove_file && (input.file_path.is_some() || input.asset_id.is_some()) {
            return Err(invalid("/remove_file", "conflicting_file"));
        }
        let inverse = restore(ws, &input.doc)?;
        let file = store_file(
            ws,
            &input.doc,
            input.file_path.as_deref(),
            input.asset_id.as_deref(),
        )?;
        let d = &mut ws.doc_mut(&input.doc)?.project.diagnostics[i];
        if let Some(k) = kind {
            d.kind = k;
        }
        if let Some(date) = input.date {
            d.date = date;
        }
        if let Some(u) = input.usage {
            d.usage = u;
        }
        if let Some(r) = input.result {
            d.result = clean(Some(r));
        }
        if let Some(b) = input.below_threshold {
            d.below_threshold = b;
        }
        if let Some(lot) = input.lot_id {
            d.lot_id = lot;
        }
        if input.remove_file {
            d.file = None;
        } else if file.is_some() {
            d.file = file;
        }
        let file = d.file.clone();
        Ok(Done {
            output: DiagnosticOutput {
                diagnostic_id: input.diagnostic_id,
                file,
            },
            inverse,
        })
    }

    /// Rejeu sans relire le fichier : le rapport est désigné par sa ressource.
    fn recorded_input(&self, input: &Value, output: &DiagnosticOutput) -> Value {
        let mut v = input.clone();
        if let Some(o) = v.as_object_mut() {
            if o.remove("file_path").is_some() {
                if let Some(f) = &output.file {
                    o.insert("asset_id".into(), f.clone().into());
                }
            }
        }
        v
    }
}

// --- diagnostic.delete -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub diagnostic_id: ProjectId,
}

/// `diagnostic.delete` : retire un diagnostic ; son rapport reste dans les ressources jusqu'à
/// l'enregistrement.
pub struct DiagnosticDelete;
impl CommandInfo for DiagnosticDelete {
    type Input = DeleteInput;
    type Output = crate::file::Nothing;
    const NAME: &'static str = "diagnostic.delete";
    const SUMMARY_KEY: &'static str = "diagnostic-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "diagnostic_not_found"];
}
impl Mutation<Workspace> for DiagnosticDelete {
    fn run(
        &self,
        input: DeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<crate::file::Nothing>, CommandError> {
        let i = find(&ws.doc(&input.doc)?.project, input.diagnostic_id)?;
        let inverse = restore(ws, &input.doc)?;
        ws.doc_mut(&input.doc)?.project.diagnostics.remove(i);
        Ok(Done {
            output: crate::file::Nothing {},
            inverse,
        })
    }
}

// --- diagnostic.list -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Seulement les diagnostics de ce lot et ceux de tout le bien.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListEntry {
    pub id: ProjectId,
    #[serde(rename = "type")]
    pub kind: DiagnosticKind,
    pub date: String,
    pub usage: DiagnosticUsage,
    /// Fin de validité exclue : le diagnostic n'est plus valable ce jour-là. `null` : sans limite
    /// de durée, non exigé pour cet usage, à refaire ou sans règle pour ce pays.
    pub valid_until: Option<String>,
    pub status: Status,
    /// Jours restants jusqu'à la fin (négatif ou nul : expiré).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days_left: Option<i64>,
    /// Précision : `below_threshold`, `no_fixed_term`, `renew_required`, `legacy_dpe`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<&'static str>,
    /// Règle du référentiel appliquée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub below_threshold: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    /// Rapport joint (ressource du projet).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// Alerte de projet (REQ-04) : diagnostic expiré ou bientôt expiré.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Alert {
    pub diagnostic_id: ProjectId,
    #[serde(rename = "type")]
    pub kind: DiagnosticKind,
    pub status: Status,
    pub valid_until: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Date du jour utilisée pour les statuts.
    pub today: String,
    /// Diagnostics par type puis par date.
    pub diagnostics: Vec<ListEntry>,
    /// Diagnostics expirés ou dont la fin est dans moins de 30 jours.
    pub alerts: Vec<Alert>,
}

/// Liste des diagnostics avec leur statut à la date `on` (REQ-04, REQ-05).
pub fn list(p: &Project, refs: &Referential, on: &str, lot: Option<ProjectId>) -> ListOutput {
    let mut diagnostics: Vec<ListEntry> = p
        .diagnostics
        .iter()
        .filter(|d| lot.is_none() || d.lot_id.is_none() || d.lot_id == lot)
        .map(|d| {
            let v = validity(refs, &p.locale.jurisdiction, d, on);
            let (status, days_left) = status(&v, on);
            ListEntry {
                id: d.id,
                kind: d.kind,
                date: d.date.clone(),
                usage: d.usage,
                valid_until: v.valid_until,
                status,
                days_left,
                note: v.note,
                rule_id: v.rule_id,
                result: d.result.clone(),
                below_threshold: d.below_threshold,
                lot_id: d.lot_id,
                file: d.file.clone(),
            }
        })
        .collect();
    diagnostics.sort_by(|a, b| (a.kind, &a.date).cmp(&(b.kind, &b.date)));
    let alerts = diagnostics
        .iter()
        .filter(|e| matches!(e.status, Status::Expired | Status::ExpiringSoon))
        .map(|e| Alert {
            diagnostic_id: e.id,
            kind: e.kind,
            status: e.status,
            valid_until: e.valid_until.clone(),
        })
        .collect();
    ListOutput {
        today: on.to_owned(),
        diagnostics,
        alerts,
    }
}

/// `diagnostic.list` : diagnostics avec fin de validité et statut à la date du jour.
pub struct DiagnosticList;
impl CommandInfo for DiagnosticList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "diagnostic.list";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"today": "2026-12-07", "diagnostics": [], "alerts": []}"#,
    }];
    const SUMMARY_KEY: &'static str = "diagnostic-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for DiagnosticList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(list(p, ws.referential(), &today(ws), input.lot_id))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(DiagnosticAdd)?;
    reg.register_mutation(DiagnosticUpdate)?;
    reg.register_mutation(DiagnosticDelete)?;
    reg.register_query(DiagnosticList)?;
    reg.register_mutation(DiagnosticRestore)?;
    Ok(())
}
