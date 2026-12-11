//! Phases des objets (S16.2) : existant ou neuf, démoli, provisoire ; démolitions partielles et
//! rebouchages des ouvertures.
//!
//! La phase est rangée à part (`Project::phases`, par identifiant d'objet), comme le calque :
//! changer de phase ne touche jamais à la géométrie. Un objet créé reçoit la phase active du
//! projet (`info.active_phase`, REQ-02) ; les pièces, recalculées depuis les murs, et les
//! planchers liés au niveau ou à une pièce n'en reçoivent pas d'office.

use std::collections::{BTreeMap, BTreeSet};

use plancraft_model::{
    CreatedPhase, Level, ObjectPhase, Project, ProjectId, SlabBasis, ViewPhase, WallCategory,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Sorte d'objet qui porte une phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PhasedKind {
    Wall,
    Partition,
    Lining,
    Door,
    Window,
    Slab,
    SlabOpening,
    Stair,
}

/// Objet à phase : identifiant, sorte, niveau, et vrai s'il est créé par l'utilisateur (et non
/// recalculé depuis d'autres objets).
#[derive(Debug, Clone, Copy)]
struct Phased {
    id: ProjectId,
    kind: PhasedKind,
    level: ProjectId,
    drawn: bool,
}

fn level_phased(level: &Level, out: &mut Vec<Phased>) {
    let mut push = |id, kind, drawn| {
        out.push(Phased {
            id,
            kind,
            level: level.id,
            drawn,
        })
    };
    for w in &level.walls {
        let kind = match w.category {
            WallCategory::Partition => PhasedKind::Partition,
            _ => PhasedKind::Wall,
        };
        push(w.id, kind, true);
        for l in &w.linings {
            push(l.id, PhasedKind::Lining, true);
        }
        for o in &w.openings {
            let kind = if o.kind.is_window() {
                PhasedKind::Window
            } else {
                PhasedKind::Door
            };
            push(o.id, kind, true);
        }
    }
    for s in &level.slabs {
        push(s.id, PhasedKind::Slab, s.basis == SlabBasis::Free);
    }
    for o in &level.slab_openings {
        push(o.id, PhasedKind::SlabOpening, true);
    }
    for s in &level.stairs {
        push(s.id, PhasedKind::Stair, true);
    }
}

fn phased(p: &Project) -> Vec<Phased> {
    let mut out = Vec::new();
    for l in &p.levels {
        level_phased(l, &mut out);
    }
    out
}

/// Objets désignés, tous à phase ; sinon `object_not_found` ou `phase_not_applicable` (pièce).
fn targets(p: &Project, ids: &[ProjectId]) -> Result<Vec<Phased>, CommandError> {
    let all = phased(p);
    ids.iter()
        .enumerate()
        .map(|(i, id)| {
            if let Some(o) = all.iter().find(|o| o.id == *id) {
                return Ok(*o);
            }
            let room = p.levels.iter().flat_map(|l| &l.rooms).any(|r| r.id == *id);
            Err(if room {
                CommandError::new("phase_not_applicable")
                    .param("object_id", id.to_string())
                    .at(format!("/object_ids/{i}"))
            } else {
                CommandError::new("object_not_found")
                    .param("object_id", id.to_string())
                    .at(format!("/object_ids/{i}"))
            })
        })
        .collect()
}

fn replace(doc: &str, phases: BTreeMap<ProjectId, ObjectPhase>) -> Inverse {
    Inverse::new(
        PhaseReplace::NAME,
        ReplaceInput {
            doc: doc.to_owned(),
            phases,
        },
    )
}

/// Phase active donnée aux objets créés par la commande (REQ-02), suite de
/// `room::after_mutation` : un objet dessiné qui n'a pas encore de phase reçoit la phase active.
/// La phase d'un objet supprimé est gardée, pour qu'une annulation le remette tel quel.
pub fn assign(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let p = &mut doc.project;
        let created = p.info.active_phase.unwrap_or_default();
        let old = before.docs.get(name).map(|d| &d.project);
        let known: BTreeSet<ProjectId> = old
            .map(|o| phased(o).into_iter().map(|x| x.id).collect())
            .unwrap_or_default();
        let fresh: Vec<ProjectId> = phased(p)
            .into_iter()
            .filter(|o| o.drawn && !known.contains(&o.id) && !p.phases.contains_key(&o.id))
            .map(|o| o.id)
            .collect();
        if fresh.is_empty() {
            continue;
        }
        let prev = p.phases.clone();
        for id in fresh {
            p.phases.insert(
                id,
                ObjectPhase {
                    created,
                    ..Default::default()
                },
            );
        }
        steps.push((name.clone(), replace(name, prev)));
    }
    steps
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CountOutput {
    /// Nombre d'objets changés.
    pub count: u64,
}

// --- phase.set -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Document visé.
    pub doc: String,
    #[schemars(length(min = 1))]
    pub object_ids: Vec<ProjectId>,
    /// Phase de création : `existing` ou `new`.
    pub created: CreatedPhase,
    /// Provisoire (étaiement, protection) ; absent : inchangé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary: Option<bool>,
}

pub struct PhaseSet;
impl CommandInfo for PhaseSet {
    type Input = SetInput;
    type Output = CountOutput;
    const NAME: &'static str = "phase.set";
    const SUMMARY_KEY: &'static str = "phase-set-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "object_not_found", "phase_not_applicable"];
}
impl Mutation<Workspace> for PhaseSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<Done<CountOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let objects = targets(p, &input.object_ids)?;
        let before = p.phases.clone();
        let mut count = 0;
        for o in objects {
            let mut ph = p.phase_of(o.id);
            ph.created = input.created;
            // Seul un objet existant peut être démoli.
            if ph.created == CreatedPhase::New {
                ph.demolished = false;
            }
            if let Some(t) = input.temporary {
                ph.temporary = t;
            }
            if p.phases.get(&o.id) != Some(&ph) {
                count += 1;
            }
            p.phases.insert(o.id, ph);
        }
        Ok(Done {
            output: CountOutput { count },
            inverse: replace(&input.doc, before),
        })
    }
}

// --- phase.demolish --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ObjectsInput {
    /// Document visé.
    pub doc: String,
    #[schemars(length(min = 1))]
    pub object_ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DemolishOutput {
    /// Objets existants marqués démolis.
    pub demolished: u64,
    /// Objets neufs supprimés (REQ-04).
    pub deleted: u64,
}

pub struct PhaseDemolish;
impl CommandInfo for PhaseDemolish {
    type Input = ObjectsInput;
    type Output = DemolishOutput;
    const NAME: &'static str = "phase.demolish";
    const SUMMARY_KEY: &'static str = "phase-demolish-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "object_not_found", "phase_not_applicable"];
}

/// Supprime l'objet neuf `o` de son niveau ; un plancher lié au niveau ou à une pièce ne se
/// supprime pas.
fn delete(level: &mut Level, o: &Phased, path: String) -> Result<(), CommandError> {
    match o.kind {
        PhasedKind::Wall | PhasedKind::Partition => level.walls.retain(|w| w.id != o.id),
        PhasedKind::Lining => {
            for w in &mut level.walls {
                w.linings.retain(|l| l.id != o.id);
            }
        }
        PhasedKind::Door | PhasedKind::Window => {
            for w in &mut level.walls {
                w.openings.retain(|x| x.id != o.id);
            }
        }
        PhasedKind::Slab if !o.drawn => {
            return Err(CommandError::new("phase_not_applicable")
                .param("object_id", o.id.to_string())
                .at(path))
        }
        PhasedKind::Slab => level.slabs.retain(|s| s.id != o.id),
        PhasedKind::SlabOpening => level.slab_openings.retain(|s| s.id != o.id),
        PhasedKind::Stair => level.stairs.retain(|s| s.id != o.id),
    }
    Ok(())
}

impl Mutation<Workspace> for PhaseDemolish {
    fn run(
        &self,
        input: ObjectsInput,
        ws: &mut Workspace,
    ) -> Result<Done<DemolishOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let objects = targets(p, &input.object_ids)?;
        let before_phases = p.phases.clone();
        let mut touched: Vec<Level> = Vec::new();
        let (mut demolished, mut deleted) = (0, 0);
        for (i, o) in objects.iter().enumerate() {
            let mut ph = p.phase_of(o.id);
            if ph.created == CreatedPhase::Existing {
                if !ph.demolished {
                    ph.demolished = true;
                    p.phases.insert(o.id, ph);
                    demolished += 1;
                }
                continue;
            }
            let level = p
                .levels
                .iter_mut()
                .find(|l| l.id == o.level)
                .expect("niveau de l'objet");
            if !touched.iter().any(|l| l.id == level.id) {
                touched.push(level.clone());
            }
            delete(level, o, format!("/object_ids/{i}"))?;
            deleted += 1;
        }
        let inverse = if touched.is_empty() {
            replace(&input.doc, before_phases)
        } else {
            Inverse::new(
                PhaseRollback::NAME,
                RollbackInput {
                    doc: input.doc.clone(),
                    levels: touched,
                    phases: before_phases,
                },
            )
        };
        Ok(Done {
            output: DemolishOutput {
                demolished,
                deleted,
            },
            inverse,
        })
    }
}

// --- phase.restore ---------------------------------------------------------------------------

pub struct PhaseRestore;
impl CommandInfo for PhaseRestore {
    type Input = ObjectsInput;
    type Output = CountOutput;
    const NAME: &'static str = "phase.restore";
    const SUMMARY_KEY: &'static str = "phase-restore-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "object_not_found", "phase_not_applicable"];
}
impl Mutation<Workspace> for PhaseRestore {
    fn run(
        &self,
        input: ObjectsInput,
        ws: &mut Workspace,
    ) -> Result<Done<CountOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let objects = targets(p, &input.object_ids)?;
        let before = p.phases.clone();
        let mut count = 0;
        for o in objects {
            if let Some(ph) = p.phases.get_mut(&o.id).filter(|ph| ph.demolished) {
                ph.demolished = false;
                count += 1;
            }
        }
        Ok(Done {
            output: CountOutput { count },
            inverse: replace(&input.doc, before),
        })
    }
}

// --- phase.replace, phase.rollback (annulation) ------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplaceInput {
    /// Document visé.
    pub doc: String,
    /// Phases des objets à remettre.
    pub phases: BTreeMap<ProjectId, ObjectPhase>,
}

/// `phase.replace` : remet les phases des objets (annulation des commandes `phase.*`).
pub struct PhaseReplace;
impl CommandInfo for PhaseReplace {
    type Input = ReplaceInput;
    type Output = crate::file::Nothing;
    const NAME: &'static str = "phase.replace";
    const SUMMARY_KEY: &'static str = "phase-replace-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for PhaseReplace {
    fn run(
        &self,
        input: ReplaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<crate::file::Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.phases, input.phases);
        Ok(Done {
            output: crate::file::Nothing {},
            inverse: replace(&input.doc, before),
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RollbackInput {
    /// Document visé.
    pub doc: String,
    /// Niveaux à remettre tels quels (par identifiant).
    pub levels: Vec<Level>,
    pub phases: BTreeMap<ProjectId, ObjectPhase>,
}

/// `phase.rollback` : remet des niveaux et les phases (annulation d'une démolition qui a
/// supprimé des objets neufs).
pub struct PhaseRollback;
impl CommandInfo for PhaseRollback {
    type Input = RollbackInput;
    type Output = crate::file::Nothing;
    const NAME: &'static str = "phase.rollback";
    const SUMMARY_KEY: &'static str = "phase-rollback-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}
impl Mutation<Workspace> for PhaseRollback {
    fn run(
        &self,
        input: RollbackInput,
        ws: &mut Workspace,
    ) -> Result<Done<crate::file::Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut previous = Vec::new();
        for l in input.levels {
            let slot = p.levels.iter_mut().find(|x| x.id == l.id).ok_or_else(|| {
                CommandError::new("level_not_found")
                    .param("level_id", l.id.to_string())
                    .at("/levels")
            })?;
            previous.push(std::mem::replace(slot, l));
        }
        let phases = std::mem::replace(&mut p.phases, input.phases);
        Ok(Done {
            output: crate::file::Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                RollbackInput {
                    doc: input.doc,
                    levels: previous,
                    phases,
                },
            ),
        })
    }
}

// --- phase.list ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedPhase {
    pub object_id: ProjectId,
    pub kind: PhasedKind,
    pub level_id: ProjectId,
    pub created: CreatedPhase,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub demolished: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub temporary: bool,
}

/// Ouvrage induit par une ouverture (données des métrés, S16.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkKind {
    /// Ouverture neuve percée dans un mur existant : volume de mur démoli (REQ-05).
    PartialDemolition,
    /// Ouverture existante démolie : rebouchage, ouvrage neuf (REQ-06).
    Infill,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Work {
    pub kind: WorkKind,
    pub opening_id: ProjectId,
    pub wall_id: ProjectId,
    /// Volume de mur en mm³ : largeur × hauteur de tableau × épaisseur du mur.
    pub volume_mm3: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Phase donnée aux objets créés.
    pub active_phase: CreatedPhase,
    /// Phase de chaque objet.
    pub objects: Vec<ListedPhase>,
    /// Démolitions partielles et rebouchages.
    pub works: Vec<Work>,
}

/// Démolitions partielles et rebouchages du projet (REQ-05, REQ-06), dans un mur conservé.
pub fn works(p: &Project) -> Vec<Work> {
    let mut out = Vec::new();
    for w in p.levels.iter().flat_map(|l| &l.walls) {
        let wp = p.phase_of(w.id);
        if wp.created != CreatedPhase::Existing || wp.demolished {
            continue;
        }
        let f = plancraft_geom::WallFrame::of(w, &p.wall_types);
        let thickness = f.hi - f.lo;
        for o in &w.openings {
            let op = p.phase_of(o.id);
            let kind = match (op.created, op.demolished) {
                (CreatedPhase::New, _) => WorkKind::PartialDemolition,
                (CreatedPhase::Existing, true) => WorkKind::Infill,
                _ => continue,
            };
            out.push(Work {
                kind,
                opening_id: o.id,
                wall_id: w.id,
                volume_mm3: o.width * o.height * thickness,
            });
        }
    }
    out
}

pub struct PhaseList;
impl CommandInfo for PhaseList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "phase.list";
    const SUMMARY_KEY: &'static str = "phase-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for PhaseList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(ListOutput {
            active_phase: p.info.active_phase.unwrap_or_default(),
            objects: phased(p)
                .into_iter()
                .map(|o| {
                    let ph = p.phase_of(o.id);
                    ListedPhase {
                        object_id: o.id,
                        kind: o.kind,
                        level_id: o.level,
                        created: ph.created,
                        demolished: ph.demolished,
                        temporary: ph.temporary,
                    }
                })
                .collect(),
            works: works(p),
        })
    }
}

/// Projet réduit aux objets montrés dans une vue de phase (REQ-07 : provisoires absents de la
/// vue projet). Une ouverture retirée laisse le mur plein (rebouchage).
pub fn visible_project(p: &Project, phase: Option<ViewPhase>) -> std::borrow::Cow<'_, Project> {
    let Some(phase) = phase else {
        return std::borrow::Cow::Borrowed(p);
    };
    let shown = |id: ProjectId| p.phase_of(id).shown_in(phase);
    let mut v = p.clone();
    for level in &mut v.levels {
        level.walls.retain(|w| shown(w.id));
        for w in &mut level.walls {
            w.openings.retain(|o| shown(o.id));
            w.linings.retain(|l| shown(l.id));
        }
        level.slabs.retain(|s| shown(s.id));
        level.slab_openings.retain(|o| shown(o.id));
        level.stairs.retain(|s| shown(s.id));
    }
    std::borrow::Cow::Owned(v)
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(PhaseSet)?;
    reg.register_mutation(PhaseDemolish)?;
    reg.register_mutation(PhaseRestore)?;
    reg.register_mutation(PhaseReplace)?;
    reg.register_mutation(PhaseRollback)?;
    reg.register_query(PhaseList)
}
