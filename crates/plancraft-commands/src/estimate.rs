//! Estimation (S17.4) : `estimate.build`.
//!
//! Une ligne d'estimation par ligne de métré (S17.1, lues sans rien changer) : prix unitaire du
//! bordereau, quantité, marge, total hors taxes. Le prix vient d'abord des prix copiés dans le
//! projet, puis de la bibliothèque de l'utilisateur (avertissement `price_from_library` : le prix
//! n'est pas encore copié dans le projet). Un prix s'applique aux lignes de sa catégorie, et de
//! son matériau ou de sa sorte s'il en a : le plus précis l'emporte, puis le premier code.
//!
//! Calcul en entiers (REQ-10) : quantité en millièmes, prix en centimes, marge en centièmes de
//! pour cent. La marge est un coefficient sur le déboursé, appliqué au prix unitaire avant
//! l'arrondi de la ligne : total = arrondi(quantité × prix × (1 + marge)), au centime le plus
//! proche (moitié vers le haut). La TVA se calcule par taux sur la somme des lignes HT du groupe.

use std::collections::BTreeMap;

use plancraft_model::{Price, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::pricebook::{by_code, user_prices};
use crate::project::Workspace;
use crate::takeoff::{Group, Line};
use crate::{CommandError, CommandInfo, Query, Registry};

/// Taux en centièmes de pour cent (`20` → 2000, `5.5` → 550).
pub fn basis_points(pct: f64) -> i64 {
    (pct * 100.0).round() as i64
}

/// Division entière arrondie au plus proche, moitié en s'éloignant de zéro.
fn div_round(n: i128, d: i128) -> i128 {
    if n >= 0 {
        (n + d / 2) / d
    } else {
        -((-n + d / 2) / d)
    }
}

/// Total HT d'une ligne en centimes : quantité × prix × (1 + marge), arrondi au centime.
pub fn line_total_cents(quantity: f64, unit_price_cents: i64, margin_bp: i64) -> i64 {
    let q = (quantity * 1000.0).round() as i128;
    let n = q * i128::from(unit_price_cents) * i128::from(10_000 + margin_bp);
    div_round(n, 1000 * 10_000) as i64
}

/// TVA d'une base HT à un taux en centièmes de pour cent, arrondie au centime.
pub fn vat_cents(base_ht_cents: i64, rate_bp: i64) -> i64 {
    div_round(i128::from(base_ht_cents) * i128::from(rate_bp), 10_000) as i64
}

/// Marge admise : de -100 % (exclu) à 1 000 %, au centième.
fn valid_margin(m: f64) -> bool {
    m.is_finite() && m > -100.0 && m <= 1000.0 && ((m * 100.0).round() - m * 100.0).abs() < 1e-6
}

/// Regroupements des totaux.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum EstimateGroupBy {
    /// Lot de copropriété (S05.5).
    Lot,
    /// État de phase (S16.3).
    Phase,
    /// Lot de travaux.
    Trade,
}

/// Réglage d'une ligne ou d'un lot de travaux (REQ-05).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Override {
    /// Ligne de métré visée ; ou bien `trade`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_id: Option<String>,
    /// Lot de travaux visé (toutes ses lignes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade: Option<String>,
    /// Marge en pour cent, à la place de la marge globale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_pct: Option<f64>,
    /// Code du prix à appliquer à la ligne (avec `line_id` seulement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BuildInput {
    /// Document visé.
    pub doc: String,
    /// Marge globale en pour cent ; absente : 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_pct: Option<f64>,
    /// Marges et prix par ligne ou par lot de travaux ; la ligne l'emporte sur le lot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<Override>,
    /// Regroupements des totaux (`groups`) ; absents : totaux du projet seuls.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group_by: Vec<EstimateGroupBy>,
    /// Langue des noms (`fr`, `en`…) ; absente : celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

/// Provenance du prix d'une ligne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PriceSource {
    /// Prix copié dans le projet.
    Project,
    /// Prix de la bibliothèque de l'utilisateur, pas encore copié dans le projet.
    User,
}

/// Ligne d'estimation (REQ-04).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct EstimateLine {
    /// Ligne de métré d'origine.
    pub line_id: String,
    pub category: String,
    pub description_key: String,
    /// Nom lisible de l'ouvrage dans la langue demandée ; `kind` garde le code.
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// Code du prix appliqué ; absent : prix manquant (REQ-07).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Libellé donné au prix ; absent s'il est celui que l'application avait rempli : `name` le
    /// remplace, dans la langue demandée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_source: Option<PriceSource>,
    pub quantity: f64,
    pub unit: String,
    pub unit_price_cents: i64,
    pub margin_pct: f64,
    pub total_ht_cents: i64,
    pub vat_rate: f64,
    pub trade: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    pub level_id: ProjectId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
}

/// TVA d'un taux.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct VatTotal {
    pub vat_rate: f64,
    /// Base hors taxes à ce taux.
    pub base_ht_cents: i64,
    pub vat_cents: i64,
}

/// Totaux HT, TVA par taux et TTC (REQ-06).
#[derive(Debug, Clone, Default, PartialEq, Serialize, JsonSchema)]
pub struct Amounts {
    pub ht_cents: i64,
    pub vat_by_rate: Vec<VatTotal>,
    pub ttc_cents: i64,
}

/// Totaux d'un groupe.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct GroupTotals {
    pub group: Group,
    pub totals: Amounts,
}

/// Avertissement d'estimation.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Warning {
    /// `price_missing` (ligne gardée à prix zéro), `price_not_found` (code demandé inconnu),
    /// `unit_mismatch` (prix d'une autre unité que la ligne, gardée à prix zéro) ou
    /// `price_from_library` (prix pris dans la bibliothèque, pas encore copié dans le projet).
    pub code: String,
    /// Clé de traduction du message.
    pub message_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_code: Option<String>,
}

fn warning(code: &str, line_id: Option<&str>, price_code: Option<&str>) -> Warning {
    Warning {
        code: code.to_owned(),
        message_key: format!("warning-{}", code.replace('_', "-")),
        line_id: line_id.map(str::to_owned),
        price_code: price_code.map(str::to_owned),
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BuildOutput {
    pub lines: Vec<EstimateLine>,
    /// Totaux du projet.
    pub totals: Amounts,
    /// Totaux par groupe, si `group_by` est donné.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<GroupTotals>,
    pub warnings: Vec<Warning>,
}

/// Prix d'un bordereau qui s'applique à la ligne : le plus précis, puis le premier code.
fn best<'a>(prices: &'a [Price], l: &Line) -> Option<&'a Price> {
    let mut found: Option<(&Price, usize)> = None;
    for p in prices {
        if p.category.as_deref() != Some(l.category.as_str()) {
            continue;
        }
        let filters = [(&p.material_id, &l.material_id), (&p.kind, &l.kind)];
        if filters
            .iter()
            .any(|(want, have)| want.is_some() && want != have)
        {
            continue;
        }
        let score = filters.iter().filter(|(want, _)| want.is_some()).count();
        let better = match found {
            None => true,
            Some((f, s)) => score > s || score == s && p.code < f.code,
        };
        if better {
            found = Some((p, score));
        }
    }
    found.map(|(p, _)| p)
}

/// Totaux d'un ensemble de lignes.
fn amounts<'a>(lines: impl Iterator<Item = &'a EstimateLine>) -> Amounts {
    let mut by_rate: BTreeMap<i64, i64> = BTreeMap::new();
    for l in lines {
        *by_rate.entry(basis_points(l.vat_rate)).or_default() += l.total_ht_cents;
    }
    let vat_by_rate: Vec<VatTotal> = by_rate
        .into_iter()
        .map(|(bp, base)| VatTotal {
            vat_rate: bp as f64 / 100.0,
            base_ht_cents: base,
            vat_cents: vat_cents(base, bp),
        })
        .collect();
    let ht_cents = vat_by_rate.iter().map(|v| v.base_ht_cents).sum();
    let ttc_cents = ht_cents + vat_by_rate.iter().map(|v| v.vat_cents).sum::<i64>();
    Amounts {
        ht_cents,
        vat_by_rate,
        ttc_cents,
    }
}

fn invalid(field: String, detail: &str) -> CommandError {
    crate::wall::invalid(EstimateBuild::NAME, &field).param("detail", detail.to_owned())
}

pub struct EstimateBuild;
impl CommandInfo for EstimateBuild {
    type Input = BuildInput;
    type Output = BuildOutput;
    const NAME: &'static str = "estimate.build";
    const SUMMARY_KEY: &'static str = "estimate-build-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
}
impl Query<Workspace> for EstimateBuild {
    fn run(&self, input: BuildInput, ws: &Workspace) -> Result<BuildOutput, CommandError> {
        let global = input.margin_pct.unwrap_or(0.0);
        if !valid_margin(global) {
            return Err(invalid(
                "/margin_pct".into(),
                "marge de -100 à 1000 %, au centième",
            ));
        }
        for (i, o) in input.overrides.iter().enumerate() {
            if o.line_id.is_some() == o.trade.is_some() {
                return Err(invalid(
                    format!("/overrides/{i}"),
                    "line_id ou trade, l'un des deux",
                ));
            }
            if o.code.is_some() && o.line_id.is_none() {
                return Err(invalid(
                    format!("/overrides/{i}/code"),
                    "code avec line_id seulement",
                ));
            }
            if o.margin_pct.is_some_and(|m| !valid_margin(m)) {
                return Err(invalid(
                    format!("/overrides/{i}/margin_pct"),
                    "marge de -100 à 1000 %, au centième",
                ));
            }
        }
        let d = ws.doc(&input.doc)?;
        let project_prices = &d.project.prices;
        let library = user_prices(ws);
        let rules = crate::takeoff::rules(ws, &[]);
        let takeoff_lines = {
            let mut cache = d
                .takeoff
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            crate::takeoff::compute(&d.project, &rules, &mut cache)
        };
        let for_line = |l: &Line| {
            input
                .overrides
                .iter()
                .find(|o| o.line_id.as_deref() == Some(&l.line_id))
        };
        let for_trade = |l: &Line| {
            input
                .overrides
                .iter()
                .find(|o| o.trade.as_deref() == Some(&l.trade))
        };
        let lang = crate::table_export::language(&d.project, input.locale.as_deref());
        let namer = crate::takeoff_name::Namer::new(&d.project, &lang);
        let namers: Vec<_> = plancraft_i18n::languages()
            .map(|l| crate::takeoff_name::Namer::new(&d.project, l))
            .collect();
        let mut warnings = Vec::new();
        let mut lines = Vec::with_capacity(takeoff_lines.len());
        for l in &takeoff_lines {
            let line_o = for_line(l);
            let trade_o = for_trade(l);
            let margin = line_o
                .and_then(|o| o.margin_pct)
                .or_else(|| trade_o.and_then(|o| o.margin_pct))
                .unwrap_or(global);
            let price = match line_o.and_then(|o| o.code.as_deref()) {
                Some(code) => {
                    let found = by_code(project_prices, code)
                        .map(|p| (p, PriceSource::Project))
                        .or_else(|| by_code(&library, code).map(|p| (p, PriceSource::User)));
                    if found.is_none() {
                        warnings.push(warning("price_not_found", Some(&l.line_id), Some(code)));
                    }
                    found
                }
                None => best(project_prices, l)
                    .map(|p| (p, PriceSource::Project))
                    .or_else(|| best(&library, l).map(|p| (p, PriceSource::User))),
            };
            let price = match price {
                Some((p, _)) if p.unit.as_str() != l.unit => {
                    warnings.push(warning("unit_mismatch", Some(&l.line_id), Some(&p.code)));
                    None
                }
                Some(found) => Some(found),
                None => {
                    warnings.push(warning("price_missing", Some(&l.line_id), None));
                    None
                }
            };
            if let Some((p, PriceSource::User)) = price {
                let w = warning("price_from_library", None, Some(&p.code));
                if !warnings.contains(&w) {
                    warnings.push(w);
                }
            }
            let unit_price = price.map_or(0, |(p, _)| p.unit_price_cents);
            lines.push(EstimateLine {
                line_id: l.line_id.clone(),
                category: l.category.clone(),
                description_key: l.description_key.clone(),
                name: namer.name(l.item()),
                label: l.label.clone(),
                kind: l.kind.clone(),
                material_id: l.material_id.clone(),
                code: price.map(|(p, _)| p.code.clone()),
                // Un libellé rempli par l'application suit la langue demandée ; un libellé saisi reste.
                price_label: price
                    .map(|(p, _)| &p.label)
                    .filter(|x| !namers.iter().any(|n| n.filled(x, l.item())))
                    .cloned(),
                price_source: price.map(|(_, s)| s),
                quantity: l.quantity,
                unit: l.unit.clone(),
                unit_price_cents: unit_price,
                margin_pct: basis_points(margin) as f64 / 100.0,
                total_ht_cents: line_total_cents(l.quantity, unit_price, basis_points(margin)),
                vat_rate: price.map_or(0.0, |(p, _)| p.vat_rate),
                trade: l.trade.clone(),
                phase: l.phase.clone(),
                lot_id: l.lot_id,
                level_id: l.level_id,
                room_id: l.room_id,
            });
        }
        let totals = amounts(lines.iter());
        let groups = if input.group_by.is_empty() {
            Vec::new()
        } else {
            let mut by: BTreeMap<Group, Vec<&EstimateLine>> = BTreeMap::new();
            for l in &lines {
                let mut g = Group::default();
                for b in &input.group_by {
                    match b {
                        EstimateGroupBy::Lot => g.lot_id = l.lot_id,
                        EstimateGroupBy::Phase => g.phase = l.phase.clone(),
                        EstimateGroupBy::Trade => g.trade = Some(l.trade.clone()),
                    }
                }
                by.entry(g).or_default().push(l);
            }
            by.into_iter()
                .map(|(group, ls)| GroupTotals {
                    group,
                    totals: amounts(ls.into_iter()),
                })
                .collect()
        };
        Ok(BuildOutput {
            lines,
            totals,
            groups,
            warnings,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(EstimateBuild)
}
