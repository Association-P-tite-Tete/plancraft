//! Escaliers (S04.3) : `stair.create`, `stair.update`, `stair.delete`, `stair.restore`,
//! `stair.check`, `stair.list`.
//!
//! Un escalier part d'un niveau et arrive sur un autre. Seuls ses paramètres sont enregistrés ;
//! la hauteur à monter (différence des sols finis), le nombre de marches, le giron, le tracé et
//! les contrôles sont recalculés à chaque lecture : ils suivent les niveaux et les trémies.
//! Hauteur de marche visée, plage de Blondel et échappée viennent du référentiel de règles
//! (`<pays>.stairs.*`, règles de l'art, INV-7).

use plancraft_geom::ceiling::contains;
use plancraft_geom::stairs::{layout, run_coefficients, Layout, Spec};
use plancraft_model::{Level, Project, ProjectId, SlabBasis, Stair, StairShape};
use plancraft_rules::{Referential, Resolved, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Écart de hauteurs de marche essayé autour du nombre visé, pour tenir dans `max_run`.
const RISER_SEARCH: u32 = 4;

fn stair_not_found(id: ProjectId) -> CommandError {
    CommandError::new("stair_not_found")
        .param("stair_id", id.to_string())
        .at("/stair_id")
}

fn rule<'a>(p: &Project, name: &str) -> Result<Resolved<'a>, CommandError> {
    Referential::builtin()
        .find(&p.locale.jurisdiction, "stairs", name, p.reference_date())
        .map_err(|e| {
            let mut c = CommandError::new(e.code);
            for (k, v) in e.params {
                c = c.param(&k, v);
            }
            c
        })
}

fn number(r: &Resolved<'_>, name: &str) -> Result<f64, CommandError> {
    r.number(name).ok_or_else(|| {
        CommandError::new("rule_missing_for_country").param("rule_id", r.rule.id.clone())
    })
}

/// Sol fini d'un niveau au point `q` : plancher de la pièce qui le contient, sinon plancher du
/// niveau.
pub fn finished_floor_at(level: &Level, q: [f64; 2]) -> f64 {
    level
        .rooms
        .iter()
        .find(|r| contains(&r.polygon, q))
        .and_then(|r| crate::slab::finished_floor(level, r.id))
        .unwrap_or_else(|| {
            level
                .slabs
                .iter()
                .find(|s| s.basis == SlabBasis::Level)
                .map_or(level.elevation, |s| s.top(level))
        })
}

/// Escalier calculé.
#[derive(Debug, Clone)]
pub struct Computed {
    /// Hauteur à monter en mm (REQ-01).
    pub rise: f64,
    pub risers: u32,
    pub riser_height: f64,
    pub going: f64,
    pub layout: Layout,
    /// `stair_blondel_out_of_range` si aucune combinaison ne tient (REQ-12), puis les règles non
    /// vérifiées utilisées.
    pub warnings: Vec<RuleWarning>,
}

fn push_unique(w: &mut Vec<RuleWarning>, x: Option<RuleWarning>) {
    if let Some(x) = x {
        if !w.contains(&x) {
            w.push(x);
        }
    }
}

fn spec(s: &Stair, risers: u32, going: f64) -> Spec {
    Spec {
        shape: s.shape,
        origin: s.origin,
        direction_deg: s.direction_deg,
        width: s.width,
        stringer: s.stringer,
        treads: risers - 1,
        going,
    }
}

/// Giron maximal pour tenir dans `max_run` avec `risers` hauteurs.
fn max_going(s: &Stair, risers: u32) -> Option<f64> {
    let (a, b) = run_coefficients(s.shape, s.width, s.stringer, risers - 1);
    s.max_run.map(|m| (m - b) / a)
}

/// Calcule l'escalier `s` du niveau `from` (REQ-01 à REQ-06, REQ-10, REQ-12).
pub fn compute(p: &Project, from: &Level, s: &Stair) -> Result<Computed, CommandError> {
    let to = p
        .levels
        .iter()
        .find(|l| l.id == s.to_level_id)
        .ok_or_else(|| level_not_found(s.to_level_id).at("/to_level_id"))?;
    if to.id == from.id {
        return Err(invalid(StairCreate::NAME, "/to_level_id"));
    }
    let bottom = finished_floor_at(from, s.origin);
    let mut warnings = Vec::new();
    let rise_at = |q: [f64; 2]| finished_floor_at(to, q) - bottom;
    let mut rise = rise_at(s.origin);
    if rise <= 0.0 {
        return Err(invalid(StairCreate::NAME, "/to_level_id"));
    }
    // Deux passes : la hauteur se lit sous l'arrivée, qui dépend du tracé.
    for _ in 0..2 {
        let (risers, going, out) = choose(p, s, rise, &mut warnings)?;
        let l =
            layout(&spec(s, risers, going)).ok_or_else(|| invalid(StairCreate::NAME, "/risers"))?;
        let arrival = *l.nosing_points.last().unwrap_or(&s.origin);
        let r2 = rise_at(arrival);
        if (r2 - rise).abs() < 1e-6 || r2 <= 0.0 {
            let mut w = Vec::new();
            if out {
                w.push(RuleWarning {
                    code: "stair_blondel_out_of_range".into(),
                    rule_id: rule(p, "blondel")?.rule.id.clone(),
                });
            }
            for x in warnings {
                push_unique(&mut w, Some(x));
            }
            return Ok(Computed {
                rise,
                risers,
                riser_height: rise / f64::from(risers),
                going,
                layout: l,
                warnings: w,
            });
        }
        rise = r2;
        warnings.clear();
    }
    let (risers, going, out) = choose(p, s, rise, &mut warnings)?;
    let l = layout(&spec(s, risers, going)).ok_or_else(|| invalid(StairCreate::NAME, "/risers"))?;
    if out {
        warnings.insert(
            0,
            RuleWarning {
                code: "stair_blondel_out_of_range".into(),
                rule_id: rule(p, "blondel")?.rule.id.clone(),
            },
        );
    }
    Ok(Computed {
        rise,
        risers,
        riser_height: rise / f64::from(risers),
        going,
        layout: l,
        warnings,
    })
}

/// Nombre de hauteurs, giron, et `true` si la loi de Blondel ne peut pas être tenue dans la
/// place donnée (REQ-03, REQ-05, REQ-12).
fn choose(
    p: &Project,
    s: &Stair,
    rise: f64,
    warnings: &mut Vec<RuleWarning>,
) -> Result<(u32, f64, bool), CommandError> {
    // Hauteur de marche maximale : bornes de la recherche du nombre de marches.
    let mut max_riser = f64::INFINITY;
    let target = match s.risers {
        Some(r) => r.max(2),
        None => {
            let r = rule(p, "riser_height")?;
            push_unique(warnings, r.warning());
            max_riser = r.number("max_height").unwrap_or(f64::INFINITY);
            ((rise / number(&r, "target_height")?).round() as u32).max(2)
        }
    };
    if let Some(g) = s.going {
        return Ok((target, g, false));
    }
    let b = rule(p, "blondel")?;
    push_unique(warnings, b.warning());
    let (lo, hi) = (number(&b, "min_pace")?, number(&b, "max_pace")?);
    let fits = |r: u32| {
        let h = rise / f64::from(r);
        if h > max_riser + 1e-9 {
            return None;
        }
        let mid = (lo + hi) / 2.0 - 2.0 * h;
        match max_going(s, r) {
            None => (mid > 0.0).then_some(mid),
            Some(m) => (m >= lo - 2.0 * h && m > 0.0).then_some(mid.min(m)),
        }
    };
    // Au plus près du nombre visé : visé, puis ±1, ±2… (sauf nombre imposé).
    let candidates: Vec<u32> = if s.risers.is_some() {
        vec![target]
    } else {
        let mut c = vec![target];
        for d in 1..=RISER_SEARCH {
            c.push(target + d);
            if target > d + 1 {
                c.push(target - d);
            }
        }
        c
    };
    for r in candidates {
        if let Some(g) = fits(r) {
            return Ok((r, g, false));
        }
    }
    // Rien ne tient : l'escalier est créé quand même, au giron qui tient dans la place.
    let g = max_going(s, target)
        .filter(|g| *g > 0.0)
        .ok_or_else(|| invalid(StairCreate::NAME, "/max_run"))?;
    Ok((target, g, true))
}

// --- Entrées communes ------------------------------------------------------------------------

/// Strictement positif (NaN refusé).
fn positive(x: f64) -> bool {
    x > 0.0
}

fn check_dims(s: &Stair) -> Result<(), CommandError> {
    let bad = |path: &str| Err(invalid(StairCreate::NAME, path));
    if !positive(s.width) {
        return bad("/width");
    }
    if !(s.stringer >= 0.0 && 2.0 * s.stringer < s.width) {
        return bad("/stringer");
    }
    if s.going.is_some_and(|g| !positive(g)) {
        return bad("/going");
    }
    if s.risers.is_some_and(|r| r < 2) {
        return bad("/risers");
    }
    if s.max_run.is_some_and(|m| !positive(m)) {
        return bad("/max_run");
    }
    Ok(())
}

fn restore_inverse(doc: String, level: &Level) -> Inverse {
    Inverse::new(
        StairRestore::NAME,
        RestoreInput {
            doc,
            level_id: level.id,
            stairs: level.stairs.clone(),
        },
    )
}

/// Résultat commun de création et de modification.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StairOutput {
    pub stair_id: ProjectId,
    /// Hauteur à monter en mm.
    pub rise: f64,
    /// Nombre de hauteurs de marche.
    pub risers: u32,
    pub riser_height: f64,
    pub going: f64,
    /// Emprise au sol `[[x, y]…]`.
    pub footprint: Vec<[f64; 2]>,
    /// Longueur de reculement en mm.
    pub run: f64,
    /// `stair_blondel_out_of_range`, `rule_unverified`.
    pub warnings: Vec<RuleWarning>,
}

impl StairOutput {
    fn of(id: ProjectId, c: Computed) -> Self {
        Self {
            stair_id: id,
            rise: c.rise,
            risers: c.risers,
            riser_height: c.riser_height,
            going: c.going,
            footprint: c.layout.footprint,
            run: c.layout.run,
            warnings: c.warnings,
        }
    }
}

// --- stair.create ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Niveau de départ.
    pub from_level_id: ProjectId,
    /// Niveau d'arrivée.
    pub to_level_id: ProjectId,
    /// `straight`, `quarter_left`, `quarter_right` ou `half`.
    pub shape: StairShape,
    /// Milieu de la première contremarche, en mm.
    pub origin: [f64; 2],
    /// Direction de montée, en degrés.
    pub direction_deg: f64,
    /// Largeur en mm, limons compris.
    pub width: f64,
    /// Nombre de hauteurs imposé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risers: Option<u32>,
    /// Giron imposé en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub going: Option<f64>,
    /// Épaisseur des limons en mm (0 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stringer: Option<f64>,
    /// Reculement disponible en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_run: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stair_id: Option<ProjectId>,
}

pub struct StairCreate;
impl CommandInfo for StairCreate {
    type Input = CreateInput;
    type Output = StairOutput;
    const NAME: &'static str = "stair.create";
    const SUMMARY_KEY: &'static str = "stair-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "invalid_input",
        "rule_missing_for_country",
    ];
}

fn find(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.stairs.iter().position(|s| s.id == id).map(|si| (li, si)))
}

impl Mutation<Workspace> for StairCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<StairOutput>, CommandError> {
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.from_level_id)
            .ok_or_else(|| level_not_found(input.from_level_id).at("/from_level_id"))?;
        let id = input.stair_id.unwrap_or(fresh);
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/stair_id"));
        }
        let stair = Stair {
            id,
            to_level_id: input.to_level_id,
            shape: input.shape,
            origin: input.origin,
            direction_deg: input.direction_deg,
            width: input.width,
            risers: input.risers,
            going: input.going,
            stringer: input.stringer.unwrap_or(0.0),
            max_run: input.max_run,
        };
        check_dims(&stair)?;
        let c = compute(p, &p.levels[li], &stair)?;
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        level.stairs.push(stair);
        Ok(Done {
            output: StairOutput::of(id, c),
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &StairOutput) -> Value {
        let mut v = input.clone();
        v["stair_id"] = Value::String(output.stair_id.to_string());
        v
    }
}

// --- stair.update ----------------------------------------------------------------------------

/// Paramètre à rendre automatique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reset {
    Risers,
    Going,
    MaxRun,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub stair_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_level_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<StairShape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risers: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub going: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stringer: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_run: Option<f64>,
    /// Paramètres imposés à rendre automatiques : `risers`, `going`, `max_run`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reset: Vec<Reset>,
}

pub struct StairUpdate;
impl CommandInfo for StairUpdate {
    type Input = UpdateInput;
    type Output = StairOutput;
    const NAME: &'static str = "stair.update";
    const SUMMARY_KEY: &'static str = "stair-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "stair_not_found",
        "level_not_found",
        "invalid_input",
        "rule_missing_for_country",
    ];
}

impl Mutation<Workspace> for StairUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<StairOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, si) = find(p, input.stair_id).ok_or_else(|| stair_not_found(input.stair_id))?;
        let mut s = p.levels[li].stairs[si].clone();
        for r in &input.reset {
            match r {
                Reset::Risers => s.risers = None,
                Reset::Going => s.going = None,
                Reset::MaxRun => s.max_run = None,
            }
        }
        s.to_level_id = input.to_level_id.unwrap_or(s.to_level_id);
        s.shape = input.shape.unwrap_or(s.shape);
        s.origin = input.origin.unwrap_or(s.origin);
        s.direction_deg = input.direction_deg.unwrap_or(s.direction_deg);
        s.width = input.width.unwrap_or(s.width);
        s.risers = input.risers.or(s.risers);
        s.going = input.going.or(s.going);
        s.stringer = input.stringer.unwrap_or(s.stringer);
        s.max_run = input.max_run.or(s.max_run);
        check_dims(&s)?;
        let c = compute(p, &p.levels[li], &s)?;
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        level.stairs[si] = s;
        Ok(Done {
            output: StairOutput::of(input.stair_id, c),
            inverse,
        })
    }
}

// --- stair.delete ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub stair_id: ProjectId,
}

pub struct StairDelete;
impl CommandInfo for StairDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "stair.delete";
    const SUMMARY_KEY: &'static str = "stair-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "stair_not_found"];
}

impl Mutation<Workspace> for StairDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, si) = find(p, input.stair_id).ok_or_else(|| stair_not_found(input.stair_id))?;
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        level.stairs.remove(si);
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- stair.restore ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Escaliers du niveau, tels quels.
    pub stairs: Vec<Stair>,
}

pub struct StairRestore;
impl CommandInfo for StairRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "stair.restore";
    const SUMMARY_KEY: &'static str = "stair-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for StairRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let before = std::mem::replace(&mut level.stairs, input.stairs);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: input.level_id,
                    stairs: before,
                },
            ),
        })
    }
}

// --- stair.check -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("x-plancraft-check" = {"output": "checks", "each": "stair_id", "severity": "error"}))]
pub struct CheckInput {
    /// Document visé.
    pub doc: String,
    pub stair_id: ProjectId,
}

/// Résultat d'un contrôle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Fail,
    /// Pas de règle pour le pays du projet : pas de seuil inventé.
    NoRule,
}

/// Contrôle d'un escalier (REQ-08).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct StairCheck {
    /// `riser_height`, `blondel`, `headroom` ou `opening`.
    pub id: &'static str,
    /// Valeur mesurée en mm (absente pour `opening`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub status: CheckStatus,
    /// Code d'écart : `stair_riser_too_high`, `stair_blondel_out_of_range`,
    /// `stair_headroom_too_low`, `stair_no_opening`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<&'static str>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    pub stair_id: ProjectId,
    pub checks: Vec<StairCheck>,
    /// Trémie du niveau d'arrivée traversée par l'escalier (lien escalier-trémie, S04.2/REQ-10).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<ProjectId>,
    /// `rule_unverified` pour chaque règle non vérifiée utilisée.
    pub warnings: Vec<RuleWarning>,
}

pub struct StairCheckCmd;
impl CommandInfo for StairCheckCmd {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "stair.check";
    const SUMMARY_KEY: &'static str = "stair-check-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "stair_not_found",
        "level_not_found",
        "rule_missing_for_country",
    ];
}

/// Trémie du niveau `to` qui contient le point `q`.
fn opening_at(to: &Level, q: [f64; 2]) -> Option<ProjectId> {
    to.slab_openings
        .iter()
        .find(|o| contains(&vec![o.polygon.clone()], q))
        .map(|o| o.id)
}

/// Échappée minimale le long de la ligne de foulée, mesurée verticalement depuis chaque nez de
/// marche (REQ-07) : sous une trémie du niveau d'arrivée, jusqu'au plafond de ce niveau ;
/// ailleurs, jusqu'à la sous-face de son plancher.
pub fn headroom(p: &Project, from: &Level, s: &Stair, c: &Computed) -> Option<f64> {
    let to = p.levels.iter().find(|l| l.id == s.to_level_id)?;
    let bottom = finished_floor_at(from, s.origin);
    let underside = to.elevation - to.floor_thickness;
    let ceiling = to.elevation + plancraft_model::clear_height(to, &p.levels);
    c.layout
        .nosing_points
        .iter()
        .take(c.risers as usize - 1)
        .enumerate()
        .map(|(k, q)| {
            let z = bottom + (k as f64 + 1.0) * c.riser_height;
            let above = if opening_at(to, *q).is_some() {
                ceiling
            } else {
                underside
            };
            above - z
        })
        .min_by(f64::total_cmp)
}

/// Contrôles, trémie traversée, avertissements.
type Checked = (Vec<StairCheck>, Option<ProjectId>, Vec<RuleWarning>);
/// Bornes `(min, max)` d'un contrôle, lues dans la règle.
type Bounds = dyn Fn(&Resolved) -> Result<(Option<f64>, Option<f64>), CommandError>;

/// Milieu de la dernière marche, sur la ligne de foulée : point qui doit être sous une trémie.
fn arrival_point(c: &Computed) -> [f64; 2] {
    let n = c.layout.nosing_points.len();
    let (a, b) = (c.layout.nosing_points[n - 2], c.layout.nosing_points[n - 1]);
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

fn checks(p: &Project, from: &Level, s: &Stair, c: &Computed) -> Result<Checked, CommandError> {
    let mut warnings = Vec::new();
    let mut out = Vec::new();
    let mut with_rule = |name: &str,
                         id: &'static str,
                         value: Option<f64>,
                         bounds: &Bounds,
                         code: &'static str|
     -> Result<(), CommandError> {
        match rule(p, name) {
            Ok(r) => {
                push_unique(&mut warnings, r.warning());
                let (min, max) = bounds(&r)?;
                let ok = value.is_some_and(|v| {
                    min.is_none_or(|m| v >= m - 1e-6) && max.is_none_or(|m| v <= m + 1e-6)
                });
                out.push(StairCheck {
                    id,
                    value,
                    min,
                    max,
                    rule_id: Some(r.rule.id.clone()),
                    status: if ok {
                        CheckStatus::Pass
                    } else {
                        CheckStatus::Fail
                    },
                    code: (!ok).then_some(code),
                });
            }
            Err(e) if e.code == "rule_missing_for_country" || e.code == "rule_not_found" => {
                out.push(StairCheck {
                    id,
                    value,
                    min: None,
                    max: None,
                    rule_id: None,
                    status: CheckStatus::NoRule,
                    code: None,
                });
            }
            Err(e) => return Err(e),
        }
        Ok(())
    };
    with_rule(
        "riser_height",
        "riser_height",
        Some(c.riser_height),
        &|r| Ok((None, Some(number(r, "max_height")?))),
        "stair_riser_too_high",
    )?;
    with_rule(
        "blondel",
        "blondel",
        Some(2.0 * c.riser_height + c.going),
        &|r| Ok((Some(number(r, "min_pace")?), Some(number(r, "max_pace")?))),
        "stair_blondel_out_of_range",
    )?;
    with_rule(
        "headroom",
        "headroom",
        headroom(p, from, s, c),
        &|r| Ok((Some(number(r, "min_headroom")?), None)),
        "stair_headroom_too_low",
    )?;
    let to = p
        .levels
        .iter()
        .find(|l| l.id == s.to_level_id)
        .ok_or_else(|| level_not_found(s.to_level_id))?;
    let opening = opening_at(to, arrival_point(c));
    out.push(StairCheck {
        id: "opening",
        value: None,
        min: None,
        max: None,
        rule_id: None,
        status: if opening.is_some() {
            CheckStatus::Pass
        } else {
            CheckStatus::Fail
        },
        code: opening.is_none().then_some("stair_no_opening"),
    });
    Ok((out, opening, warnings))
}

impl Query<Workspace> for StairCheckCmd {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let (li, si) = find(p, input.stair_id).ok_or_else(|| stair_not_found(input.stair_id))?;
        let (from, s) = (&p.levels[li], &p.levels[li].stairs[si]);
        let c = compute(p, from, s)?;
        let (checks, opening_id, warnings) = checks(p, from, s, &c)?;
        Ok(CheckOutput {
            stair_id: s.id,
            checks,
            opening_id,
            warnings,
        })
    }
}

// --- stair.list ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Niveau de départ ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedStair {
    pub stair_id: ProjectId,
    pub from_level_id: ProjectId,
    /// Paramètres enregistrés.
    pub stair: Stair,
    /// Calcul : absent si l'escalier ne peut plus être calculé (niveau d'arrivée supprimé…).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub computed: Option<StairOutput>,
    /// Code d'erreur du calcul impossible.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub stairs: Vec<ListedStair>,
}

pub struct StairList;
impl CommandInfo for StairList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "stair.list";
    const SUMMARY_KEY: &'static str = "stair-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for StairList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut stairs = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            for s in &l.stairs {
                let c = compute(p, l, s);
                stairs.push(ListedStair {
                    stair_id: s.id,
                    from_level_id: l.id,
                    stair: s.clone(),
                    error: c.as_ref().err().map(|e| e.code.to_string()),
                    computed: c.ok().map(|c| StairOutput::of(s.id, c)),
                });
            }
        }
        Ok(ListOutput { stairs })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(StairCreate)?;
    reg.register_mutation(StairUpdate)?;
    reg.register_mutation(StairDelete)?;
    reg.register_mutation(StairRestore)?;
    reg.register_query(StairCheckCmd)?;
    reg.register_query(StairList)?;
    // Garde-corps (S03.8) : enregistrés ici pour suivre les escaliers qui les portent.
    crate::railing::register(reg)
}
