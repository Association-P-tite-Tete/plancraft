//! Pose devant les doublages : `lining.check` et `lining.refit`.
//!
//! Appareils électriques, objets, équipements de chauffage et meubles de cuisine s'adossent à la
//! face finie de leur mur, doublage compris ([`crate::elec::finished_point`]), et suivent leur mur
//! quand il change. Deux cas leur échappent : un projet enregistré quand la pose ignorait les
//! doublages, et un élément propre à une variante quand le mur change dans une autre.
//! `lining.check` les trouve dans la variante courante, `lining.refit` les repose. Rien n'est
//! corrigé à l'ouverture : l'utilisateur est averti et la correction s'annule.

use std::collections::BTreeSet;

use plancraft_model::{
    Appliance, Cabinet, ElecAnchor, Level, Project, ProjectId, WallType, Worktop,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::Warning;
use crate::project::Workspace;
use crate::room::{CommandSequence, SequenceInput};
use crate::wall::level_not_found;
use crate::{CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry};

/// Écart à la face, en mm, en deçà duquel un élément est à sa place.
const TOLERANCE: f64 = 1.0;

/// `point` est-il à la bonne distance du mur ? `want` est sa place, `up` la direction où il regarde.
fn off(point: [f64; 2], want: [f64; 2], up: [f64; 2]) -> bool {
    ((point[0] - want[0]) * up[0] + (point[1] - want[1]) * up[1]).abs() > TOLERANCE
}

/// Éléments du niveau adossés à un mur mais pas sur sa face finie.
pub fn misplaced(level: &Level, types: &[WallType]) -> BTreeSet<ProjectId> {
    let backed = |a: &ElecAnchor, point: [f64; 2], size: [f64; 2]| {
        crate::object::on_face(level, types, a, size)
            .is_some_and(|(want, r)| off(point, want, crate::object::front(r)))
    };
    let anchored =
        |a: &Option<ElecAnchor>, point, size| a.as_ref().is_some_and(|a| backed(a, point, size));
    let devices = level
        .electrical_devices
        .iter()
        .filter(|d| anchored(&d.wall, d.point, [0.0, 0.0]))
        .map(|d| d.id);
    let objects = level
        .objects
        .iter()
        .filter(|o| anchored(&o.wall, o.point, [o.size[0], o.size[1]]))
        .map(|o| o.id);
    let hvac = level
        .hvac
        .iter()
        .filter(|e| anchored(&e.wall, e.point, [e.size[0], 0.0]))
        .map(|e| e.id);
    let cabinets = level
        .cabinets
        .iter()
        .filter(|c| anchored(&c.wall, c.point, [c.width, c.depth]))
        .map(|c| c.id);
    devices.chain(objects).chain(hvac).chain(cabinets).collect()
}

/// Repose sur la face finie de leur mur les éléments retenus par `keep`. Un élément dont le mur
/// manque reste en place.
pub(crate) fn settle(level: &mut Level, types: &[WallType], keep: impl Fn(ProjectId) -> bool) {
    let present: BTreeSet<ProjectId> = level.walls.iter().map(|w| w.id).collect();
    let on = |a: &Option<ElecAnchor>, id: ProjectId| {
        a.as_ref()
            .filter(|a| keep(id) && present.contains(&a.wall_id))
            .cloned()
    };
    let mut devices = std::mem::take(&mut level.electrical_devices);
    for d in &mut devices {
        if let Some(q) =
            on(&d.wall, d.id).and_then(|a| crate::elec::anchored_point(level, types, &a))
        {
            d.point = q;
        }
    }
    level.electrical_devices = devices;
    let mut objects = std::mem::take(&mut level.objects);
    for o in &mut objects {
        if let Some((c, _)) = on(&o.wall, o.id)
            .and_then(|a| crate::object::on_face(level, types, &a, [o.size[0], o.size[1]]))
        {
            o.point = c;
        }
    }
    level.objects = objects;
    let hvac: BTreeSet<ProjectId> = level
        .hvac
        .iter()
        .filter(|e| on(&e.wall, e.id).is_some())
        .map(|e| e.id)
        .collect();
    crate::hvac::settle(level, types, Some(&hvac));
    let cabinets: BTreeSet<ProjectId> = level
        .cabinets
        .iter()
        .filter(|c| on(&c.wall, c.id).is_some())
        .map(|c| c.id)
        .collect();
    settle_cabinets(level, types, |id| cabinets.contains(&id));
}

/// Repose les meubles retenus par `keep` sur la face finie de leur mur ; un meuble dont le mur a
/// disparu reste en place, sans accroche. Les découpes de plan de travail et les appareils
/// portés par ces meubles les suivent : leur position est absolue.
pub(crate) fn settle_cabinets(
    level: &mut Level,
    types: &[WallType],
    keep: impl Fn(ProjectId) -> bool,
) {
    let before = level.cabinets.clone();
    place_cabinets(level, types, keep);
    carry(level, &before);
}

/// Repose les meubles seuls.
fn place_cabinets(level: &mut Level, types: &[WallType], keep: impl Fn(ProjectId) -> bool) {
    let mut cabinets = level.cabinets.clone();
    for c in cabinets.iter_mut().filter(|c| keep(c.id)) {
        let Some(a) = &c.wall else { continue };
        match crate::object::on_face(level, types, a, [c.width, c.depth]) {
            Some((center, rotation)) => {
                c.point = center;
                c.rotation_deg = rotation;
            }
            None => c.wall = None,
        }
    }
    level.cabinets = cabinets;
}

/// Déplacement d'un meuble : avant, après.
type Moved<'a> = (&'a Cabinet, &'a Cabinet);

/// Point et orientation portés par un meuble déplacé.
fn ride((old, new): Moved<'_>, point: &mut [f64; 2], rotation_deg: &mut f64) {
    let turn = new.rotation_deg - old.rotation_deg;
    if turn.abs() < 1e-9 {
        // Simple translation : pas d'arrondi de rotation.
        point[0] += new.point[0] - old.point[0];
        point[1] += new.point[1] - old.point[1];
    } else {
        *point = crate::kitchen::to_level(new, crate::worktop::local(old, *point));
        *rotation_deg = (*rotation_deg + turn).rem_euclid(360.0);
    }
}

/// Meuble parmi `ids` qui porte le point : celui dont l'emprise le contient, sinon le plus proche.
fn carrier<'a>(before: &'a [Cabinet], ids: &[ProjectId], p: [f64; 2]) -> Option<&'a Cabinet> {
    let covered = || before.iter().filter(|c| ids.contains(&c.id));
    let gap = |c: &Cabinet| (c.point[0] - p[0]).hypot(c.point[1] - p[1]);
    covered()
        .find(|c| crate::worktop::inside(c, p, 0.0))
        .or_else(|| covered().min_by(|a, b| gap(a).total_cmp(&gap(b))))
}

/// Meuble de `cabinets` qui porte l'appareil : celui où il est encastré, sinon celui du plan de
/// travail sous sa découpe ou sous lui.
pub(crate) fn host<'a>(
    a: &Appliance,
    cabinets: &'a [Cabinet],
    worktops: &[Worktop],
) -> Option<&'a Cabinet> {
    if let Some(h) = a.host_cabinet_id {
        return cabinets.iter().find(|c| c.id == h);
    }
    let w = worktops.iter().find(|w| Some(w.id) == a.worktop_id)?;
    let cutout = w.cutouts.iter().find(|c| Some(c.id) == a.cutout_id);
    carrier(
        cabinets,
        &w.cabinet_ids,
        cutout.map_or(a.point, |c| c.center),
    )
}

/// Découpes et appareils qui suivent les meubles déplacés depuis `before`.
pub(crate) fn carry(level: &mut Level, before: &[Cabinet]) {
    let after = level.cabinets.clone();
    let moved = |old: &Cabinet| {
        after.iter().find(|c| {
            c.id == old.id && (c.point != old.point || c.rotation_deg != old.rotation_deg)
        })
    };
    if !before.iter().any(|c| moved(c).is_some()) {
        return;
    }
    // Porteur de chaque appareil, lu avant de déplacer les découpes.
    let worktops = level.worktops.clone();
    for a in &mut level.appliances {
        if let Some((old, new)) =
            host(a, before, &worktops).and_then(|old| Some((old, moved(old)?)))
        {
            ride((old, new), &mut a.point, &mut a.rotation_deg);
        }
    }
    for w in &mut level.worktops {
        for c in &mut w.cutouts {
            let old = carrier(before, &w.cabinet_ids, c.center);
            if let Some((old, new)) = old.and_then(|old| Some((old, moved(old)?))) {
                ride((old, new), &mut c.center, &mut c.rotation_deg);
            }
        }
    }
}

/// Nombre d'éléments à reposer dans tout le projet.
pub fn count(p: &Project) -> usize {
    p.levels
        .iter()
        .map(|l| misplaced(l, &p.wall_types).len())
        .sum()
}

/// Meubles porteurs des appareils, puis des découpes de chaque plan de travail, dans l'ordre du
/// niveau.
struct Carriers {
    appliances: Vec<Option<ProjectId>>,
    cutouts: Vec<Vec<Option<ProjectId>>>,
}

fn carriers(level: &Level) -> Carriers {
    let cabinets = &level.cabinets;
    let id = |c: Option<&Cabinet>| c.map(|c| c.id);
    let under = |w: &Worktop| {
        let at = |x: &plancraft_model::Cutout| id(carrier(cabinets, &w.cabinet_ids, x.center));
        w.cutouts.iter().map(at).collect()
    };
    Carriers {
        appliances: level
            .appliances
            .iter()
            .map(|a| id(host(a, cabinets, &level.worktops)))
            .collect(),
        cutouts: level.worktops.iter().map(under).collect(),
    }
}

/// Après un miroir des murs `walls` : repose leurs meubles, et place les découpes et appareils de
/// l'autre côté du meuble qui les portait avant. Un évier à cheval sur deux meubles garde ainsi le
/// même porteur, et les murs n'ont plus rien à entraîner après la commande.
pub(crate) fn mirror_cabinets(level: &mut Level, types: &[WallType], walls: &BTreeSet<ProjectId>) {
    let riders = carriers(level);
    let before = level.cabinets.clone();
    let on = |c: &Cabinet| c.wall.as_ref().is_some_and(|a| walls.contains(&a.wall_id));
    let kept: BTreeSet<ProjectId> = before.iter().filter(|c| on(c)).map(|c| c.id).collect();
    place_cabinets(level, types, |id| kept.contains(&id));
    let after = level.cabinets.clone();
    let flip = |id: Option<ProjectId>, point: &mut [f64; 2], rotation_deg: &mut f64| {
        let Some(id) = id.filter(|id| kept.contains(id)) else {
            return;
        };
        let find = |all: &[Cabinet]| all.iter().find(|c| c.id == id).cloned();
        let (Some(old), Some(new)) = (find(&before), find(&after)) else {
            return;
        };
        let q = crate::worktop::local(&old, *point);
        *point = crate::kitchen::to_level(&new, [-q[0], q[1]]);
        *rotation_deg = (new.rotation_deg + old.rotation_deg - *rotation_deg).rem_euclid(360.0);
    };
    for (a, id) in level.appliances.iter_mut().zip(riders.appliances) {
        flip(id, &mut a.point, &mut a.rotation_deg);
    }
    for (w, ids) in level.worktops.iter_mut().zip(riders.cutouts) {
        for (x, id) in w.cutouts.iter_mut().zip(ids) {
            flip(id, &mut x.center, &mut x.rotation_deg);
        }
    }
}

/// Avertissement à l'ouverture d'un projet dont des éléments ne sont pas sur la face finie.
pub(crate) fn warning(p: &Project) -> Option<Warning> {
    let count = count(p);
    (count > 0).then(|| {
        let mut params = serde_json::Map::new();
        params.insert("count".into(), count.into());
        Warning {
            code: "poses_off_face".into(),
            message_key: "warning-poses-off-face".into(),
            params,
        }
    })
}

/// Niveaux visés : tous, ou `level_id`.
fn levels(p: &Project, level_id: Option<ProjectId>) -> Result<Vec<usize>, CommandError> {
    match level_id {
        None => Ok((0..p.levels.len()).collect()),
        Some(id) => p
            .levels
            .iter()
            .position(|l| l.id == id)
            .map(|i| vec![i])
            .ok_or_else(|| level_not_found(id)),
    }
}

// --- lining.check ----------------------------------------------------------------------------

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
    /// Éléments adossés à un mur mais pas sur sa face finie.
    OffFace,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Issue {
    pub kind: IssueKind,
    /// Nombre d'éléments à reposer.
    pub value: u64,
    pub object_ids: Vec<ProjectId>,
    pub level_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    /// Un résultat par niveau concerné.
    pub issues: Vec<Issue>,
}

pub struct LiningCheck;
impl CommandInfo for LiningCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "lining.check";
    const SUMMARY_KEY: &'static str = "lining-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"issues": []}"#,
    }];
}

impl Query<Workspace> for LiningCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let issues = levels(p, input.level_id)?
            .into_iter()
            .filter_map(|li| {
                let level = &p.levels[li];
                let ids = misplaced(level, &p.wall_types);
                (!ids.is_empty()).then(|| Issue {
                    kind: IssueKind::OffFace,
                    value: ids.len() as u64,
                    object_ids: ids.into_iter().collect(),
                    level_id: level.id,
                })
            })
            .collect();
        Ok(CheckOutput { issues })
    }
}

// --- lining.refit ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefitInput {
    /// Document visé.
    pub doc: String,
    /// Seulement ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RefitOutput {
    /// Éléments reposés sur la face finie de leur mur ; les découpes et appareils qu'ils portent
    /// ont suivi.
    pub moved: Vec<ProjectId>,
}

pub struct LiningRefit;
impl CommandInfo for LiningRefit {
    type Input = RefitInput;
    type Output = RefitOutput;
    const NAME: &'static str = "lining.refit";
    const SUMMARY_KEY: &'static str = "lining-refit-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "layer_locked"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"moved": []}"#,
    }];
}

impl Mutation<Workspace> for LiningRefit {
    fn run(
        &self,
        input: RefitInput,
        ws: &mut Workspace,
    ) -> Result<Done<RefitOutput>, CommandError> {
        let doc = input.doc.clone();
        let p = &mut ws.doc_mut(&doc)?.project;
        let (mut moved, mut steps) = (Vec::new(), Vec::new());
        for li in levels(p, input.level_id)? {
            let ids = misplaced(&p.levels[li], &p.wall_types);
            if ids.is_empty() {
                continue;
            }
            let l = &p.levels[li];
            let at: Vec<(usize, usize)> = (0..l.objects.len()).map(|i| (li, i)).collect();
            steps.extend([
                crate::elec::restore_inverse(doc.clone(), l.id, l.electrical_devices.clone()),
                crate::object::snapshot(&doc, p, &at),
                crate::hvac::restore_inverse(doc.clone(), p, &[li]),
                crate::kitchen::restore(doc.clone(), l.id, l.cabinets.clone()),
                crate::appliance::restore(
                    doc.clone(),
                    l.id,
                    l.appliances.clone(),
                    Some(l.worktops.clone()),
                ),
            ]);
            settle(&mut p.levels[li], &p.wall_types, |id| ids.contains(&id));
            moved.extend(ids);
        }
        Ok(Done {
            output: RefitOutput { moved },
            // Rien à reposer : la commande est sa propre annulation.
            inverse: if steps.is_empty() {
                Inverse::new(Self::NAME, input)
            } else {
                Inverse::new(CommandSequence::NAME, SequenceInput { doc, steps })
            },
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(LiningCheck)?;
    reg.register_mutation(LiningRefit)
}
