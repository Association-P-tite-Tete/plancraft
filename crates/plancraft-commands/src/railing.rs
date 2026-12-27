//! Garde-corps, rampes et clôtures paramétriques (S03.8) : `railing.create`, `.update`,
//! `.delete`, `.restore`, `.list`, `.check`.
//!
//! Un garde-corps suit un tracé : poteaux aux sommets (et à entraxe maximal si demandé), main
//! courante en tête, remplissage par barreaux, lisses ou panneau. Attaché à un escalier, il suit
//! la pente de la volée (REQ-05). `railing.check` compare hauteur et vides aux règles du
//! référentiel (`<pays>.safety.guardrail_height`, `<pays>.construction.guardrail_gaps`) :
//! aucune valeur réglementaire dans le code (INV-7). Les clôtures ne sont pas contrôlées.

use plancraft_geom::railing as geom;
use plancraft_model::{InfillKind, Level, Project, ProjectId, Railing, RailingInfill, RailingKind};
use plancraft_rules::{CheckReport, Finding, Resolved, RuleWarning, Severity};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Catégorie de métré des garde-corps (ml) ; leurs poteaux sont comptés en unités.
pub const CATEGORY: &str = "railing";
/// Section d'un barreau ou d'une lisse par défaut, en mm (dimension de produit).
pub const DEFAULT_BAR: f64 = 20.0;

fn railing_not_found(id: ProjectId) -> CommandError {
    CommandError::new("railing_not_found")
        .param("railing_id", id.to_string())
        .at("/railing_id")
}

fn find(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.railings.iter().position(|r| r.id == id).map(|k| (li, k)))
}

/// Contrôle d'un garde-corps : tracé (REQ-01), remplissage (REQ-03, REQ-04), escalier porteur.
fn validate(command: &str, level: &Level, r: &Railing) -> Result<(), CommandError> {
    let bad_path = || CommandError::new("invalid_path").at("/points");
    if r.points.len() < 2 || r.points.iter().flatten().any(|v| !v.is_finite()) {
        return Err(bad_path());
    }
    if r.points
        .windows(2)
        .any(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) < 1.0)
    {
        return Err(bad_path());
    }
    if !(r.height.is_finite() && r.height > 0.0) {
        return Err(invalid(command, "/height"));
    }
    let i = &r.infill;
    if i.spacing.is_some() && i.count.is_some() {
        return Err(CommandError::new("conflicting_infill").at("/infill"));
    }
    if i.spacing.is_some_and(|s| !(s.is_finite() && s > 0.0)) {
        return Err(invalid(command, "/infill/spacing"));
    }
    if i.count == Some(0) {
        return Err(invalid(command, "/infill/count"));
    }
    if i.bar.is_some_and(|b| !(b.is_finite() && b > 0.0)) {
        return Err(invalid(command, "/infill/bar"));
    }
    if r.post_spacing.is_some_and(|s| !(s.is_finite() && s > 0.0)) {
        return Err(invalid(command, "/post_spacing"));
    }
    if let Some(h) = r.host_id {
        if !level.stairs.iter().any(|s| s.id == h) {
            return Err(CommandError::new("stair_not_found")
                .param("stair_id", h.to_string())
                .at("/host_id"));
        }
    }
    Ok(())
}

/// Garde-corps calculé : poteaux, barreaux, main courante.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Layout {
    /// Longueur développée en mm.
    pub length: f64,
    /// Poteaux `[x, y]` en mm.
    pub posts: Vec<[f64; 2]>,
    /// Barreaux `[x, y]` (remplissage par barreaux), ou hauteurs des lisses au-dessus du pied
    /// (remplissage par lisses, `[0, z]`).
    pub infill: Vec<[f64; 2]>,
    /// Entraxe le plus grand du remplissage en mm ; absent pour un panneau.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// Vide le plus grand entre éléments du remplissage (entraxe moins section) en mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap: Option<f64>,
    /// Pied du garde-corps à chaque point du tracé `[x, y, z]` (z absolu, en mm).
    pub base: Vec<[f64; 3]>,
    /// Dessus de la main courante à chaque point du tracé `[x, y, z]`.
    pub handrail: Vec<[f64; 3]>,
}

/// Altitude du pied à chaque point : sol fini, ou pente de la volée de l'escalier porteur.
fn base_z(p: &Project, level: &Level, r: &Railing) -> Vec<f64> {
    let floor = |q: [f64; 2]| crate::stair::finished_floor_at(level, q);
    let Some(stair) = r
        .host_id
        .and_then(|h| level.stairs.iter().find(|s| s.id == h))
    else {
        return r.points.iter().map(|&q| floor(q)).collect();
    };
    let Ok(c) = crate::stair::compute(p, level, stair) else {
        return r.points.iter().map(|&q| floor(q)).collect();
    };
    let bottom = floor(stair.origin);
    let line = &c.layout.walking_line;
    let total = geom::length(line).max(1.0);
    r.points
        .iter()
        .map(|&q| bottom + c.rise * (along(line, q) / total).clamp(0.0, 1.0))
        .collect()
}

/// Abscisse de la projection de `q` sur la polyligne `line`.
fn along(line: &[[f64; 2]], q: [f64; 2]) -> f64 {
    let (mut best, mut best_d, mut at) = (0.0, f64::INFINITY, 0.0);
    for w in line.windows(2) {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let l2 = d[0] * d[0] + d[1] * d[1];
        let l = l2.sqrt();
        if l2 > 0.0 {
            let t = (((q[0] - w[0][0]) * d[0] + (q[1] - w[0][1]) * d[1]) / l2).clamp(0.0, 1.0);
            let f = [w[0][0] + t * d[0], w[0][1] + t * d[1]];
            let dist = (q[0] - f[0]).hypot(q[1] - f[1]);
            if dist < best_d {
                (best, best_d) = (at + t * l, dist);
            }
        }
        at += l;
    }
    best
}

/// Répartition d'un garde-corps (REQ-02 à REQ-05).
pub fn layout(p: &Project, level: &Level, r: &Railing) -> Layout {
    let length = geom::length(&r.points);
    let post_s = geom::posts(&r.points, r.post_spacing);
    let posts = post_s
        .iter()
        .map(|&s| geom::point_at(&r.points, s))
        .collect();
    let bar = r.infill.bar.unwrap_or(DEFAULT_BAR);
    let (infill, spacing) = match r.infill.kind {
        InfillKind::Balusters => {
            let (xs, step) = geom::balusters(&r.points, &post_s, r.infill.spacing, r.infill.count);
            let pts = xs.iter().map(|&s| geom::point_at(&r.points, s)).collect();
            (pts, Some(step))
        }
        InfillKind::Rails => {
            let (zs, step) = geom::spread(r.height, r.infill.spacing, r.infill.count);
            (zs.iter().map(|&z| [0.0, z]).collect(), Some(step))
        }
        InfillKind::Panel => (Vec::new(), None),
    };
    let zs = base_z(p, level, r);
    let base: Vec<[f64; 3]> = r
        .points
        .iter()
        .zip(&zs)
        .map(|(q, &z)| [q[0], q[1], z])
        .collect();
    let handrail = base.iter().map(|b| [b[0], b[1], b[2] + r.height]).collect();
    Layout {
        length,
        posts,
        infill,
        spacing,
        gap: spacing.map(|s| (s - bar).max(0.0)),
        base,
        handrail,
    }
}

/// Contrôle d'un garde-corps contre le référentiel (REQ-06) ; rien pour une clôture (REQ-07).
fn check_one(ws: &Workspace, p: &Project, level: &Level, r: &Railing, report: &mut CheckReport) {
    if r.kind == RailingKind::Fence {
        return;
    }
    let date = p.reference_date();
    let refs = ws.referential();
    let mut finding = |res: &Resolved<'_>, property: &str, value: f64, limit: f64, key: &str| {
        report.findings.push(Finding {
            rule_id: res.rule.id.clone(),
            jurisdiction: res.jurisdiction.to_owned(),
            severity: Severity::Error,
            message_key: key.to_owned(),
            object_ids: vec![r.id],
            values: json!({"property": property, "value": value, "limit": limit, "unit": "mm"}),
        });
    };
    let mut used: Vec<RuleWarning> = Vec::new();
    if r.kind == RailingKind::Guard {
        if let Ok(res) = refs.find(&p.locale.jurisdiction, "safety", "guardrail_height", date) {
            if let Some(min) = res.number("min_height") {
                used.extend(res.warning());
                if r.height < min - 1e-9 {
                    finding(&res, "height", r.height, min, "finding-below-min");
                }
            }
        }
    }
    let l = layout(p, level, r);
    if let (Some(gap), Ok(res)) = (
        l.gap,
        refs.find(
            &p.locale.jurisdiction,
            "construction",
            "guardrail_gaps",
            date,
        ),
    ) {
        // Lisses : écart limité en zone basse quand la règle le prévoit (risque d'escalade),
        // sinon le petit gabarit ; barreaux : petit gabarit (ils traversent la zone basse).
        let (param, property) = match r.infill.kind {
            InfillKind::Rails if res.number("low_zone_rail_gap").is_some() => {
                ("low_zone_rail_gap", "rail_gap")
            }
            InfillKind::Rails => ("small_gap", "rail_gap"),
            _ => ("small_gap", "gap"),
        };
        if let Some(max) = res.number(param) {
            used.extend(res.warning());
            if gap > max + 1e-9 {
                finding(&res, property, gap, max, "finding-above-max");
            }
        }
    }
    for w in used {
        if !report.warnings.contains(&w) {
            report.warnings.push(w);
        }
    }
}

// --- railing.create --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Tracé `[[x, y]…]` en mm, au moins deux points.
    pub points: Vec<[f64; 2]>,
    pub kind: RailingKind,
    /// Hauteur en mm.
    pub height_mm: f64,
    pub infill: RailingInfill,
    /// Entraxe maximal des poteaux en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_spacing_mm: Option<f64>,
    /// Escalier porteur (même niveau).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_id: Option<ProjectId>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub railing_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RailingOutput {
    pub railing_id: ProjectId,
    pub layout: Layout,
}

pub struct RailingCreate;
impl CommandInfo for RailingCreate {
    type Input = CreateInput;
    type Output = RailingOutput;
    const NAME: &'static str = "railing.create";
    const SUMMARY_KEY: &'static str = "railing-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "stair_not_found",
        "invalid_path",
        "conflicting_infill",
        "invalid_input",
    ];
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "points": [[0, 0], [3000, 0]], "kind": "guard", "height_mm": 1000, "infill": {"type": "balusters", "count": 2}}"#,
        output: r#"{"layout": {"base": [[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]], "gap": 980.0, "handrail": [[0.0, 0.0, 1000.0], [3000.0, 0.0, 1000.0]], "infill": [[1000.0, 0.0], [2000.0, 0.0]], "length": 3000.0, "posts": [[0.0, 0.0], [3000.0, 0.0]], "spacing": 1000.0}, "railing_id": "01a24f84-4c00-7000-8000-000000000003"}"#,
    }];
}

impl Mutation<Workspace> for RailingCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<RailingOutput>, CommandError> {
        let id = match input.railing_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/railing_id"));
        }
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let r = Railing {
            id,
            points: input.points,
            kind: input.kind,
            height: input.height_mm,
            infill: input.infill,
            post_spacing: input.post_spacing_mm,
            host_id: input.host_id,
        };
        validate(Self::NAME, &p.levels[li], &r)?;
        let layout = layout(p, &p.levels[li], &r);
        p.levels[li].railings.push(r);
        Ok(Done {
            output: RailingOutput {
                railing_id: id,
                layout,
            },
            inverse: Inverse::new(
                RailingDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    railing_id: id,
                },
            ),
        })
    }

    fn recorded_input(&self, input: &Value, output: &RailingOutput) -> Value {
        let mut v = input.clone();
        v["railing_id"] = serde_json::to_value(output.railing_id).expect("identifiant");
        v
    }
}

// --- railing.update --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub railing_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<RailingKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infill: Option<RailingInfill>,
    /// Entraxe maximal des poteaux ; `null` : poteaux aux sommets seulement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_spacing_mm: Option<Option<f64>>,
    /// Escalier porteur ; `null` : détaché.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_id: Option<Option<ProjectId>>,
}

pub struct RailingUpdate;
impl CommandInfo for RailingUpdate {
    type Input = UpdateInput;
    type Output = RailingOutput;
    const NAME: &'static str = "railing.update";
    const SUMMARY_KEY: &'static str = "railing-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "railing_not_found",
        "stair_not_found",
        "invalid_path",
        "conflicting_infill",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for RailingUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<RailingOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, k) =
            find(p, input.railing_id).ok_or_else(|| railing_not_found(input.railing_id))?;
        let before = p.levels[li].railings[k].clone();
        let mut r = before.clone();
        if let Some(v) = input.points {
            r.points = v;
        }
        r.kind = input.kind.unwrap_or(r.kind);
        r.height = input.height_mm.unwrap_or(r.height);
        if let Some(v) = input.infill {
            r.infill = v;
        }
        if let Some(v) = input.post_spacing_mm {
            r.post_spacing = v;
        }
        if let Some(v) = input.host_id {
            r.host_id = v;
        }
        validate(Self::NAME, &p.levels[li], &r)?;
        let layout = layout(p, &p.levels[li], &r);
        p.levels[li].railings[k] = r;
        Ok(Done {
            output: RailingOutput {
                railing_id: before.id,
                layout,
            },
            inverse: Inverse::new(
                RailingRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: p.levels[li].id,
                    index: Some(k),
                    railing: before,
                },
            ),
        })
    }
}

// --- railing.delete --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub railing_id: ProjectId,
}

pub struct RailingDelete;
impl CommandInfo for RailingDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "railing.delete";
    const SUMMARY_KEY: &'static str = "railing-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "railing_not_found"];
}

impl Mutation<Workspace> for RailingDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, k) =
            find(p, input.railing_id).ok_or_else(|| railing_not_found(input.railing_id))?;
        let r = p.levels[li].railings.remove(k);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                RailingRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: p.levels[li].id,
                    index: Some(k),
                    railing: r,
                },
            ),
        })
    }
}

// --- railing.restore -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// Garde-corps complet : remplace celui de même identifiant, ou est remis au rang donné.
    pub railing: Railing,
}

pub struct RailingRestore;
impl CommandInfo for RailingRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "railing.restore";
    const SUMMARY_KEY: &'static str = "railing-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "railing": {"id": "01a24f84-4c00-7000-8000-0000000000aa", "points": [[0, 0], [3000, 0]], "kind": "guard", "height": 1000, "infill": {"type": "balusters", "spacing": 110}}}"#,
        output: r#"{}"#,
    }];
}

impl Mutation<Workspace> for RailingRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let id = input.railing.id;
        let existing = find(p, id);
        if existing.is_some_and(|(l, _)| l != li) {
            return Err(invalid(Self::NAME, "/railing/id"));
        }
        let list = &mut p.levels[li].railings;
        let inverse = match existing.map(|e| e.1) {
            Some(k) => {
                let before = std::mem::replace(&mut list[k], input.railing);
                Inverse::new(
                    Self::NAME,
                    RestoreInput {
                        doc: input.doc,
                        level_id: input.level_id,
                        index: Some(k),
                        railing: before,
                    },
                )
            }
            None => {
                let at = input.index.unwrap_or(usize::MAX).min(list.len());
                list.insert(at, input.railing);
                Inverse::new(
                    RailingDelete::NAME,
                    DeleteInput {
                        doc: input.doc,
                        railing_id: id,
                    },
                )
            }
        };
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- railing.list ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedRailing {
    pub railing_id: ProjectId,
    pub level_id: ProjectId,
    pub railing: Railing,
    pub layout: Layout,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub railings: Vec<ListedRailing>,
}

pub struct RailingList;
impl CommandInfo for RailingList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "railing.list";
    const SUMMARY_KEY: &'static str = "railing-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"railings": []}"#,
    }];
}

impl Query<Workspace> for RailingList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let railings = p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
            .flat_map(|l| {
                l.railings.iter().map(move |r| ListedRailing {
                    railing_id: r.id,
                    level_id: l.id,
                    railing: r.clone(),
                    layout: layout(p, l, r),
                })
            })
            .collect();
        Ok(ListOutput { railings })
    }
}

// --- railing.check ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckInput {
    /// Document visé.
    pub doc: String,
    /// Garde-corps à contrôler ; absent : tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub railing_id: Option<ProjectId>,
}

pub struct RailingCheck;
impl CommandInfo for RailingCheck {
    type Input = CheckInput;
    type Output = CheckReport;
    const NAME: &'static str = "railing.check";
    const SUMMARY_KEY: &'static str = "railing-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "railing_not_found"];
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"findings": [], "warnings": []}"#,
    }];
}

impl Query<Workspace> for RailingCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckReport, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.railing_id {
            find(p, id).ok_or_else(|| railing_not_found(id))?;
        }
        let mut report = CheckReport::default();
        for l in &p.levels {
            for r in l
                .railings
                .iter()
                .filter(|r| input.railing_id.is_none_or(|id| id == r.id))
            {
                check_one(ws, p, l, r, &mut report);
            }
        }
        Ok(report)
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(RailingCreate)?;
    reg.register_mutation(RailingUpdate)?;
    reg.register_mutation(RailingDelete)?;
    reg.register_mutation(RailingRestore)?;
    reg.register_query(RailingList)?;
    reg.register_query(RailingCheck)
}
