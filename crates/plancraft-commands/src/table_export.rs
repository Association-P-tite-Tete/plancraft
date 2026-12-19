//! Export des métrés et des estimations vers un tableur (S17.6) : `takeoff.export` et
//! `estimate.export`, en XLSX, ODS ou CSV.
//!
//! Le projet est seulement lu. Classeur : une feuille par regroupement (lot de travaux, phase, lot)
//! et, pour l'estimation, une feuille de synthèse. Quantités et montants sont des nombres avec
//! format d'affichage ; totaux de ligne, de feuille et de synthèse sont des formules qui redonnent
//! les valeurs du logiciel (même arrondi au centime). En-têtes et libellés dans la langue des
//! documents du projet, ou celle demandée.

use std::collections::BTreeMap;

use plancraft_model::{Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Map;

use crate::estimate::{BuildInput, EstimateBuild, EstimateGroupBy, EstimateLine, Override};
use crate::project::Workspace;
use crate::spreadsheet::{
    at, at_sheet, column, csv, ods, sheet_name, xlsx, Cell, CsvValue, Expr, Fmt, Sheet, Workbook,
};
use crate::takeoff::Line;
use crate::{CommandError, CommandInfo, Query, Registry};

/// Format du fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TableFormat {
    Xlsx,
    Ods,
    Csv,
}

/// Langue des libellés : celle demandée, sinon celle des documents du projet (`fr`, `en`).
pub(crate) fn language(p: &Project, locale: Option<&str>) -> String {
    let l = locale.unwrap_or(&p.language);
    l.split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub(crate) struct Tr<'a> {
    pub(crate) lang: &'a str,
}

impl Tr<'_> {
    pub(crate) fn t(&self, key: &str) -> String {
        crate::i18n::translate(self.lang, key, &Map::new())
    }
    pub(crate) fn with(&self, key: &str, name: &str, value: String) -> String {
        let mut m = Map::new();
        m.insert(name.into(), value.into());
        crate::i18n::translate(self.lang, key, &m)
    }
    /// Texte traduit, ou `fallback` si la clé n'existe pas.
    fn or(&self, key: &str, fallback: &str) -> String {
        if crate::i18n::has_key(self.lang, key) || crate::i18n::has_key("fr", key) {
            self.t(key)
        } else {
            fallback.to_owned()
        }
    }
    pub(crate) fn trade(&self, trade: &str) -> String {
        self.or(&format!("takeoff-trade-{}", trade.replace('_', "-")), trade)
    }
    fn phase(&self, phase: Option<&str>) -> String {
        phase.map_or_else(String::new, |p| self.or(&format!("takeoff-phase-{p}"), p))
    }
    pub(crate) fn unit(&self, unit: &str) -> String {
        self.or(&format!("export-unit-{unit}"), unit)
    }
    pub(crate) fn decimal_comma(&self) -> bool {
        self.lang != "en"
    }
}

pub(crate) fn room_name(p: &Project, id: Option<ProjectId>) -> String {
    id.and_then(|id| {
        p.levels
            .iter()
            .flat_map(|l| &l.rooms)
            .find(|r| r.id == id)
            .map(|r| r.name.clone())
    })
    .unwrap_or_default()
}

fn level_name(p: &Project, id: ProjectId) -> String {
    p.levels
        .iter()
        .find(|l| l.id == id)
        .map(|l| l.name.clone())
        .unwrap_or_default()
}

fn lot_name(p: &Project, id: Option<ProjectId>) -> String {
    id.and_then(|id| p.lots.iter().find(|l| l.id == id))
        .map(|l| match &l.name {
            Some(n) => format!("{} {n}", l.number),
            None => l.number.clone(),
        })
        .unwrap_or_default()
}

/// Format d'une quantité selon son unité.
pub(crate) fn qty_fmt(unit: &str) -> (Fmt, usize) {
    match unit {
        "u" => (Fmt::Int, 0),
        "m3" => (Fmt::Dec3, 3),
        _ => (Fmt::Dec2, 2),
    }
}

fn write_failed(path: &str, detail: String) -> CommandError {
    CommandError::new("write_failed")
        .param("path", path.to_owned())
        .param("detail", detail)
        .at("/path")
}

pub(crate) fn write(ws: &Workspace, path: &str, bytes: &[u8]) -> Result<(), CommandError> {
    ws.env()
        .write_file_atomic(path, bytes)
        .map_err(|e| write_failed(path, e.detail))
}

/// Libellé d'un groupe : valeurs des regroupements demandés, jointes.
fn group_label(
    p: &Project,
    tr: &Tr<'_>,
    by: &[EstimateGroupBy],
    trade: &str,
    phase: Option<&str>,
    lot: Option<ProjectId>,
) -> String {
    let none = tr.t("export-none");
    let parts: Vec<String> = by
        .iter()
        .map(|b| {
            let s = match b {
                EstimateGroupBy::Trade => tr.trade(trade),
                EstimateGroupBy::Phase => tr.phase(phase),
                EstimateGroupBy::Lot => lot_name(p, lot),
            };
            if s.is_empty() {
                none.clone()
            } else {
                s
            }
        })
        .collect();
    parts.join(" - ")
}

/// Clé de regroupement : lot de travaux, phase, lot.
type GroupKey = (String, Option<String>, Option<ProjectId>);

/// Lignes rangées par groupe, dans l'ordre des clés ; sans regroupement, un seul groupe.
fn grouped<'a, T>(
    items: &'a [T],
    by: &[EstimateGroupBy],
    key: impl Fn(&T) -> GroupKey,
) -> Vec<(Option<&'a T>, Vec<&'a T>)> {
    let mut map: BTreeMap<GroupKey, Vec<&T>> = BTreeMap::new();
    for it in items {
        let (trade, phase, lot) = key(it);
        let k = (
            if by.contains(&EstimateGroupBy::Trade) {
                trade
            } else {
                String::new()
            },
            if by.contains(&EstimateGroupBy::Phase) {
                phase
            } else {
                None
            },
            if by.contains(&EstimateGroupBy::Lot) {
                lot
            } else {
                None
            },
        );
        map.entry(k).or_default().push(it);
    }
    map.into_values().map(|v| (v.first().copied(), v)).collect()
}

// --- estimate.export -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EstimateExportInput {
    /// Document visé.
    pub doc: String,
    /// Fichier à écrire.
    pub path: String,
    pub format: TableFormat,
    /// Une feuille par groupe (classeurs) ; absents : une seule feuille de lignes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group_by: Vec<EstimateGroupBy>,
    /// Langue des libellés et des nombres (`fr`, `en`…) ; absente : celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// Marge globale, comme `estimate.build`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_pct: Option<f64>,
    /// Réglages par ligne ou lot de travaux, comme `estimate.build`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<Override>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExportOutput {
    pub path: String,
    /// Feuilles du classeur ; absentes en CSV.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheets: Option<Vec<String>>,
    /// Lignes de métré ou d'estimation écrites.
    pub rows: usize,
}

/// Colonnes d'une ligne d'estimation (REQ-06), puis le taux de TVA.
const ESTIMATE_COLUMNS: [&str; 11] = [
    "code",
    "label",
    "trade",
    "phase",
    "room",
    "quantity",
    "unit",
    "unit-price",
    "margin",
    "total-ht",
    "vat-rate",
];
const C_QTY: u32 = 5;
const C_PRICE: u32 = 7;
const C_MARGIN: u32 = 8;
const C_TOTAL: u32 = 9;
const C_VAT: u32 = 10;

fn estimate_label(tr: &Tr<'_>, l: &EstimateLine) -> String {
    l.price_label
        .clone()
        .or_else(|| l.label.clone())
        .unwrap_or_else(|| tr.t(&l.description_key))
}

pub(crate) fn cents(c: i64) -> f64 {
    c as f64 / 100.0
}

/// Classeur d'estimation : une feuille par groupe, puis la synthèse.
pub fn estimate_workbook(
    p: &Project,
    lang: &str,
    lines: &[EstimateLine],
    by: &[EstimateGroupBy],
) -> Workbook {
    let tr = Tr { lang };
    let mut groups = grouped(lines, by, |l| (l.trade.clone(), l.phase.clone(), l.lot_id));
    if groups.is_empty() {
        groups.push((None, Vec::new()));
    }
    let mut wb = Workbook::default();
    let mut taken: Vec<String> = Vec::new();
    // (feuille, ligne du total, nombre de lignes, libellé, total HT en centimes)
    let mut totals: Vec<(usize, u32, u32, String, i64)> = Vec::new();
    for (first, ls) in &groups {
        let label = match first {
            Some(f) if !by.is_empty() => {
                group_label(p, &tr, by, &f.trade, f.phase.as_deref(), f.lot_id)
            }
            _ => tr.t("export-estimate-lines-sheet"),
        };
        let name = sheet_name(&label, &taken);
        taken.push(name.clone());
        let mut rows = vec![ESTIMATE_COLUMNS
            .iter()
            .map(|c| Cell::bold(tr.t(&format!("export-column-{c}"))))
            .collect::<Vec<_>>()];
        for (i, l) in ls.iter().enumerate() {
            let r = (i + 1) as u32;
            let (qf, _) = qty_fmt(&l.unit);
            let formula = Expr::Round(
                Box::new(at(C_QTY, r) * at(C_PRICE, r) * (Expr::Num(1.0) + at(C_MARGIN, r))),
                2,
            );
            rows.push(vec![
                l.code.clone().map_or(Cell::Empty, Cell::text),
                Cell::text(estimate_label(&tr, l)),
                Cell::text(tr.trade(&l.trade)),
                Cell::text(tr.phase(l.phase.as_deref())),
                Cell::text(room_name(p, l.room_id)),
                Cell::Num(l.quantity, qf),
                Cell::text(tr.unit(&l.unit)),
                Cell::Num(cents(l.unit_price_cents), Fmt::Money),
                Cell::Num(l.margin_pct / 100.0, Fmt::Percent),
                Cell::Formula(formula, cents(l.total_ht_cents), Fmt::MoneyBold),
                Cell::Num(l.vat_rate / 100.0, Fmt::Percent),
            ]);
        }
        let n = ls.len() as u32;
        let total_row = n + 1;
        let sum: i64 = ls.iter().map(|l| l.total_ht_cents).sum();
        let mut total = vec![Cell::Empty; ESTIMATE_COLUMNS.len()];
        total[1] = Cell::bold(tr.t("export-total-ht"));
        total[C_TOTAL as usize] = Cell::Formula(
            if n == 0 {
                Expr::Num(0.0)
            } else {
                Expr::Sum(vec![column(None, C_TOTAL, 1, n)])
            },
            cents(sum),
            Fmt::MoneyBold,
        );
        rows.push(total);
        totals.push((wb.sheets.len(), total_row, n, label, sum));
        wb.sheets.push(Sheet {
            name,
            rows,
            widths: vec![
                12.0, 36.0, 20.0, 14.0, 18.0, 10.0, 8.0, 14.0, 10.0, 14.0, 8.0,
            ],
        });
    }
    // Synthèse : total HT de chaque feuille, puis HT, TVA par taux et TTC du projet.
    let mut rows = vec![vec![
        Cell::bold(tr.t("export-column-group")),
        Cell::bold(tr.t("export-column-total-ht")),
    ]];
    for (sheet, total_row, _, label, sum) in &totals {
        rows.push(vec![
            Cell::text(label.clone()),
            Cell::Formula(
                at_sheet(*sheet, C_TOTAL, *total_row),
                cents(*sum),
                Fmt::Money,
            ),
        ]);
    }
    let g = totals.len() as u32;
    rows.push(vec![]);
    let ht_row = rows.len() as u32;
    let ht: i64 = totals.iter().map(|t| t.4).sum();
    rows.push(vec![
        Cell::bold(tr.t("export-total-ht")),
        Cell::Formula(
            Expr::Sum(vec![column(None, 1, 1, g)]),
            cents(ht),
            Fmt::MoneyBold,
        ),
    ]);
    let mut by_rate: BTreeMap<i64, i64> = BTreeMap::new();
    for l in lines {
        *by_rate
            .entry(crate::estimate::basis_points(l.vat_rate))
            .or_default() += l.total_ht_cents;
    }
    let mut vat_rows = Vec::new();
    let mut vat_sum = 0;
    for (bp, base) in &by_rate {
        let rate = *bp as f64 / 10_000.0;
        let pct = crate::estimate::basis_points(*bp as f64 / 100.0) as f64 / 100.0;
        let shown = format!("{}", pct).replace('.', if tr.decimal_comma() { "," } else { "." });
        let base_expr = Expr::Sum(
            totals
                .iter()
                .map(|(s, _, n, _, _)| {
                    Expr::SumIf(
                        Box::new(column(Some(*s), C_VAT, 1, *n)),
                        rate,
                        Box::new(column(Some(*s), C_TOTAL, 1, *n)),
                    )
                })
                .collect(),
        );
        let base_row = rows.len() as u32;
        rows.push(vec![
            Cell::text(tr.with("export-vat-base", "rate", shown.clone())),
            Cell::Formula(base_expr, cents(*base), Fmt::Money),
        ]);
        let vat = crate::estimate::vat_cents(*base, *bp);
        vat_sum += vat;
        vat_rows.push(rows.len() as u32);
        rows.push(vec![
            Cell::text(tr.with("export-vat", "rate", shown)),
            Cell::Formula(
                Expr::Round(Box::new(at(1, base_row) * Expr::Num(rate)), 2),
                cents(vat),
                Fmt::Money,
            ),
        ]);
    }
    let ttc = Expr::Sum(
        std::iter::once(at(1, ht_row))
            .chain(vat_rows.iter().map(|r| at(1, *r)))
            .collect(),
    );
    rows.push(vec![
        Cell::bold(tr.t("export-total-ttc")),
        Cell::Formula(ttc, cents(ht + vat_sum), Fmt::MoneyBold),
    ]);
    let name = sheet_name(&tr.t("export-summary-sheet"), &taken);
    wb.sheets.push(Sheet {
        name,
        rows,
        widths: vec![36.0, 16.0],
    });
    wb
}

fn estimate_csv(p: &Project, lang: &str, lines: &[EstimateLine]) -> Vec<u8> {
    let tr = Tr { lang };
    let mut rows = vec![ESTIMATE_COLUMNS
        .iter()
        .map(|c| CsvValue::Text(tr.t(&format!("export-column-{c}"))))
        .collect::<Vec<_>>()];
    for l in lines {
        let (_, dec) = qty_fmt(&l.unit);
        rows.push(vec![
            CsvValue::Text(l.code.clone().unwrap_or_default()),
            CsvValue::Text(estimate_label(&tr, l)),
            CsvValue::Text(tr.trade(&l.trade)),
            CsvValue::Text(tr.phase(l.phase.as_deref())),
            CsvValue::Text(room_name(p, l.room_id)),
            CsvValue::Num(l.quantity, dec),
            CsvValue::Text(tr.unit(&l.unit)),
            CsvValue::Num(cents(l.unit_price_cents), 2),
            CsvValue::Num(l.margin_pct, 2),
            CsvValue::Num(cents(l.total_ht_cents), 2),
            CsvValue::Num(l.vat_rate, 2),
        ]);
    }
    csv(&rows, tr.decimal_comma())
}

pub struct EstimateExport;
impl CommandInfo for EstimateExport {
    type Input = EstimateExportInput;
    type Output = ExportOutput;
    const NAME: &'static str = "estimate.export";
    const SUMMARY_KEY: &'static str = "estimate-export-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input", "write_failed"];
}
impl Query<Workspace> for EstimateExport {
    fn run(
        &self,
        input: EstimateExportInput,
        ws: &Workspace,
    ) -> Result<ExportOutput, CommandError> {
        let built = EstimateBuild.run(
            BuildInput {
                doc: input.doc.clone(),
                margin_pct: input.margin_pct,
                overrides: input.overrides,
                group_by: Vec::new(),
            },
            ws,
        )?;
        let p = &ws.doc(&input.doc)?.project;
        let lang = language(p, input.locale.as_deref());
        let rows = built.lines.len();
        let (bytes, sheets) = match input.format {
            TableFormat::Csv => (estimate_csv(p, &lang, &built.lines), None),
            f => {
                let wb = estimate_workbook(p, &lang, &built.lines, &input.group_by);
                let names = wb.sheets.iter().map(|s| s.name.clone()).collect();
                (
                    if f == TableFormat::Xlsx {
                        xlsx(&wb)
                    } else {
                        ods(&wb)
                    },
                    Some(names),
                )
            }
        };
        write(ws, &input.path, &bytes)?;
        Ok(ExportOutput {
            path: input.path,
            sheets,
            rows,
        })
    }
}

// --- takeoff.export --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TakeoffExportInput {
    /// Document visé.
    pub doc: String,
    /// Fichier à écrire.
    pub path: String,
    pub format: TableFormat,
    /// Une feuille par groupe (classeurs) ; absents : une seule feuille.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group_by: Vec<EstimateGroupBy>,
    /// Langue des libellés et des nombres ; absente : celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

/// Colonnes d'une ligne de métré, sans prix (REQ-03).
const TAKEOFF_COLUMNS: [&str; 7] = [
    "label", "trade", "phase", "room", "level", "quantity", "unit",
];

fn takeoff_label(tr: &Tr<'_>, l: &Line) -> String {
    l.label.clone().unwrap_or_else(|| tr.t(&l.description_key))
}

fn takeoff_row(p: &Project, tr: &Tr<'_>, l: &Line) -> (Vec<Cell>, Vec<CsvValue>) {
    let (qf, dec) = qty_fmt(&l.unit);
    let texts = [
        takeoff_label(tr, l),
        tr.trade(&l.trade),
        tr.phase(l.phase.as_deref()),
        room_name(p, l.room_id),
        level_name(p, l.level_id),
    ];
    let mut cells: Vec<Cell> = texts.iter().cloned().map(Cell::text).collect();
    cells.push(Cell::Num(l.quantity, qf));
    cells.push(Cell::text(tr.unit(&l.unit)));
    let mut vals: Vec<CsvValue> = texts.into_iter().map(CsvValue::Text).collect();
    vals.push(CsvValue::Num(l.quantity, dec));
    vals.push(CsvValue::Text(tr.unit(&l.unit)));
    (cells, vals)
}

pub struct TakeoffExport;
impl CommandInfo for TakeoffExport {
    type Input = TakeoffExportInput;
    type Output = ExportOutput;
    const NAME: &'static str = "takeoff.export";
    const SUMMARY_KEY: &'static str = "takeoff-export-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "write_failed"];
}
impl Query<Workspace> for TakeoffExport {
    fn run(&self, input: TakeoffExportInput, ws: &Workspace) -> Result<ExportOutput, CommandError> {
        let d = ws.doc(&input.doc)?;
        let p = &d.project;
        let lines = {
            let rules = crate::takeoff::rules(ws, &[]);
            let mut cache = d
                .takeoff
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            crate::takeoff::compute(p, &rules, &mut cache)
        };
        let lang = language(p, input.locale.as_deref());
        let tr = Tr { lang: &lang };
        let header: Vec<String> = TAKEOFF_COLUMNS
            .iter()
            .map(|c| tr.t(&format!("export-column-{c}")))
            .collect();
        let (bytes, sheets) = match input.format {
            TableFormat::Csv => {
                let mut rows = vec![header.into_iter().map(CsvValue::Text).collect::<Vec<_>>()];
                rows.extend(lines.iter().map(|l| takeoff_row(p, &tr, l).1));
                (csv(&rows, tr.decimal_comma()), None)
            }
            f => {
                let mut wb = Workbook::default();
                let mut taken = Vec::new();
                let by = &input.group_by;
                for (first, ls) in
                    grouped(&lines, by, |l| (l.trade.clone(), l.phase.clone(), l.lot_id))
                {
                    let label = match first {
                        Some(f) if !by.is_empty() => {
                            group_label(p, &tr, by, &f.trade, f.phase.as_deref(), f.lot_id)
                        }
                        _ => tr.t("export-takeoff-lines-sheet"),
                    };
                    let name = sheet_name(&label, &taken);
                    taken.push(name.clone());
                    let mut rows = vec![header.iter().cloned().map(Cell::bold).collect()];
                    rows.extend(ls.iter().map(|l| takeoff_row(p, &tr, l).0));
                    wb.sheets.push(Sheet {
                        name,
                        rows,
                        widths: vec![36.0, 20.0, 14.0, 18.0, 14.0, 10.0, 8.0],
                    });
                }
                if wb.sheets.is_empty() {
                    wb.sheets.push(Sheet {
                        name: tr.t("export-takeoff-lines-sheet"),
                        rows: vec![header.iter().cloned().map(Cell::bold).collect()],
                        widths: Vec::new(),
                    });
                }
                let names = wb.sheets.iter().map(|s| s.name.clone()).collect();
                (
                    if f == TableFormat::Xlsx {
                        xlsx(&wb)
                    } else {
                        ods(&wb)
                    },
                    Some(names),
                )
            }
        };
        write(ws, &input.path, &bytes)?;
        Ok(ExportOutput {
            path: input.path,
            sheets,
            rows: lines.len(),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(EstimateExport)?;
    reg.register_query(TakeoffExport)
}
