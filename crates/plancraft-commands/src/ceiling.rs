//! Plafonds rampants et hauteur variable par pièce (S04.4) : `ceiling.set`, `ceiling.height_at`,
//! `ceiling.below`, `ceiling.check`.
//!
//! Un plafond a un ou plusieurs pans, chacun donné par une ligne basse, une hauteur basse et soit
//! une pente, soit une hauteur haute à une distance de la ligne basse ; il monte du côté gauche de
//! la ligne basse. En chaque point la hauteur est celle du pan le plus bas, plafonnée par
//! `max_height`. Sans plafond, une pièce a un plafond plat à la hauteur sous plafond du niveau.
//!
//! Le seuil de hauteur des surfaces (1,80 m en France) vient du référentiel de règles (INV-7) :
//! règle `<pays>.surface.habitable`, paramètre `min_height`, à la date de dernière modification
//! du projet.

use plancraft_geom::ceiling::{below, contains, height_range};
use plancraft_geom::roof::RoofGeometry;
use plancraft_model::{clear_height, Ceiling, CeilingPlane, Level, Project, ProjectId, Room};
use plancraft_rules::{Referential, RuleError, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::Example;
use crate::project::Workspace;
use crate::room::{RestoreInput, RoomRestore};
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Pente maximale d'un pan, en degrés (REQ-10).
const MAX_SLOPE_DEG: f64 = 89.0;

/// Seuil de hauteur des surfaces du pays du projet, pris dans le référentiel, et avertissements de
/// la règle (non vérifiée).
pub fn threshold(p: &Project) -> Result<(f64, String, Vec<RuleWarning>), RuleError> {
    let date = p.reference_date();
    let r = Referential::builtin().find(&p.locale.jurisdiction, "surface", "habitable", date)?;
    let t = r.number("min_height").ok_or_else(|| RuleError {
        code: RuleError::RULE_MISSING_FOR_COUNTRY,
        params: [("country".to_owned(), p.country.clone().into())].into(),
    })?;
    Ok((t, r.rule.id.clone(), r.warning().into_iter().collect()))
}

/// Pièce `id`, son niveau et la hauteur sous plafond du niveau.
fn find_room(p: &Project, id: ProjectId) -> Result<(&Level, &Room, f64), CommandError> {
    for l in &p.levels {
        if let Some(r) = l.rooms.iter().find(|r| r.id == id) {
            return Ok((l, r, clear_height(l, &p.levels)));
        }
    }
    Err(CommandError::new("room_not_found")
        .param("room_id", id.to_string())
        .at("/room_id"))
}

// --- ceiling.set -----------------------------------------------------------------------------

/// Pan saisi : pente ou hauteur haute à une distance de la ligne basse.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaneInput {
    /// Ligne basse `[[x, y], [x, y]]` en mm ; le plafond monte à sa gauche.
    pub low_line: [[f64; 2]; 2],
    /// Hauteur le long de la ligne basse, en mm.
    pub low_height: f64,
    /// Hauteur haute en mm, atteinte à `high_line_offset` de la ligne basse (REQ-02).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high_height: Option<f64>,
    /// Distance en mm entre la ligne basse et la ligne haute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high_line_offset: Option<f64>,
    /// Pente en degrés, de 0 à 89 (REQ-03).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope_deg: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Document visé.
    pub doc: String,
    pub room_id: ProjectId,
    /// Pans du plafond ; vide : plafond plat à la hauteur sous plafond du niveau.
    pub planes: Vec<PlaneInput>,
    /// Hauteur maximale en mm (partie plate, REQ-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_height: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetOutput {
    pub room_id: ProjectId,
    /// Hauteur sous plafond minimale dans la pièce, en mm.
    pub min_height: f64,
    /// Hauteur sous plafond maximale dans la pièce, en mm.
    pub max_height: f64,
}

pub struct CeilingSet;
impl CommandInfo for CeilingSet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "ceiling.set";
    const SUMMARY_KEY: &'static str = "ceiling-set-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "room_not_found", "invalid_input"];
}

fn plane(i: usize, p: &PlaneInput) -> Result<CeilingPlane, CommandError> {
    let at = |f: &str| invalid(CeilingSet::NAME, &format!("/planes/{i}/{f}"));
    let ok = |v: f64| v.is_finite() && v >= 0.0;
    let [a, b] = p.low_line;
    if (b[0] - a[0]).hypot(b[1] - a[1]) < 1e-6 {
        return Err(at("low_line"));
    }
    if !ok(p.low_height) {
        return Err(at("low_height"));
    }
    let slope = match (p.slope_deg, p.high_height, p.high_line_offset) {
        (Some(s), None, None) => s,
        (None, Some(h), Some(d)) => {
            if !ok(h) {
                return Err(at("high_height"));
            }
            if !(d.is_finite() && d > 0.0) {
                return Err(at("high_line_offset"));
            }
            ((h - p.low_height) / d).atan().to_degrees()
        }
        _ => return Err(at("slope_deg")),
    };
    if !(slope.is_finite() && (0.0..=MAX_SLOPE_DEG).contains(&slope)) {
        return Err(at(if p.slope_deg.is_some() {
            "slope_deg"
        } else {
            "high_height"
        }));
    }
    Ok(CeilingPlane {
        low_line: p.low_line,
        low_height: p.low_height,
        slope_deg: slope,
    })
}

impl Mutation<Workspace> for CeilingSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<Done<SetOutput>, CommandError> {
        let planes = input
            .planes
            .iter()
            .enumerate()
            .map(|(i, p)| plane(i, p))
            .collect::<Result<Vec<_>, _>>()?;
        if input
            .max_height
            .is_some_and(|m| !(m.is_finite() && m >= 0.0))
        {
            return Err(invalid(Self::NAME, "/max_height"));
        }
        let ceiling = (!planes.is_empty()).then_some(Ceiling {
            planes,
            max_height: input.max_height,
        });
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (level, _, flat) = find_room(p, input.room_id)?;
        let level_id = level.id;
        let inverse = Inverse::new(
            RoomRestore::NAME,
            RestoreInput {
                doc: input.doc,
                level_id,
                rooms: level.rooms.clone(),
                room_counter: level.room_counter,
            },
        );
        let level = p.levels.iter_mut().find(|l| l.id == level_id).unwrap();
        let room = level
            .rooms
            .iter_mut()
            .find(|r| r.id == input.room_id)
            .unwrap();
        room.ceiling = ceiling;
        let (min_height, max_height) = height_range(&room.polygon, room.ceiling.as_ref(), flat);
        Ok(Done {
            output: SetOutput {
                room_id: input.room_id,
                min_height,
                max_height,
            },
            inverse,
        })
    }
}

// --- ceiling.height_at -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeightAtInput {
    /// Document visé.
    pub doc: String,
    pub room_id: ProjectId,
    /// Point `[x, y]` en mm dans le repère du niveau.
    pub point: [f64; 2],
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct HeightAtOutput {
    /// Hauteur sous plafond en mm.
    pub height: f64,
}

pub struct CeilingHeightAt;
impl CommandInfo for CeilingHeightAt {
    type Input = HeightAtInput;
    type Output = HeightAtOutput;
    const NAME: &'static str = "ceiling.height_at";
    const SUMMARY_KEY: &'static str = "ceiling-height-at-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "room_not_found", "point_outside_room"];
}

impl Query<Workspace> for CeilingHeightAt {
    fn run(&self, input: HeightAtInput, ws: &Workspace) -> Result<HeightAtOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let (level, room, flat) = find_room(p, input.room_id)?;
        if !contains(&room.polygon, input.point) {
            return Err(CommandError::new("point_outside_room")
                .param("room_id", input.room_id.to_string())
                .at("/point"));
        }
        // Faux plafond qui couvre le point : sa hauteur devient la hauteur sous plafond (S04.6).
        let drop = level
            .drop_ceilings
            .iter()
            .filter(|d| {
                contains(
                    plancraft_geom::dropceiling::polygon_of(level, d),
                    input.point,
                )
            })
            .map(|d| d.height)
            .fold(f64::INFINITY, f64::min);
        Ok(HeightAtOutput {
            height: plancraft_geom::ceiling::height_at(room.ceiling.as_ref(), flat, input.point)
                .min(drop),
        })
    }
}

// --- ceiling.below ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BelowInput {
    /// Document visé.
    pub doc: String,
    pub room_id: ProjectId,
    /// Seuil en mm ; par défaut celui du référentiel (`<pays>.surface.habitable`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BelowOutput {
    pub room_id: ProjectId,
    /// Seuil retenu en mm.
    pub threshold: f64,
    /// Règle qui donne le seuil (absente si le seuil est fourni).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    /// Partie de la pièce sous le seuil : anneaux remplis pair-impair, en mm.
    pub polygon: Vec<Vec<[f64; 2]>>,
    /// Surface de cette partie en mm².
    pub area: f64,
    /// `rule_unverified` si le seuil vient d'une règle non vérifiée.
    pub warnings: Vec<RuleWarning>,
}

pub struct CeilingBelow;
impl CommandInfo for CeilingBelow {
    type Input = BelowInput;
    type Output = BelowOutput;
    const NAME: &'static str = "ceiling.below";
    const SUMMARY_KEY: &'static str = "ceiling-below-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "room_not_found",
        "rule_missing_for_country",
        "invalid_input",
    ];
}

impl Query<Workspace> for CeilingBelow {
    fn run(&self, input: BelowInput, ws: &Workspace) -> Result<BelowOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let (level, room, flat) = find_room(p, input.room_id)?;
        let (t, rule_id, warnings) = match input.threshold {
            Some(t) if t.is_finite() && t >= 0.0 => (t, None, Vec::new()),
            Some(_) => return Err(invalid(Self::NAME, "/threshold")),
            None => {
                let (t, id, w) = threshold(p).map_err(|e| {
                    let mut c = CommandError::new(e.code);
                    for (k, v) in e.params {
                        c = c.param(&k, v);
                    }
                    c.at("/threshold")
                })?;
                (t, Some(id), w)
            }
        };
        let polygon = below_with_drops(level, &room.polygon, room.ceiling.as_ref(), flat, t);
        // Anneaux extérieurs dans le sens trigonométrique, trous dans l'autre : la somme des aires
        // signées est la surface.
        let area = polygon
            .iter()
            .map(|r| plancraft_geom::signed_area(r))
            .sum::<f64>()
            .abs();
        Ok(BelowOutput {
            room_id: input.room_id,
            threshold: t,
            rule_id,
            polygon,
            area,
            warnings,
        })
    }
}

/// Partie de `region` sous le seuil `t` : plafond de la pièce, plus les faux plafonds plus bas
/// que le seuil (S04.6/REQ-02).
pub fn below_with_drops(
    level: &Level,
    region: &plancraft_geom::rooms::Region,
    ceiling: Option<&Ceiling>,
    flat: f64,
    t: f64,
) -> plancraft_geom::rooms::Region {
    use plancraft_geom::slabs::{difference, union};
    let low = below(region, ceiling, flat, t);
    let zones = plancraft_geom::dropceiling::low_zones(level, t);
    if zones.is_empty() {
        return low;
    }
    // Zone couverte ∩ pièce = pièce − (pièce − zone).
    let mut parts = vec![low];
    for z in zones {
        parts.push(difference(region, &difference(region, &z)));
    }
    union(&parts)
}

// --- ceiling.check ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("x-plancraft-check" = {"output": "issues", "severity": "warning"}))]
pub struct CheckInput {
    /// Document visé.
    pub doc: String,
    /// Seulement ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    /// Le plafond d'une pièce passe devant une de ses ouvertures.
    OpeningCut,
    /// Le plafond d'une pièce passe au-dessus du toit.
    AboveRoof,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Issue {
    pub kind: IssueKind,
    /// `opening_cut` : hauteur du haut de l'ouverture, en mm, le plafond le plus bas qui la dégage.
    /// `above_roof` : hauteur du plafond là où il dépasse le plus.
    pub value: f64,
    /// `opening_cut` : hauteur du plafond au droit de l'ouverture, en mm. `above_roof` : hauteur du
    /// dessous du toit au même endroit, le plafond plat le plus haut qui passe dessous.
    pub limit: f64,
    /// Fenêtre, porte, lucarne ou fenêtre de toit coupée ; ou toit dépassé.
    pub object_ids: Vec<ProjectId>,
    pub room_id: ProjectId,
    pub level_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    pub issues: Vec<Issue>,
}

pub struct CeilingCheck;
impl CommandInfo for CeilingCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "ceiling.check";
    const SUMMARY_KEY: &'static str = "ceiling-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"issues": []}"#,
    }];
}

impl Query<Workspace> for CeilingCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut issues = Vec::new();
        let wanted = |l: &&Level| input.level_id.is_none_or(|id| id == l.id);
        let of_level = |l| plancraft_geom::roof::level_roofs(p, l);
        let all: Vec<_> = p.levels.iter().flat_map(of_level).collect();
        for level in p.levels.iter().filter(wanted) {
            let flat = clear_height(level, &p.levels);
            let here = |g: &&RoofGeometry| g.level_id == level.id;
            let roofs: Vec<_> = all.iter().filter(here).cloned().collect();
            let cuts = plancraft_geom::ceiling_roof::cuts(p, level, flat, &roofs);
            issues.extend(cuts.into_iter().map(|c| Issue {
                kind: IssueKind::OpeningCut,
                value: (c.needed - 1e-6).ceil(),
                limit: c.ceiling.round(),
                object_ids: vec![c.object_id],
                room_id: c.room_id,
                level_id: level.id,
            }));
            let above = plancraft_geom::ceiling_roof::above_roof(level, flat, &all);
            issues.extend(above.into_iter().map(|a| Issue {
                kind: IssueKind::AboveRoof,
                value: a.ceiling.round(),
                limit: (a.roof + 1e-6).floor(),
                object_ids: vec![a.roof_id],
                room_id: a.room_id,
                level_id: level.id,
            }));
        }
        Ok(CheckOutput { issues })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(CeilingSet)?;
    reg.register_query(CeilingHeightAt)?;
    reg.register_query(CeilingBelow)?;
    reg.register_query(CeilingCheck)?;
    crate::dropceiling::register(reg)
}
