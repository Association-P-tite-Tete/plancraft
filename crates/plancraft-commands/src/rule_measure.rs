//! Mesures de `rules.check` qui demandent un calcul sur le projet : escaliers, garde-corps,
//! fenêtres d'étage donnant sur le vide, et règle de décence (`decency.check`).
//!
//! Les limites viennent des règles du référentiel : aucune valeur réglementaire ici (INV-7). Les
//! objets démolis ne sont pas contrôlés (état projeté).

use plancraft_geom::ceiling::contains;
use plancraft_geom::{Point, WallFrame};
use plancraft_model::{
    Level, LevelKind, LotKind, Opening, Project, ProjectId, RailingKind, ViewPhase, Wall,
};
use plancraft_rules::{
    Check, EvaluatedRule, Finding, ObjectKind, Referential, RuleWarning, RulesReport, Scope,
    Severity,
};
use serde_json::json;

use crate::surface::ReportPhase;
use crate::{decency, CommandError, CommandInfo};

type Measures = Vec<(ProjectId, f64)>;

/// Contrôle du projet par les règles de sa juridiction, à sa date de référence.
pub(crate) fn check(
    p: &Project,
    refs: &Referential,
    domains: Option<&[String]>,
) -> Result<RulesReport, CommandError> {
    let shown = crate::phase::visible_project(p, Some(ViewPhase::Project));
    let v: &Project = &shown;
    let mut report =
        plancraft_rules::check_with(refs, v, domains, p.reference_date(), &|c| measure(v, c));
    main_room(p, refs, &mut report)?;
    report.warn_if_nothing_evaluated();
    Ok(report)
}

fn above_ground(l: &Level) -> bool {
    matches!(l.kind, LevelKind::Storey | LevelKind::Attic)
}

fn measure(p: &Project, c: &Check) -> Option<Measures> {
    let levels = || {
        p.levels
            .iter()
            .filter(|l| c.scope != Some(Scope::UpperFloors) || above_ground(l))
    };
    match c.object {
        ObjectKind::Stair => Some(levels().flat_map(|l| stairs(p, l, &c.property)).collect()),
        ObjectKind::Railing => Some(
            levels()
                .flat_map(|l| &l.railings)
                // Une rampe d'escalier suit la volée : la règle vise les bords de plancher.
                .filter(|r| r.kind == RailingKind::Guard && r.host_id.is_none())
                .filter_map(|r| (c.property == "height").then_some((r.id, r.height)))
                .collect(),
        ),
        ObjectKind::Window if c.scope.is_some() && c.property == "sill" => Some(
            levels()
                .flat_map(|l| {
                    l.walls.iter().flat_map(move |w| {
                        w.openings
                            .iter()
                            .filter(move |o| o.kind.is_window() && over_void(p, l, w, o))
                            .map(|o| (o.id, o.sill))
                    })
                })
                .collect(),
        ),
        _ => None,
    }
}

/// Escaliers de logement d'un niveau : dans un projet divisé en lots, ceux des autres lots et des
/// parties communes sont écartés.
fn stairs(p: &Project, level: &Level, property: &str) -> Measures {
    let private = |at: Point| {
        p.lots.is_empty()
            || level
                .rooms
                .iter()
                .find(|r| contains(&r.polygon, at))
                .is_none_or(|r| {
                    p.lots
                        .iter()
                        .any(|l| Some(l.id) == r.lot_id && l.kind == LotKind::Dwelling)
                })
    };
    level
        .stairs
        .iter()
        .filter(|s| private(s.origin))
        .filter_map(|s| {
            let value = match property {
                "width" => s.width,
                "clear_width" => s.width - 2.0 * s.stringer,
                "riser_height" => crate::stair::compute(p, level, s).ok()?.riser_height,
                "going" => crate::stair::compute(p, level, s).ok()?.going,
                _ => return None,
            };
            Some((s.id, value))
        })
        .collect()
}

/// La fenêtre donne sur le vide : ni sur une autre pièce, ni sur un garde-corps placé devant elle
/// (balcon, terrasse, ou protection de la fenêtre elle-même).
fn over_void(p: &Project, level: &Level, w: &Wall, o: &Opening) -> bool {
    let f = WallFrame::of(w, &p.wall_types);
    let at = o.offset + o.width / 2.0;
    let inside = |q: Point| level.rooms.iter().any(|r| contains(&r.polygon, q));
    // Points juste devant chaque face.
    let (low, high) = (inside(f.at(at, f.lo - 1.0)), inside(f.at(at, f.hi + 1.0)));
    if low && high {
        return false;
    }
    // Vers l'extérieur depuis la face intérieure ; mur sans pièce autour : des deux côtés.
    let toward_high = [f.at(at, f.lo - 1.0), f.n];
    let toward_low = [f.at(at, f.hi + 1.0), [-f.n[0], -f.n[1]]];
    let rays = match (low, high) {
        (true, _) => vec![toward_high],
        (_, true) => vec![toward_low],
        _ => vec![toward_high, toward_low],
    };
    !rays.iter().any(|&[from, dir]| {
        let hit = |a: Point, b: Point| ray(from, dir, a, b);
        let guard = level
            .railings
            .iter()
            .filter(|r| r.kind == RailingKind::Guard)
            .flat_map(|r| r.points.windows(2))
            .filter_map(|s| hit(s[0], s[1]))
            .fold(f64::INFINITY, f64::min);
        // Un garde-corps derrière un autre mur ne protège pas cette fenêtre.
        let wall = level
            .walls
            .iter()
            .filter(|x| x.id != w.id)
            .filter_map(|x| hit(x.start, x.end))
            .fold(f64::INFINITY, f64::min);
        guard.is_finite() && guard <= wall
    })
}

/// Distance de `from` au segment `[a, b]` dans la direction unitaire `dir`.
fn ray(from: Point, dir: Point, a: Point, b: Point) -> Option<f64> {
    let e = [b[0] - a[0], b[1] - a[1]];
    let det = dir[1] * e[0] - dir[0] * e[1];
    if det.abs() < 1e-9 {
        return None;
    }
    let d = [a[0] - from[0], a[1] - from[1]];
    let t = (d[1] * e[0] - d[0] * e[1]) / det;
    let s = (dir[0] * d[1] - dir[1] * d[0]) / det;
    (t >= 0.0 && (0.0..=1.0).contains(&s)).then_some(t)
}

/// Règle de décence : surface et hauteur, ou volume, sur une même pièce. `decency.check` la mesure ;
/// un logement sans pièce mesurable n'est pas compté.
fn main_room(
    p: &Project,
    refs: &Referential,
    report: &mut RulesReport,
) -> Result<(), CommandError> {
    let Some(at) = report
        .not_evaluated
        .iter()
        .position(|r| r.checked_by.as_deref() == Some(decency::DecencyCheck::NAME))
    else {
        return Ok(());
    };
    let rule = report.not_evaluated.remove(at);
    let out = decency::check_with(p, refs, None, ReportPhase::Projected)?;
    let objects = out.dwellings.iter().filter(|d| !d.rooms.is_empty()).count();
    // La règle la plus précise de la chaîne de packs est citée la première.
    let jurisdiction = out
        .sources
        .first()
        .map_or_else(|| p.country.clone(), |s| s.jurisdiction.clone());
    for room in out
        .dwellings
        .iter()
        .filter(|d| !d.ok)
        .filter_map(|d| d.rooms.first())
    {
        // Plus grande pièce principale : premier critère manqué, la surface puis la hauteur.
        let Some(c) = room.criteria.iter().find(|c| !c.ok) else {
            continue;
        };
        report.findings.push(Finding {
            rule_id: rule.rule_id.clone(),
            jurisdiction: jurisdiction.clone(),
            severity: Severity::Error,
            message_key: "finding-below-min".into(),
            object_ids: vec![room.room_id],
            values: json!({
                "property": format!("main_room_{}", c.key),
                "value": c.measured, "limit": c.threshold, "unit": c.unit,
            }),
        });
    }
    if objects > 0 {
        for w in out
            .warnings
            .into_iter()
            .filter(|w| w.code == "rule_unverified")
        {
            let w = RuleWarning {
                code: w.code,
                rule_id: w.rule_id.unwrap_or_default(),
            };
            if !report.warnings.contains(&w) {
                report.warnings.push(w);
            }
        }
    }
    report.evaluated.push(EvaluatedRule {
        rule_id: rule.rule_id,
        status: rule.status,
        objects,
    });
    report.evaluated.sort_by(|a, b| a.rule_id.cmp(&b.rule_id));
    Ok(())
}
