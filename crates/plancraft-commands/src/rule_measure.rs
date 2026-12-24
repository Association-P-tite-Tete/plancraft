//! Mesures de `rules.check` qui demandent un calcul sur le projet : escaliers, garde-corps,
//! fenêtres d'étage donnant sur le vide, et règle de décence (`decency.check`).
//!
//! Les limites viennent des règles du référentiel : aucune valeur réglementaire ici (INV-7). Les
//! objets démolis ne sont pas contrôlés (état projeté).

use plancraft_geom::ceiling::contains;
use plancraft_geom::{Point, WallFrame};
use plancraft_model::{
    Level, LevelKind, LotKind, Opening, Project, ProjectId, Railing, RailingKind, ViewPhase, Wall,
};
use plancraft_rules::{
    Check, EvaluatedRule, Finding, ObjectKind, Referential, Resolved, RuleWarning, RulesReport,
    Scope, Severity, TOLERANCE,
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
    let mut report = plancraft_rules::check_with(refs, v, domains, p.reference_date(), &|r, c| {
        measure(v, r, c)
    });
    main_room(p, refs, &mut report)?;
    report.warn_if_nothing_evaluated();
    Ok(report)
}

fn above_ground(l: &Level) -> bool {
    matches!(l.kind, LevelKind::Storey | LevelKind::Attic)
}

fn measure(p: &Project, rule: &Resolved<'_>, c: &Check) -> Option<Measures> {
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
        ObjectKind::Window if c.scope.is_some() && c.property == "sill" => {
            // Hauteur de la protection attendue, lue dans la règle ; absente : toute hauteur.
            let min_height = rule.number("min_height").unwrap_or(0.0);
            Some(
                levels()
                    .flat_map(|l| {
                        l.walls.iter().flat_map(move |w| {
                            w.openings
                                .iter()
                                .filter(move |o| {
                                    o.kind.is_window() && over_void(p, l, w, o, min_height)
                                })
                                .map(|o| (o.id, o.sill))
                        })
                    })
                    .collect(),
            )
        }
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

/// Écart admis entre une fenêtre, un plancher et un garde-corps dessinés au même endroit, en mm.
/// Tolérance de lecture du plan, pas une limite réglementaire.
const DRAWN_GAP: f64 = 200.0;

/// La fenêtre donne sur le vide sans protection. Elle est protégée si, sur toute sa largeur, un
/// garde-corps d'au moins `min_height` (la règle) se trouve à la fenêtre même, ou au bord d'un
/// plancher continu devant elle (balcon, terrasse). Un garde-corps en face, au-delà du vide, trop
/// bas ou trop court ne la protège pas. Une fenêtre entre deux pièces ne donne pas sur le vide.
fn over_void(p: &Project, level: &Level, w: &Wall, o: &Opening, min_height: f64) -> bool {
    let f = WallFrame::of(w, &p.wall_types);
    let middle = o.offset + o.width / 2.0;
    let inside = |q: Point| level.rooms.iter().any(|r| contains(&r.polygon, q));
    // Points juste devant chaque face.
    let low = inside(f.at(middle, f.lo - 1.0));
    let high = inside(f.at(middle, f.hi + 1.0));
    if low && high {
        return false;
    }
    let guards: Vec<&Railing> = level
        .railings
        .iter()
        .filter(|r| r.kind == RailingKind::Guard && r.height + TOLERANCE >= min_height)
        .collect();
    let thickness = f.hi - f.lo;
    // Tous les 100 mm au plus, bords compris.
    let steps = (o.width / 100.0).ceil().max(1.0) as usize;
    let covered = |outward_high: bool, balcony: bool| {
        (0..=steps).all(|i| {
            let at = o.offset + 1.0 + (o.width - 2.0).max(0.0) * i as f64 / steps as f64;
            let (face, dir) = if outward_high {
                (f.lo, f.n)
            } else {
                (f.hi, [-f.n[0], -f.n[1]])
            };
            protected(level, w, &guards, f.at(at, face), dir, thickness, balcony)
        })
    };
    match (low, high) {
        (true, _) => !covered(true, true),
        (_, true) => !covered(false, true),
        // Mur sans pièce autour : le côté extérieur est inconnu, seule compte la fenêtre même.
        _ => !covered(true, false) && !covered(false, false),
    }
}

/// Depuis la face intérieure `from`, vers l'extérieur `dir` : un garde-corps protège ce point.
fn protected(
    level: &Level,
    w: &Wall,
    guards: &[&Railing],
    from: Point,
    dir: Point,
    thickness: f64,
    balcony: bool,
) -> bool {
    let Some(guard) = guards
        .iter()
        .flat_map(|r| r.points.windows(2))
        .filter_map(|s| ray(from, dir, s[0], s[1]))
        .min_by(f64::total_cmp)
    else {
        return false;
    };
    if guard <= thickness + DRAWN_GAP {
        return true;
    }
    // Un garde-corps derrière un autre mur ne protège pas cette fenêtre.
    let behind_wall = level
        .walls
        .iter()
        .filter(|x| x.id != w.id)
        .filter_map(|x| ray(from, dir, x.start, x.end))
        .any(|t| t < guard);
    balcony && !behind_wall && open_gap(level, from, dir, thickness, guard) <= DRAWN_GAP
}

/// Longueur sans plancher entre les distances `start` et `end` d'un rayon, en mm.
fn open_gap(level: &Level, from: Point, dir: Point, start: f64, end: f64) -> f64 {
    let rings = level
        .slabs
        .iter()
        .flat_map(|s| &s.polygon)
        .chain(level.slab_openings.iter().map(|h| &h.polygon));
    let mut cuts: Vec<f64> = rings
        .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
        .filter_map(|(a, b)| ray(from, dir, a, b))
        .filter(|t| (start..end).contains(t))
        .chain([start, end])
        .collect();
    cuts.sort_by(f64::total_cmp);
    let floor = |t: f64| {
        let q = [from[0] + dir[0] * t, from[1] + dir[1] * t];
        level.slabs.iter().any(|s| contains(&s.polygon, q))
            && !level
                .slab_openings
                .iter()
                .any(|h| contains(&vec![h.polygon.clone()], q))
    };
    cuts.windows(2)
        .filter(|c| !floor((c[0] + c[1]) / 2.0))
        .map(|c| c[1] - c[0])
        .sum()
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
