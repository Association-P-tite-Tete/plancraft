//! `roof.check` : baies plus hautes que leur mur, lucarnes pendantes sans mur.
//!
//! Une lucarne pendante (S15.6) prolonge le mur de façade jusqu'à elle, et une baie posée dans ce
//! prolongement dépasse le mur. Supprimer la lucarne, la rétrécir, la reposer sur le toit ou retirer
//! la toiture laisse cette baie au-dessus du mur : elle n'a pas été créée par la lucarne, elle n'est
//! donc pas supprimée, mais signalée. Le mur est pris comme il est dessiné, pignon et toiture suivie
//! compris. De même, une lucarne pendante dont la façade a reculé ou tourné reste dessinée sans mur
//! sous elle.

use plancraft_geom::roof::{hanging, level_roofs, RoofGeometry};
use plancraft_model::{DormerPlacement, Level, Project, ProjectId, Roof};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::Example;
use crate::project::Workspace;
use crate::wall::level_not_found;
use crate::{CommandError, CommandInfo, Query, Registry};

/// Dépassement toléré, en mm : l'arrondi d'une hauteur saisie.
const TOLERANCE: f64 = 1.0;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("x-plancraft-check" = {"output": "issues", "severity": "warning"}))]
pub struct CheckInput {
    /// Document visé.
    pub doc: String,
    /// Seulement ce niveau.
    #[serde(default)]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    /// Baie plus haute que son mur, prolongements compris : pignon, toiture suivie, lucarne pendante.
    OpeningAboveWall,
    /// Lucarne pendante sans mur de façade sous elle.
    DormerWallMissing,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Issue {
    pub kind: IssueKind,
    /// Dépassement de la baie au-dessus du mur, en mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    /// La baie, ou la toiture qui porte la lucarne.
    pub object_ids: Vec<ProjectId>,
    /// Lucarne en cause.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dormer_id: Option<ProjectId>,
    pub level_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    pub issues: Vec<Issue>,
}

/// Lucarnes pendantes dessinées de la toiture `r` qui n'ont plus de mur de façade.
pub(crate) fn without_wall(
    p: &Project,
    level: &Level,
    g: &RoofGeometry,
    r: &Roof,
) -> Vec<ProjectId> {
    r.dormers
        .iter()
        .filter(|d| d.placement == DormerPlacement::Hanging)
        .filter(|d| g.dormers.iter().any(|x| x.id == d.id))
        .filter(|d| {
            let k = d.plane as usize;
            let pan = g.pan(k).zip(g.outline.get(k));
            pan.is_some_and(|(pan, e)| hanging(p, level, d, pan, e).is_none())
        })
        .map(|d| d.id)
        .collect()
}

/// Baies d'un niveau plus hautes que leur mur, et leur dépassement en mm.
fn above_wall(p: &Project, level: &Level) -> Vec<(ProjectId, f64)> {
    let tall = |h: f64, top: f64| top - h > TOLERANCE;
    let mut roofs = None;
    let mut out = Vec::new();
    for w in &level.walls {
        for o in &w.openings {
            let top = crate::opening::occupied_top(o);
            if !tall(w.height, top) {
                continue;
            }
            let roofs = roofs.get_or_insert_with(|| level_roofs(p, level));
            let h = crate::wall_roof::drawn_height(p, level, w, roofs, o.span());
            if tall(h, top) {
                out.push((o.id, (top - h).round()));
            }
        }
    }
    out
}

/// Nombre de baies du projet plus hautes que leur mur.
pub fn count_above_wall(p: &Project) -> usize {
    p.levels.iter().map(|l| above_wall(p, l).len()).sum()
}

fn issues(p: &Project, level: &Level) -> Vec<Issue> {
    let openings = above_wall(p, level).into_iter().map(|(id, over)| Issue {
        kind: IssueKind::OpeningAboveWall,
        value: Some(over),
        object_ids: vec![id],
        dormer_id: None,
        level_id: level.id,
    });
    let roofs = level_roofs(p, level);
    let dormers = roofs.iter().flat_map(|g| {
        let r = level.roofs.iter().find(|r| r.id == g.roof_id);
        let ids = r.map_or_else(Vec::new, |r| without_wall(p, level, g, r));
        ids.into_iter().map(|id| Issue {
            kind: IssueKind::DormerWallMissing,
            value: None,
            object_ids: vec![g.roof_id],
            dormer_id: Some(id),
            level_id: level.id,
        })
    });
    openings.chain(dormers).collect()
}

pub struct RoofCheck;
impl CommandInfo for RoofCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "roof.check";
    const SUMMARY_KEY: &'static str = "roof-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"issues": []}"#,
    }];
}

impl Query<Workspace> for RoofCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let levels = p.levels.iter();
        let issues = levels
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
            .flat_map(|l| issues(p, l))
            .collect();
        Ok(CheckOutput { issues })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(RoofCheck)
}
