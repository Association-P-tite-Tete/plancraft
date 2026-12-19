//! Instantanés de métré comparables (S17.8) : `takeoff.snapshot.create`, `takeoff.snapshot.list`,
//! `takeoff.snapshot.delete`, `takeoff.snapshot.diff` et `takeoff.snapshot.restore`.
//!
//! Un instantané fige dans le projet les lignes d'estimation (S17.4) et leurs totaux, avec la
//! marge et les réglages utilisés : il ne change plus quand le modèle ou les prix changent
//! (REQ-02). La comparaison regroupe les lignes par clé stable (catégorie, code du prix, pièce,
//! lot et phase ; sans prix, la sorte et le matériau tiennent lieu de code) et rend, par clé,
//! l'écart de quantité et de coût HT, puis l'écart des totaux HT et TTC. L'état courant est chiffré
//! avec les réglages de l'instantané de départ. La comparaison s'exporte par le module de S17.6.

use std::collections::BTreeMap;

use plancraft_model::{
    Project, ProjectId, SnapshotLine, SnapshotOverride, SnapshotTotals, SnapshotVat,
    TakeoffSnapshot, Timestamp,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::estimate::{Amounts, BuildInput, EstimateBuild, EstimateLine, Override, VatTotal};
use crate::file::Nothing;
use crate::project::Workspace;
use crate::spreadsheet::{at, column, csv, ods, xlsx, Cell, CsvValue, Expr, Fmt, Sheet, Workbook};
use crate::table_export::{cents, language, qty_fmt, room_name, write, TableFormat, Tr};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Clé de comparaison d'une ligne : catégorie, code du prix (ou `~sorte~matériau` sans prix),
/// pièce, lot et phase.
pub fn line_key(
    category: &str,
    code: Option<&str>,
    kind: Option<&str>,
    material_id: Option<&str>,
    room_id: Option<ProjectId>,
    lot_id: Option<ProjectId>,
    phase: Option<&str>,
) -> String {
    let code = code.map_or_else(
        || {
            format!(
                "~{}~{}",
                kind.unwrap_or_default(),
                material_id.unwrap_or_default()
            )
        },
        str::to_owned,
    );
    let id = |i: Option<ProjectId>| i.map_or_else(|| "-".to_owned(), |i| i.to_string());
    format!(
        "{category}|{code}|{}|{}|{}",
        id(room_id),
        id(lot_id),
        phase.unwrap_or("-")
    )
}

fn frozen(l: &EstimateLine) -> SnapshotLine {
    SnapshotLine {
        key: line_key(
            &l.category,
            l.code.as_deref(),
            l.kind.as_deref(),
            l.material_id.as_deref(),
            l.room_id,
            l.lot_id,
            l.phase.as_deref(),
        ),
        line_id: l.line_id.clone(),
        category: l.category.clone(),
        description_key: l.description_key.clone(),
        label: l.label.clone(),
        code: l.code.clone(),
        price_label: l.price_label.clone(),
        quantity: l.quantity,
        unit: l.unit.clone(),
        unit_price_cents: l.unit_price_cents,
        margin_pct: l.margin_pct,
        total_ht_cents: l.total_ht_cents,
        vat_rate: l.vat_rate,
        trade: l.trade.clone(),
        phase: l.phase.clone(),
        lot_id: l.lot_id,
        room_id: l.room_id,
    }
}

fn frozen_totals(a: &Amounts) -> SnapshotTotals {
    SnapshotTotals {
        ht_cents: a.ht_cents,
        vat_by_rate: a
            .vat_by_rate
            .iter()
            .map(|v| SnapshotVat {
                vat_rate: v.vat_rate,
                base_ht_cents: v.base_ht_cents,
                vat_cents: v.vat_cents,
            })
            .collect(),
        ttc_cents: a.ttc_cents,
    }
}

fn amounts(t: &SnapshotTotals) -> Amounts {
    Amounts {
        ht_cents: t.ht_cents,
        vat_by_rate: t
            .vat_by_rate
            .iter()
            .map(|v| VatTotal {
                vat_rate: v.vat_rate,
                base_ht_cents: v.base_ht_cents,
                vat_cents: v.vat_cents,
            })
            .collect(),
        ttc_cents: t.ttc_cents,
    }
}

fn to_override(o: &SnapshotOverride) -> Override {
    Override {
        line_id: o.line_id.clone(),
        trade: o.trade.clone(),
        margin_pct: o.margin_pct,
        code: o.code.clone(),
    }
}

fn from_override(o: &Override) -> SnapshotOverride {
    SnapshotOverride {
        line_id: o.line_id.clone(),
        trade: o.trade.clone(),
        margin_pct: o.margin_pct,
        code: o.code.clone(),
    }
}

/// Lignes et totaux de l'estimation courante, avec ces réglages.
fn current(
    ws: &Workspace,
    doc: &str,
    margin_pct: Option<f64>,
    overrides: Vec<Override>,
) -> Result<(Vec<SnapshotLine>, SnapshotTotals), CommandError> {
    let built = EstimateBuild.run(
        BuildInput {
            doc: doc.to_owned(),
            margin_pct,
            overrides,
            group_by: Vec::new(),
        },
        ws,
    )?;
    Ok((
        built.lines.iter().map(frozen).collect(),
        frozen_totals(&built.totals),
    ))
}

fn snapshot_not_found(id: &str, path: &str) -> CommandError {
    CommandError::new("snapshot_not_found")
        .param("snapshot_id", id.to_owned())
        .at(path)
}

fn name_taken(name: &str) -> CommandError {
    CommandError::new("snapshot_name_taken")
        .param("name", name.to_owned())
        .at("/name")
}

fn restore_inverse(doc: String, snapshots: Vec<TakeoffSnapshot>) -> Inverse {
    Inverse::new(
        TakeoffSnapshotRestore::NAME,
        RestoreInput { doc, snapshots },
    )
}

fn find<'a>(p: &'a Project, id: &str, path: &str) -> Result<&'a TakeoffSnapshot, CommandError> {
    p.takeoff_snapshots
        .iter()
        .find(|s| s.id.to_string() == id)
        .ok_or_else(|| snapshot_not_found(id, path))
}

// --- takeoff.snapshot.create -----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Nom de l'instantané (ex. `Devis signé`), unique dans le projet.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Marge globale de l'estimation figée, comme `estimate.build`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_pct: Option<f64>,
    /// Réglages par ligne ou lot de travaux, comme `estimate.build`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<Override>,
    /// Identifiant imposé (rejeu de l'historique) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_id: Option<ProjectId>,
    /// Date imposée (rejeu de l'historique) ; par défaut maintenant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<Timestamp>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateOutput {
    pub snapshot_id: ProjectId,
    pub created_at: Timestamp,
    /// Lignes figées.
    pub lines: usize,
    pub totals: Amounts,
}

pub struct TakeoffSnapshotCreate;
impl CommandInfo for TakeoffSnapshotCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "takeoff.snapshot.create";
    const SUMMARY_KEY: &'static str = "takeoff-snapshot-create-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "snapshot_name_taken", "invalid_input"];
}

impl Mutation<Workspace> for TakeoffSnapshotCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let name = input.name.trim().to_owned();
        if name.is_empty() {
            return Err(crate::wall::invalid(Self::NAME, "/name"));
        }
        let (lines, totals) = current(ws, &input.doc, input.margin_pct, input.overrides.clone())?;
        let snapshot = TakeoffSnapshot {
            id: input.snapshot_id.unwrap_or_else(|| ws.new_id()),
            name: name.clone(),
            created_at: input.created_at.unwrap_or_else(|| ws.now()),
            margin_pct: input.margin_pct,
            overrides: input.overrides.iter().map(from_override).collect(),
            lines,
            totals,
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if p.takeoff_snapshots.iter().any(|s| s.name == name) {
            return Err(name_taken(&name));
        }
        if p.takeoff_snapshots.iter().any(|s| s.id == snapshot.id) {
            return Err(crate::wall::invalid(Self::NAME, "/snapshot_id"));
        }
        let output = CreateOutput {
            snapshot_id: snapshot.id,
            created_at: snapshot.created_at.clone(),
            lines: snapshot.lines.len(),
            totals: amounts(&snapshot.totals),
        };
        let inverse = restore_inverse(input.doc, p.takeoff_snapshots.clone());
        p.takeoff_snapshots.push(snapshot);
        Ok(Done { output, inverse })
    }

    /// Le rejeu garde l'identifiant et la date de l'instantané.
    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["snapshot_id"] = Value::String(output.snapshot_id.to_string());
        v["created_at"] = Value::String(output.created_at.0.clone());
        v
    }
}

// --- takeoff.snapshot.list -------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

/// Instantané listé.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SnapshotItem {
    pub snapshot_id: ProjectId,
    pub name: String,
    pub created_at: Timestamp,
    pub lines: usize,
    pub totals: Amounts,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Dans l'ordre de création.
    pub snapshots: Vec<SnapshotItem>,
}

pub struct TakeoffSnapshotList;
impl CommandInfo for TakeoffSnapshotList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "takeoff.snapshot.list";
    const SUMMARY_KEY: &'static str = "takeoff-snapshot-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for TakeoffSnapshotList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(ListOutput {
            snapshots: p
                .takeoff_snapshots
                .iter()
                .map(|s| SnapshotItem {
                    snapshot_id: s.id,
                    name: s.name.clone(),
                    created_at: s.created_at.clone(),
                    lines: s.lines.len(),
                    totals: amounts(&s.totals),
                })
                .collect(),
        })
    }
}

// --- takeoff.snapshot.delete -----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub snapshot_id: String,
}

pub struct TakeoffSnapshotDelete;
impl CommandInfo for TakeoffSnapshotDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "takeoff.snapshot.delete";
    const SUMMARY_KEY: &'static str = "takeoff-snapshot-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "snapshot_not_found"];
}

impl Mutation<Workspace> for TakeoffSnapshotDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let at = p
            .takeoff_snapshots
            .iter()
            .position(|s| s.id.to_string() == input.snapshot_id)
            .ok_or_else(|| snapshot_not_found(&input.snapshot_id, "/snapshot_id"))?;
        let inverse = restore_inverse(input.doc, p.takeoff_snapshots.clone());
        p.takeoff_snapshots.remove(at);
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- takeoff.snapshot.restore ----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Instantanés du projet, tels quels.
    pub snapshots: Vec<TakeoffSnapshot>,
}

pub struct TakeoffSnapshotRestore;
impl CommandInfo for TakeoffSnapshotRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "takeoff.snapshot.restore";
    const SUMMARY_KEY: &'static str = "takeoff-snapshot-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Mutation<Workspace> for TakeoffSnapshotRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.takeoff_snapshots, input.snapshots);
        Ok(Done {
            output: Nothing {},
            inverse: restore_inverse(input.doc, before),
        })
    }
}

// --- takeoff.snapshot.diff -------------------------------------------------------------------

/// Statut d'une ligne comparée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DiffStatus {
    /// Absente de `from`, présente dans `to`.
    Added,
    /// Présente dans `from`, absente de `to`.
    Removed,
    /// Présente des deux côtés, quantité ou coût changé.
    Changed,
}

/// Écart d'une clé de ligne (REQ-03, REQ-04).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DiffLine {
    pub key: String,
    pub status: DiffStatus,
    pub category: String,
    /// Clé de traduction du libellé de la catégorie.
    pub description_key: String,
    /// Libellé du prix ou nom de l'ouvrage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    pub unit: String,
    pub trade: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    /// Quantités de départ et d'arrivée (0 pour une ligne ajoutée ou supprimée).
    pub from_quantity: f64,
    pub to_quantity: f64,
    /// Écart de quantité, `to - from`.
    pub dq: f64,
    /// Coûts HT de départ et d'arrivée, en centimes.
    pub from_cost_cents: i64,
    pub to_cost_cents: i64,
    /// Écart de coût HT, `to - from`, en centimes.
    pub dcost_cents: i64,
}

/// Totaux comparés (REQ-05).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DiffTotals {
    pub from: Amounts,
    pub to: Amounts,
    /// Écart HT, `to - from`, en centimes.
    pub dht_cents: i64,
    /// Écart TTC, `to - from`, en centimes.
    pub dttc_cents: i64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiffInput {
    /// Document visé.
    pub doc: String,
    /// Instantané de départ.
    pub from: String,
    /// Instantané d'arrivée, ou `current` (par défaut) : l'estimation courante, chiffrée avec les
    /// réglages de l'instantané de départ.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Fichier où exporter la comparaison (REQ-06) ; absent : pas d'export.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Format de l'export ; par défaut `xlsx`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<TableFormat>,
    /// Langue des libellés de l'export ; absente : celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DiffOutput {
    /// Clés ajoutées, supprimées ou changées, triées par clé ; les clés identiques sont omises.
    pub lines: Vec<DiffLine>,
    pub totals: DiffTotals,
    /// Fichier écrit, si `path` est donné.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// Ligne regroupée par clé.
struct Sum<'a> {
    first: &'a SnapshotLine,
    quantity: f64,
    cost: i64,
}

fn by_key(lines: &[SnapshotLine]) -> BTreeMap<&str, Sum<'_>> {
    let mut m: BTreeMap<&str, Sum<'_>> = BTreeMap::new();
    for l in lines {
        let s = m.entry(l.key.as_str()).or_insert(Sum {
            first: l,
            quantity: 0.0,
            cost: 0,
        });
        s.quantity += l.quantity;
        s.cost += l.total_ht_cents;
    }
    m
}

fn round3(q: f64) -> f64 {
    let r = (q * 1000.0).round() / 1000.0;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

/// Compare deux jeux de lignes, par clé.
pub fn diff_lines(from: &[SnapshotLine], to: &[SnapshotLine]) -> Vec<DiffLine> {
    let a = by_key(from);
    let b = by_key(to);
    let mut keys: Vec<&str> = a.keys().chain(b.keys()).copied().collect();
    keys.sort_unstable();
    keys.dedup();
    let mut out = Vec::new();
    for k in keys {
        let (fa, fb) = (a.get(k), b.get(k));
        let status = match (fa, fb) {
            (None, Some(_)) => DiffStatus::Added,
            (Some(_), None) => DiffStatus::Removed,
            _ => DiffStatus::Changed,
        };
        let fq = fa.map_or(0.0, |s| round3(s.quantity));
        let tq = fb.map_or(0.0, |s| round3(s.quantity));
        let fc = fa.map_or(0, |s| s.cost);
        let tc = fb.map_or(0, |s| s.cost);
        if status == DiffStatus::Changed && fq == tq && fc == tc {
            continue;
        }
        let l = fb.or(fa).expect("clé d'un des deux côtés").first;
        out.push(DiffLine {
            key: k.to_owned(),
            status,
            category: l.category.clone(),
            description_key: l.description_key.clone(),
            label: l.price_label.clone().or_else(|| l.label.clone()),
            code: l.code.clone(),
            unit: l.unit.clone(),
            trade: l.trade.clone(),
            phase: l.phase.clone(),
            room_id: l.room_id,
            lot_id: l.lot_id,
            from_quantity: fq,
            to_quantity: tq,
            dq: round3(tq - fq),
            from_cost_cents: fc,
            to_cost_cents: tc,
            dcost_cents: tc - fc,
        });
    }
    out
}

/// Colonnes de l'export de la comparaison.
const DIFF_COLUMNS: [&str; 10] = [
    "status",
    "label",
    "trade",
    "room",
    "unit",
    "quantity-from",
    "quantity-to",
    "quantity-delta",
    "cost-from",
    "cost-to",
];
const C_QF: u32 = 5;
const C_QT: u32 = 6;
const C_CF: u32 = 8;
const C_CT: u32 = 9;
const C_CD: u32 = 10;

fn status_key(s: DiffStatus) -> &'static str {
    match s {
        DiffStatus::Added => "export-snapshot-status-added",
        DiffStatus::Removed => "export-snapshot-status-removed",
        DiffStatus::Changed => "export-snapshot-status-changed",
    }
}

fn diff_label(tr: &Tr<'_>, l: &DiffLine) -> String {
    l.label.clone().unwrap_or_else(|| tr.t(&l.description_key))
}

/// Classeur de la comparaison : une feuille d'écarts, puis les totaux HT et TTC.
pub fn diff_workbook(
    p: &Project,
    lang: &str,
    lines: &[DiffLine],
    totals: &DiffTotals,
    titles: (&str, &str),
) -> Workbook {
    let tr = Tr { lang };
    let mut header: Vec<Cell> = DIFF_COLUMNS
        .iter()
        .map(|c| Cell::bold(tr.t(&format!("export-column-{c}"))))
        .collect();
    header.push(Cell::bold(tr.t("export-column-cost-delta")));
    let mut rows = vec![
        vec![
            Cell::bold(tr.with("export-snapshot-title", "from", titles.0.to_owned())),
            Cell::text(tr.with("export-snapshot-to", "to", titles.1.to_owned())),
        ],
        header,
    ];
    let first = rows.len() as u32;
    for l in lines {
        let r = rows.len() as u32;
        let (qf, _) = qty_fmt(&l.unit);
        rows.push(vec![
            Cell::text(tr.t(status_key(l.status))),
            Cell::text(diff_label(&tr, l)),
            Cell::text(tr.trade(&l.trade)),
            Cell::text(room_name(p, l.room_id)),
            Cell::text(tr.unit(&l.unit)),
            Cell::Num(l.from_quantity, qf),
            Cell::Num(l.to_quantity, qf),
            Cell::Formula(
                Expr::Round(Box::new(at(C_QT, r) + Expr::Num(-1.0) * at(C_QF, r)), 3),
                l.dq,
                qf,
            ),
            Cell::Num(cents(l.from_cost_cents), Fmt::Money),
            Cell::Num(cents(l.to_cost_cents), Fmt::Money),
            Cell::Formula(
                Expr::Round(Box::new(at(C_CT, r) + Expr::Num(-1.0) * at(C_CF, r)), 2),
                cents(l.dcost_cents),
                Fmt::MoneyBold,
            ),
        ]);
    }
    let last = rows.len() as u32 - 1;
    rows.push(vec![]);
    let sum = |c: u32, v: i64| {
        Cell::Formula(
            if lines.is_empty() {
                Expr::Num(0.0)
            } else {
                Expr::Sum(vec![column(None, c, first, last)])
            },
            cents(v),
            Fmt::MoneyBold,
        )
    };
    let mut ht = vec![Cell::Empty; DIFF_COLUMNS.len() + 1];
    ht[1] = Cell::bold(tr.t("export-snapshot-lines-delta"));
    ht[C_CD as usize] = sum(C_CD, lines.iter().map(|l| l.dcost_cents).sum());
    rows.push(ht);
    for (key, from, to) in [
        ("export-total-ht", totals.from.ht_cents, totals.to.ht_cents),
        (
            "export-total-ttc",
            totals.from.ttc_cents,
            totals.to.ttc_cents,
        ),
    ] {
        let r = rows.len() as u32;
        let mut row = vec![Cell::Empty; DIFF_COLUMNS.len() + 1];
        row[1] = Cell::bold(tr.t(key));
        row[C_CF as usize] = Cell::Num(cents(from), Fmt::Money);
        row[C_CT as usize] = Cell::Num(cents(to), Fmt::Money);
        row[C_CD as usize] = Cell::Formula(
            Expr::Round(Box::new(at(C_CT, r) + Expr::Num(-1.0) * at(C_CF, r)), 2),
            cents(to - from),
            Fmt::MoneyBold,
        );
        rows.push(row);
    }
    Workbook {
        sheets: vec![Sheet {
            name: crate::spreadsheet::sheet_name(&tr.t("export-snapshot-sheet"), &[]),
            rows,
            widths: vec![
                12.0, 36.0, 20.0, 18.0, 8.0, 12.0, 12.0, 12.0, 14.0, 14.0, 14.0,
            ],
        }],
    }
}

fn diff_csv(p: &Project, lang: &str, lines: &[DiffLine]) -> Vec<u8> {
    let tr = Tr { lang };
    let mut header: Vec<CsvValue> = DIFF_COLUMNS
        .iter()
        .map(|c| CsvValue::Text(tr.t(&format!("export-column-{c}"))))
        .collect();
    header.push(CsvValue::Text(tr.t("export-column-cost-delta")));
    let mut rows = vec![header];
    for l in lines {
        let (_, dec) = qty_fmt(&l.unit);
        rows.push(vec![
            CsvValue::Text(tr.t(status_key(l.status))),
            CsvValue::Text(diff_label(&tr, l)),
            CsvValue::Text(tr.trade(&l.trade)),
            CsvValue::Text(room_name(p, l.room_id)),
            CsvValue::Text(tr.unit(&l.unit)),
            CsvValue::Num(l.from_quantity, dec),
            CsvValue::Num(l.to_quantity, dec),
            CsvValue::Num(l.dq, dec),
            CsvValue::Num(cents(l.from_cost_cents), 2),
            CsvValue::Num(cents(l.to_cost_cents), 2),
            CsvValue::Num(cents(l.dcost_cents), 2),
        ]);
    }
    csv(&rows, tr.decimal_comma())
}

pub struct TakeoffSnapshotDiff;
impl CommandInfo for TakeoffSnapshotDiff {
    type Input = DiffInput;
    type Output = DiffOutput;
    const NAME: &'static str = "takeoff.snapshot.diff";
    const SUMMARY_KEY: &'static str = "takeoff-snapshot-diff-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "snapshot_not_found",
        "invalid_input",
        "write_failed",
    ];
}

impl Query<Workspace> for TakeoffSnapshotDiff {
    fn run(&self, input: DiffInput, ws: &Workspace) -> Result<DiffOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let from = find(p, &input.from, "/from")?;
        let to_id = input.to.as_deref().unwrap_or("current");
        let (to_lines, to_totals, to_name) = if to_id == "current" {
            let (l, t) = current(
                ws,
                &input.doc,
                from.margin_pct,
                from.overrides.iter().map(to_override).collect(),
            )?;
            let tr = Tr {
                lang: &language(p, input.locale.as_deref()),
            };
            (l, t, tr.t("export-snapshot-current"))
        } else {
            let s = find(p, to_id, "/to")?;
            (s.lines.clone(), s.totals.clone(), s.name.clone())
        };
        let lines = diff_lines(&from.lines, &to_lines);
        let totals = DiffTotals {
            from: amounts(&from.totals),
            to: amounts(&to_totals),
            dht_cents: to_totals.ht_cents - from.totals.ht_cents,
            dttc_cents: to_totals.ttc_cents - from.totals.ttc_cents,
        };
        if let Some(path) = &input.path {
            let lang = language(p, input.locale.as_deref());
            let bytes = match input.format.unwrap_or(TableFormat::Xlsx) {
                TableFormat::Csv => diff_csv(p, &lang, &lines),
                f => {
                    let wb = diff_workbook(p, &lang, &lines, &totals, (&from.name, &to_name));
                    if f == TableFormat::Xlsx {
                        xlsx(&wb)
                    } else {
                        ods(&wb)
                    }
                }
            };
            write(ws, path, &bytes)?;
        }
        Ok(DiffOutput {
            lines,
            totals,
            path: input.path,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(TakeoffSnapshotCreate)?;
    reg.register_query(TakeoffSnapshotList)?;
    reg.register_mutation(TakeoffSnapshotDelete)?;
    reg.register_query(TakeoffSnapshotDiff)?;
    reg.register_mutation(TakeoffSnapshotRestore)
}
