//! Surface pondérée et tantièmes d'une division en lots (S05.8) : `weighting.set`,
//! `weighting.restore`, `shares.compute` et `shares.export`.
//!
//! Surface pondérée d'un lot : somme, sur ses pièces fermées, de la surface au sol (S05.2) multipliée
//! par le coefficient de l'usage de la pièce, le tout multiplié par le coefficient de situation du
//! lot. Coefficients : ceux du projet (`Project::weighting`), sinon les valeurs indicatives de
//! `data/lots/weighting.json`, sinon 1. Les parties communes ne reçoivent pas de tantièmes.
//! Tantièmes : la base répartie au prorata des surfaces pondérées, arrondie à l'entier par la
//! méthode des plus forts restes (départage par identifiant de lot) pour que la somme égale la
//! base.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use plancraft_model::{LotKind, Project, ProjectId, RoomUsage, Weighting};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::Nothing;
use crate::lot::lot_not_found;
use crate::project::Workspace;
use crate::spreadsheet::{column, csv, ods, xlsx, Cell, CsvValue, Expr, Fmt, Sheet, Workbook};
use crate::surface::{report, ReportPhase};
use crate::table_export::{language, write, TableFormat};
use crate::{CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry};

/// Plus grand coefficient accepté.
pub const MAX_COEFFICIENT: f64 = 100.0;

#[derive(Deserialize)]
struct Defaults {
    room_types: BTreeMap<RoomUsage, f64>,
}

/// Coefficients indicatifs fournis par usage de pièce.
pub fn default_coefficients() -> &'static BTreeMap<RoomUsage, f64> {
    static D: OnceLock<Defaults> = OnceLock::new();
    &D.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/lots/weighting.json"))
            .expect("data/lots/weighting.json valide")
    })
    .room_types
}

/// Coefficient d'un usage de pièce dans le projet : le sien, sinon la valeur fournie, sinon 1.
pub fn room_coefficient(w: &Weighting, usage: Option<RoomUsage>) -> f64 {
    usage
        .and_then(|u| {
            w.room_types
                .get(&u)
                .or_else(|| default_coefficients().get(&u))
                .copied()
        })
        .unwrap_or(1.0)
}

/// Coefficient de situation d'un lot (1 par défaut).
pub fn lot_coefficient(w: &Weighting, lot: ProjectId) -> f64 {
    w.lots.get(&lot).copied().unwrap_or(1.0)
}

fn invalid_coefficient(path: String) -> CommandError {
    CommandError::new("invalid_coefficient").at(path)
}

fn check(v: f64, path: String) -> Result<(), CommandError> {
    if v.is_finite() && (0.0..=MAX_COEFFICIENT).contains(&v) {
        Ok(())
    } else {
        Err(invalid_coefficient(path))
    }
}

/// Coefficients enregistrés tous acceptables (`weighting.restore`, fichier modifié à la main).
/// Chemins relatifs à `prefix`.
fn check_weighting(w: &Weighting, prefix: &str) -> Result<(), CommandError> {
    for (u, v) in &w.room_types {
        check(*v, format!("{prefix}/room_types/{}", usage_key(*u)))?;
    }
    for (id, v) in &w.lots {
        check(*v, format!("{prefix}/lots/{id}"))?;
    }
    Ok(())
}

fn usage_key(u: RoomUsage) -> String {
    serde_json::to_value(u)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

// --- weighting.set ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Document visé.
    pub doc: String,
    /// Coefficient par usage de pièce ; `null` : revient à la valeur fournie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_types: Option<BTreeMap<RoomUsage, Option<f64>>>,
    /// Coefficient de situation par lot ; `null` : revient à 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lots: Option<BTreeMap<ProjectId, Option<f64>>>,
}

/// Coefficients en vigueur : chaque usage de pièce (fourni ou du projet) et chaque lot du projet.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WeightingOutput {
    pub room_types: BTreeMap<RoomUsage, f64>,
    pub lots: BTreeMap<ProjectId, f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetOutput {
    pub weighting: WeightingOutput,
}

/// Coefficients en vigueur du projet.
pub fn effective(p: &Project) -> WeightingOutput {
    let mut room_types = default_coefficients().clone();
    room_types.extend(p.weighting.room_types.iter().map(|(k, v)| (*k, *v)));
    WeightingOutput {
        room_types,
        lots: p
            .lots
            .iter()
            .map(|l| (l.id, lot_coefficient(&p.weighting, l.id)))
            .collect(),
    }
}

pub struct WeightingSet;
impl CommandInfo for WeightingSet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "weighting.set";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "room_types": {"cellar": 0.4}}"#,
        output: r#"{"weighting": {"room_types": {"attic": 0.5, "cellar": 0.4, "garage": 0.5, "laundry": 0.8, "storage": 0.5, "technical_room": 0.5, "veranda": 0.6}, "lots": {}}}"#,
    }];
    const SUMMARY_KEY: &'static str = "weighting-set-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "invalid_coefficient", "lot_not_found"];
}

fn restore(doc: &str, weighting: Weighting) -> Inverse {
    Inverse::new(
        WeightingRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            weighting,
        },
    )
}

impl Mutation<Workspace> for WeightingSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<Done<SetOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        for (u, v) in input.room_types.iter().flatten() {
            if let Some(v) = v {
                check(*v, format!("/room_types/{}", usage_key(*u)))?;
            }
        }
        for (id, v) in input.lots.iter().flatten() {
            if !p.lots.iter().any(|l| l.id == *id) {
                return Err(lot_not_found(*id).at(format!("/lots/{id}")));
            }
            if let Some(v) = v {
                check(*v, format!("/lots/{id}"))?;
            }
        }
        let before = p.weighting.clone();
        for (u, v) in input.room_types.unwrap_or_default() {
            match v {
                Some(v) => p.weighting.room_types.insert(u, v),
                None => p.weighting.room_types.remove(&u),
            };
        }
        for (id, v) in input.lots.unwrap_or_default() {
            match v {
                Some(v) => p.weighting.lots.insert(id, v),
                None => p.weighting.lots.remove(&id),
            };
        }
        Ok(Done {
            output: SetOutput {
                weighting: effective(p),
            },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- weighting.restore -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Pondération du projet à remettre.
    pub weighting: Weighting,
}

/// `weighting.restore` : remet la pondération (annulation de `weighting.set`).
pub struct WeightingRestore;
impl CommandInfo for WeightingRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "weighting.restore";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "weighting": {}}"#,
        output: r#"{}"#,
    }];
    const SUMMARY_KEY: &'static str = "weighting-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_coefficient"];
}

impl Mutation<Workspace> for WeightingRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        check_weighting(&input.weighting, "/weighting")?;
        let before = std::mem::replace(&mut p.weighting, input.weighting);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

// --- shares.compute --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ComputeInput {
    /// Document visé.
    pub doc: String,
    /// Base de répartition (1000, 10000…).
    #[schemars(range(min = 1))]
    pub base: u64,
}

/// Pièce d'un lot pondérée.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct SharesRoom {
    pub room_id: ProjectId,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<RoomUsage>,
    /// Surface au sol (S05.2).
    pub floor_mm2: f64,
    pub coefficient: f64,
    pub weighted_mm2: f64,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct SharesLot {
    pub lot_id: ProjectId,
    pub number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub rooms: Vec<SharesRoom>,
    /// Surface au sol des pièces fermées.
    pub floor_mm2: f64,
    /// Somme des surfaces pondérées des pièces, avant le coefficient de situation.
    pub rooms_weighted_mm2: f64,
    /// Coefficient de situation du lot.
    pub coefficient: f64,
    /// Surface pondérée du lot (REQ-02, REQ-03).
    pub weighted_mm2: f64,
    /// Tantièmes (REQ-04, REQ-05).
    pub shares: u64,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ComputeOutput {
    /// Lots, parties communes exceptées, dans l'ordre du projet.
    pub lots: Vec<SharesLot>,
    pub base: u64,
    /// Somme des tantièmes répartis : la base, ou 0 sans lot ou sans surface pondérée.
    pub total: u64,
    pub warnings: Vec<SharesWarning>,
}

/// Avertissement de la répartition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SharesWarning {
    /// `room_not_closed` : pièce d'un lot non fermée, donc absente du calcul ;
    /// `no_weighted_area` : surfaces pondérées toutes nulles, aucun tantième réparti.
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    /// Numéro du lot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Nom de la pièce.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

pub struct SharesCompute;
impl CommandInfo for SharesCompute {
    type Input = ComputeInput;
    type Output = ComputeOutput;
    const NAME: &'static str = "shares.compute";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "base": 1000}"#,
        output: r#"{"lots": [], "base": 1000, "total": 0, "warnings": []}"#,
    }];
    const SUMMARY_KEY: &'static str = "shares-compute-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "invalid_input",
        "empty_lot",
        "invalid_coefficient",
    ];
}

fn empty_lot(id: ProjectId, number: &str) -> CommandError {
    CommandError::new("empty_lot")
        .param("lot_id", id.to_string())
        .param("number", number.to_owned())
}

/// Répartit `base` au prorata de `weights` (positifs, de somme non nulle) : parts entières par
/// la méthode des plus forts restes, départagées par `keys` croissantes.
pub fn largest_remainder(base: u64, weights: &[f64], keys: &[ProjectId]) -> Vec<u64> {
    let total: f64 = weights.iter().sum();
    let exact: Vec<f64> = weights.iter().map(|w| base as f64 * w / total).collect();
    let mut out: Vec<u64> = exact.iter().map(|x| x.floor() as u64).collect();
    let given: u64 = out.iter().sum();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    // Plus fort reste d'abord ; égalité (à 1e-9 près) : plus petit identifiant.
    order.sort_by(|&a, &b| {
        let (ra, rb) = (exact[a] - exact[a].floor(), exact[b] - exact[b].floor());
        if (ra - rb).abs() < 1e-9 {
            keys[a].cmp(&keys[b])
        } else {
            rb.total_cmp(&ra)
        }
    });
    for &i in order.iter().take(base.saturating_sub(given) as usize) {
        out[i] += 1;
    }
    out
}

/// Surfaces pondérées et tantièmes du projet (REQ-02 à REQ-05, REQ-07).
pub fn compute(p: &Project, base: u64) -> Result<ComputeOutput, CommandError> {
    check_weighting(&p.weighting, "/weighting")?;
    let surfaces = report(p, None, ReportPhase::Projected);
    let rooms: BTreeMap<ProjectId, &plancraft_model::Room> = p
        .levels
        .iter()
        .flat_map(|l| &l.rooms)
        .map(|r| (r.id, r))
        .collect();
    let mut lots = Vec::new();
    let mut warnings = Vec::new();
    for lot in p.lots.iter().filter(|l| l.kind != LotKind::CommonPart) {
        let mut out_rooms = Vec::new();
        for rs in surfaces.levels.iter().flat_map(|l| &l.rooms) {
            let Some(room) = rooms.get(&rs.room_id) else {
                continue;
            };
            if room.lot_id != Some(lot.id) {
                continue;
            }
            if rs.not_closed {
                warnings.push(SharesWarning {
                    code: "room_not_closed".into(),
                    lot_id: Some(lot.id),
                    number: Some(lot.number.clone()),
                    room_id: Some(rs.room_id),
                    name: Some(rs.name.clone()),
                });
                continue;
            }
            let coefficient = room_coefficient(&p.weighting, room.usage);
            out_rooms.push(SharesRoom {
                room_id: rs.room_id,
                name: rs.name.clone(),
                usage: room.usage,
                floor_mm2: rs.floor_mm2,
                coefficient,
                weighted_mm2: rs.floor_mm2 * coefficient,
            });
        }
        if out_rooms.is_empty() {
            return Err(empty_lot(lot.id, &lot.number));
        }
        let floor: f64 = out_rooms.iter().map(|r| r.floor_mm2).sum();
        let rooms_weighted: f64 = out_rooms.iter().map(|r| r.weighted_mm2).sum();
        let coefficient = lot_coefficient(&p.weighting, lot.id);
        lots.push(SharesLot {
            lot_id: lot.id,
            number: lot.number.clone(),
            name: lot.name.clone(),
            rooms: out_rooms,
            floor_mm2: floor,
            rooms_weighted_mm2: rooms_weighted,
            coefficient,
            weighted_mm2: rooms_weighted * coefficient,
            shares: 0,
        });
    }
    let weights: Vec<f64> = lots.iter().map(|l| l.weighted_mm2).collect();
    if weights.iter().sum::<f64>() > 0.0 {
        let keys: Vec<ProjectId> = lots.iter().map(|l| l.lot_id).collect();
        for (l, s) in lots
            .iter_mut()
            .zip(largest_remainder(base, &weights, &keys))
        {
            l.shares = s;
        }
    } else if !lots.is_empty() {
        warnings.push(SharesWarning {
            code: "no_weighted_area".into(),
            lot_id: None,
            number: None,
            room_id: None,
            name: None,
        });
    }
    Ok(ComputeOutput {
        total: lots.iter().map(|l| l.shares).sum(),
        lots,
        base,
        warnings,
    })
}

fn check_base(command: &str, base: u64) -> Result<(), CommandError> {
    if base == 0 {
        Err(crate::wall::invalid(command, "/base"))
    } else {
        Ok(())
    }
}

impl Query<Workspace> for SharesCompute {
    fn run(&self, input: ComputeInput, ws: &Workspace) -> Result<ComputeOutput, CommandError> {
        check_base(Self::NAME, input.base)?;
        compute(&ws.doc(&input.doc)?.project, input.base)
    }
}

// --- shares.export ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportInput {
    /// Document visé.
    pub doc: String,
    /// Fichier à écrire.
    pub path: String,
    pub format: TableFormat,
    /// Base de répartition.
    #[schemars(range(min = 1))]
    pub base: u64,
    /// Langue des libellés et des nombres (`fr`, `en`…) ; absente : celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExportOutput {
    pub path: String,
    /// Lots écrits.
    pub rows: usize,
    /// Avertissements de `shares.compute`, écrits aussi sous le tableau.
    pub warnings: Vec<SharesWarning>,
}

pub struct SharesExport;
impl CommandInfo for SharesExport {
    type Input = ExportInput;
    type Output = ExportOutput;
    const NAME: &'static str = "shares.export";
    const SUMMARY_KEY: &'static str = "shares-export-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "invalid_input",
        "empty_lot",
        "invalid_coefficient",
        "no_weighted_area",
        "write_failed",
    ];
}

const COLUMNS: [&str; 7] = [
    "lot",
    "name",
    "floor",
    "rooms-weighted",
    "coefficient",
    "weighted",
    "shares",
];

fn m2(mm2: f64) -> f64 {
    crate::spreadsheet::round(mm2 / 1e6, 2)
}

fn header(lang: &str) -> Vec<String> {
    COLUMNS
        .iter()
        .map(|c| crate::i18n::translate(lang, &format!("shares-column-{c}"), &Default::default()))
        .collect()
}

/// Une note par pièce non fermée, à écrire sous le tableau.
fn notes(lang: &str, out: &ComputeOutput) -> Vec<String> {
    out.warnings
        .iter()
        .filter(|w| w.code == "room_not_closed")
        .map(|w| {
            let params = [("number", &w.number), ("name", &w.name)]
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v.clone().unwrap_or_default().into()))
                .collect();
            crate::i18n::translate(lang, "panel-shares-not-closed", &params)
        })
        .collect()
}

/// Classeur des tantièmes : une ligne par lot, total des tantièmes en formule, puis les notes.
pub fn workbook(lang: &str, out: &ComputeOutput) -> Workbook {
    let mut rows = vec![header(lang).into_iter().map(Cell::bold).collect::<Vec<_>>()];
    for l in &out.lots {
        let r = rows.len() as u32;
        let weighted = m2(l.rooms_weighted_mm2) * l.coefficient;
        rows.push(vec![
            Cell::text(l.number.clone()),
            Cell::text(l.name.clone().unwrap_or_default()),
            Cell::Num(m2(l.floor_mm2), Fmt::Dec2),
            Cell::Num(m2(l.rooms_weighted_mm2), Fmt::Dec2),
            Cell::Num(l.coefficient, Fmt::Dec3),
            Cell::Formula(
                Expr::Round(
                    Box::new(crate::spreadsheet::at(3, r) * crate::spreadsheet::at(4, r)),
                    2,
                ),
                crate::spreadsheet::round(weighted, 2),
                Fmt::Dec2,
            ),
            Cell::Num(l.shares as f64, Fmt::Int),
        ]);
    }
    let last = rows.len() as u32 - 1;
    let mut total_row = vec![Cell::bold(crate::i18n::translate(
        lang,
        "shares-total",
        &Default::default(),
    ))];
    total_row.extend((0..5).map(|_| Cell::Empty));
    total_row.push(Cell::Formula(
        Expr::Sum(vec![column(None, 6, 1, last.max(1))]),
        out.total as f64,
        Fmt::Int,
    ));
    rows.push(total_row);
    rows.extend(notes(lang, out).into_iter().map(|n| vec![Cell::text(n)]));
    Workbook {
        sheets: vec![Sheet {
            name: crate::i18n::translate(lang, "shares-sheet", &Default::default()),
            rows,
            widths: vec![10.0, 28.0, 14.0, 16.0, 12.0, 16.0, 12.0],
        }],
    }
}

fn csv_rows(lang: &str, out: &ComputeOutput) -> Vec<Vec<CsvValue>> {
    let mut rows = vec![header(lang).into_iter().map(CsvValue::Text).collect()];
    for l in &out.lots {
        rows.push(vec![
            CsvValue::Text(l.number.clone()),
            CsvValue::Text(l.name.clone().unwrap_or_default()),
            CsvValue::Num(m2(l.floor_mm2), 2),
            CsvValue::Num(m2(l.rooms_weighted_mm2), 2),
            CsvValue::Num(l.coefficient, 3),
            CsvValue::Num(m2(l.weighted_mm2), 2),
            CsvValue::Num(l.shares as f64, 0),
        ]);
    }
    rows.extend(
        notes(lang, out)
            .into_iter()
            .map(|n| vec![CsvValue::Text(n)]),
    );
    rows
}

impl Query<Workspace> for SharesExport {
    fn run(&self, input: ExportInput, ws: &Workspace) -> Result<ExportOutput, CommandError> {
        check_base(Self::NAME, input.base)?;
        let p = &ws.doc(&input.doc)?.project;
        let out = compute(p, input.base)?;
        if !out.lots.is_empty() && out.total == 0 {
            return Err(CommandError::new("no_weighted_area"));
        }
        let lang = language(p, input.locale.as_deref());
        let bytes = match input.format {
            TableFormat::Csv => csv(&csv_rows(&lang, &out), lang != "en"),
            TableFormat::Xlsx => xlsx(&workbook(&lang, &out)),
            TableFormat::Ods => ods(&workbook(&lang, &out)),
        };
        write(ws, &input.path, &bytes)?;
        Ok(ExportOutput {
            path: input.path,
            rows: out.lots.len(),
            warnings: out.warnings,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(WeightingSet)?;
    reg.register_mutation(WeightingRestore)?;
    reg.register_query(SharesCompute)?;
    reg.register_query(SharesExport)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: u128) -> Vec<ProjectId> {
        (1..=n).map(ProjectId::from_u128).collect()
    }

    #[test]
    fn plus_forts_restes() {
        assert_eq!(
            largest_remainder(1000, &[45.0, 30.0, 25.0], &ids(3)),
            [450, 300, 250]
        );
        assert_eq!(
            largest_remainder(1000, &[1.0, 1.0, 1.0], &ids(3)),
            [334, 333, 333]
        );
        let s = largest_remainder(10000, &[3.3, 2.2, 7.1, 0.4], &ids(4));
        assert_eq!(s.iter().sum::<u64>(), 10000);
    }
}
