//! Attestation de surface privative (loi Carrez) en PDF (S05.6) : `carrez.certificate`.
//!
//! Une attestation par lot : identification du bien, règle appliquée, tableau des pièces (surface
//! comptée ou motif d'exclusion), total, date du mesurage et mesureur, mention de méthode. Refusée
//! tant que la règle de surface privative n'est pas vérifiée (REQ-10). Le texte est celui du
//! projet (INV-4), traduit par les clés `carrez-*`.

use plancraft_commands::carrez::{report_with, CarrezLot, ReportOutput};
use plancraft_commands::surface::ReportPhase;
use plancraft_commands::{CommandError, CommandInfo, Query, Workspace};
use plancraft_model::{Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::pdf::{text_document, PdfOptions, TextLine, TextPage, TEXT_PAGE};
use crate::text::Align;

/// Mesureur qui signe l'attestation.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Surveyor {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CertificateInput {
    /// Document visé.
    pub doc: String,
    pub lot_id: ProjectId,
    pub surveyor: Surveyor,
    /// Date du mesurage `AAAA-MM-JJ`.
    #[schemars(regex(pattern = r"^\d{4}-\d{2}-\d{2}$"))]
    pub survey_date: String,
    /// Fichier `.pdf` écrit.
    pub output_path: String,
    /// État mesuré : projeté (par défaut) ou existant.
    #[serde(default)]
    pub phase: ReportPhase,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CertificateOutput {
    pub path: String,
    pub pages: usize,
    pub bytes: u64,
    /// Surface Carrez attestée, en m² à deux décimales.
    pub total_m2: f64,
}

/// `carrez.certificate` : attestation PDF d'un lot.
pub struct CarrezCertificate;
impl CommandInfo for CarrezCertificate {
    type Input = CertificateInput;
    type Output = CertificateOutput;
    const NAME: &'static str = "carrez.certificate";
    const SUMMARY_KEY: &'static str = "carrez-certificate-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "lot_not_found",
        "lot_not_concerned",
        "rule_missing_for_country",
        "rule_unverified",
        "invalid_input",
        "io_error",
    ];
}

/// Pièces par page.
const ROWS_PER_PAGE: usize = 22;
const MARGIN: f64 = 20.0;
const TEXT: f64 = 3.0;
const TITLE: f64 = 5.5;
/// Colonnes du tableau : pièce, niveau, surface au sol, surface comptée, motif (x en mm).
const COLUMNS: [f64; 5] = [20.0, 62.0, 88.0, 114.0, 140.0];

fn tr(lang: &str, key: &str, params: &[(&str, String)]) -> String {
    let mut m = Map::new();
    for (k, v) in params {
        m.insert((*k).to_owned(), Value::String(v.clone()));
    }
    plancraft_commands::i18n::translate(lang, key, &m)
}

/// Nombre à deux décimales, virgule décimale sauf en anglais.
pub fn decimal(lang: &str, v: f64) -> String {
    let s = format!("{v:.2}");
    if lang == "en" {
        s
    } else {
        s.replace('.', ",")
    }
}

/// Clé de traduction d'un motif `reason.*` : `carrez-reason-<motif>`.
pub fn reason_key(reason: &str) -> String {
    let r = reason
        .trim_start_matches("reason.")
        .trim_start_matches("carrez.");
    format!("carrez-reason-{}", r.replace(['.', '_'], "-"))
}

fn line(text: impl Into<String>, x: f64, y: f64, size: f64) -> TextLine {
    TextLine {
        text: text.into(),
        at: [x, y],
        size,
        align: Align::Left,
    }
}

/// Rétrécit une ligne trop longue pour tenir avant `right` (mm).
fn fit(l: &mut TextLine, right: f64) {
    let room = right - l.at[0];
    let natural = crate::text::width(&l.text, l.size);
    if natural > room && natural > 0.0 {
        l.size *= room / natural;
    }
}

/// Pages de l'attestation.
pub fn pages(
    p: &Project,
    report: &ReportOutput,
    lot: &CarrezLot,
    surveyor: &Surveyor,
    survey_date: &str,
    source: &str,
    lang: &str,
) -> Vec<TextPage> {
    let [w, h] = TEXT_PAGE;
    let right = w - MARGIN;
    let chunks: Vec<_> = if lot.rooms.is_empty() {
        vec![&lot.rooms[..]]
    } else {
        lot.rooms.chunks(ROWS_PER_PAGE).collect()
    };
    let count = chunks.len();
    let mut out = Vec::new();
    for (i, rooms) in chunks.into_iter().enumerate() {
        let mut page = TextPage::default();
        let mut y = h - MARGIN - TITLE;
        page.lines.push(line(
            tr(lang, "carrez-certificate-title", &[]),
            MARGIN,
            y,
            TITLE,
        ));
        y -= 3.0 * TEXT;
        if i == 0 {
            // Identification du bien.
            page.lines.push(line(
                tr(
                    lang,
                    "carrez-certificate-project",
                    &[("name", p.name.clone())],
                ),
                MARGIN,
                y,
                TEXT,
            ));
            y -= 2.0 * TEXT;
            if let Some(a) = &p.info.site_address {
                let mut parts = a.lines.clone();
                let city = [a.postal_code.clone(), a.city.clone()]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !city.is_empty() {
                    parts.push(city);
                }
                page.lines.push(line(
                    tr(
                        lang,
                        "carrez-certificate-address",
                        &[("address", parts.join(", "))],
                    ),
                    MARGIN,
                    y,
                    TEXT,
                ));
                y -= 2.0 * TEXT;
            }
            let lot_name = match &lot.name {
                Some(n) => format!("{} ({n})", lot.number),
                None => lot.number.clone(),
            };
            page.lines.push(line(
                tr(lang, "carrez-certificate-lot", &[("lot", lot_name)]),
                MARGIN,
                y,
                TEXT,
            ));
            y -= 2.0 * TEXT;
            page.lines.push(line(
                tr(
                    lang,
                    "carrez-certificate-rule",
                    &[("rule", report.rule.id.clone())],
                ),
                MARGIN,
                y,
                TEXT,
            ));
            y -= 2.0 * TEXT;
            page.lines.push(line(
                tr(
                    lang,
                    "carrez-certificate-source",
                    &[("source", source.to_owned())],
                ),
                MARGIN,
                y,
                TEXT * 0.8,
            ));
            y -= 3.0 * TEXT;
        }
        // Tableau des pièces.
        let headers = [
            "carrez-column-room",
            "carrez-column-level",
            "carrez-column-floor",
            "carrez-column-counted",
            "carrez-column-reason",
        ];
        for (c, (k, x)) in headers.iter().zip(COLUMNS).enumerate() {
            let mut l = line(tr(lang, k, &[]), x, y, TEXT);
            fit(&mut l, COLUMNS.get(c + 1).copied().unwrap_or(right) - 2.0);
            page.lines.push(l);
        }
        page.rules.push([[MARGIN, y - 1.5], [right, y - 1.5]]);
        y -= 2.5 * TEXT;
        for r in rooms {
            let reason = r
                .reason_key
                .as_deref()
                .map(|k| tr(lang, &reason_key(k), &[]))
                .or_else(|| {
                    (!r.deductions.is_empty()).then(|| {
                        r.deductions
                            .iter()
                            .map(|d| {
                                format!(
                                    "{} {}",
                                    tr(lang, &reason_key(&d.reason_key), &[]),
                                    decimal(lang, d.area_mm2 / 1e6)
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                })
                .unwrap_or_default();
            let cells = [
                r.name.clone(),
                r.level_name.clone(),
                decimal(lang, r.floor_mm2 / 1e6),
                decimal(lang, r.area_m2),
                reason,
            ];
            for (c, (cell, x)) in cells.into_iter().zip(COLUMNS).enumerate() {
                let mut l = line(cell, x, y, TEXT * 0.9);
                fit(&mut l, COLUMNS.get(c + 1).copied().unwrap_or(right) - 2.0);
                page.lines.push(l);
            }
            y -= 2.0 * TEXT;
        }
        page.rules
            .push([[MARGIN, y + 0.5 * TEXT], [right, y + 0.5 * TEXT]]);
        y -= 2.0 * TEXT;
        if i + 1 == count {
            let total = match &lot.reason_key {
                Some(k) => tr(
                    lang,
                    "carrez-certificate-total-excluded",
                    &[("reason", tr(lang, &reason_key(k), &[]))],
                ),
                None => tr(
                    lang,
                    "carrez-certificate-total",
                    &[("area", decimal(lang, lot.total_m2))],
                ),
            };
            page.lines.push(line(total, MARGIN, y, TITLE * 0.8));
            y -= 3.5 * TEXT;
            let by = match &surveyor.company {
                Some(c) => format!("{}, {c}", surveyor.name),
                None => surveyor.name.clone(),
            };
            page.lines.push(line(
                tr(
                    lang,
                    "carrez-certificate-survey",
                    &[("date", survey_date.to_owned()), ("surveyor", by)],
                ),
                MARGIN,
                y,
                TEXT,
            ));
            y -= 3.0 * TEXT;
            // Mention de méthode (REQ-11), sur deux lignes.
            for key in ["carrez-certificate-method", "carrez-certificate-method-2"] {
                page.lines
                    .push(line(tr(lang, key, &[]), MARGIN, y, TEXT * 0.9));
                y -= 2.0 * TEXT;
            }
            y -= 2.0 * TEXT;
            page.lines.push(line(
                tr(lang, "carrez-certificate-signature", &[]),
                MARGIN,
                y,
                TEXT,
            ));
            page.rules
                .push([[MARGIN + 45.0, y - 1.0], [MARGIN + 110.0, y - 1.0]]);
        }
        page.lines.push(TextLine {
            text: format!("{}/{}", i + 1, count),
            at: [right, MARGIN / 2.0],
            size: TEXT * 0.8,
            align: Align::Right,
        });
        for l in &mut page.lines {
            fit(l, right);
        }
        out.push(page);
    }
    out
}

fn invalid(field: &str, detail: &str) -> CommandError {
    CommandError::new(plancraft_commands::codes::INVALID_INPUT)
        .param("command", CarrezCertificate::NAME)
        .param("field", field.to_owned())
        .param("detail", detail.to_owned())
        .at(field.to_owned())
}

impl Query<Workspace> for CarrezCertificate {
    fn run(
        &self,
        input: CertificateInput,
        ws: &Workspace,
    ) -> Result<CertificateOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if !plancraft_commands::regulatory::valid_date(&input.survey_date) {
            return Err(invalid("/survey_date", "AAAA-MM-JJ"));
        }
        if input.surveyor.name.trim().is_empty() {
            return Err(invalid("/surveyor/name", "vide"));
        }
        let refs = ws.referential();
        let report = report_with(p, refs, Some(&[input.lot_id]), input.phase)?;
        // Garde : seule une règle vérifiée peut fonder une attestation (REQ-10).
        if !report.rule.verified {
            return Err(
                CommandError::new("rule_unverified").param("rule_id", report.rule.id.clone())
            );
        }
        let lot = &report.lots[0];
        if !lot.concerned {
            return Err(CommandError::new("lot_not_concerned")
                .param("lot_id", lot.lot_id.to_string())
                .at("/lot_id"));
        }
        let source = plancraft_commands::carrez::rule(p, refs)
            .map(|r| {
                let s = &r.version.source;
                if s.article.is_empty() {
                    s.text.clone()
                } else {
                    format!("{}, art. {}", s.text, s.article)
                }
            })
            .unwrap_or_default();
        let lang = plancraft_commands::notes::language(p);
        let tp = pages(
            p,
            &report,
            lot,
            &input.surveyor,
            &input.survey_date,
            &source,
            &lang,
        );
        let [y, mo, d] =
            [0..4, 5..7, 8..10].map(|r| input.survey_date[r].parse::<u16>().unwrap_or(1));
        let options = PdfOptions {
            image_dpi: crate::pdf::DEFAULT_IMAGE_DPI,
            pdfa: true,
            title: tr(&lang, "carrez-certificate-title", &[]),
            author: Some(input.surveyor.name.clone()),
            subject: format!("{} — {}", p.name, lot.number),
            language: lang.clone(),
            date: [y, mo, d, 0, 0, 0],
            layers: false,
        };
        let bytes = text_document(&options, &tp).map_err(|e| {
            CommandError::new("io_error")
                .param("path", input.output_path.clone())
                .param("detail", e.0)
        })?;
        ws.env()
            .write_file_atomic(&input.output_path, &bytes)
            .map_err(|e| e.into_command_error())?;
        Ok(CertificateOutput {
            path: input.output_path,
            pages: tp.len(),
            bytes: bytes.len() as u64,
            total_m2: lot.total_m2,
        })
    }
}
