//! Phases des objets (S16.2) : existant ou neuf, démoli, provisoire ; démolitions partielles et
//! rebouchages des ouvertures.
//!
//! La phase est rangée à part (`Project::phases`, par identifiant d'objet), comme le calque :
//! changer de phase ne touche jamais à la géométrie. Un objet créé reçoit la phase active du
//! projet (`info.active_phase`, REQ-02) ; les pièces, recalculées depuis les murs, et les
//! planchers liés au niveau ou à une pièce n'en reçoivent pas d'office.

use std::collections::{BTreeMap, BTreeSet};

use plancraft_model::{
    CreatedPhase, Level, ObjectPhase, PhaseHatch, PhaseLine, PhaseState, PhaseStyle, Project,
    ProjectId, SlabBasis, ViewPhase, WallCategory,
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
    /// Code graphique des vues de phase (S16.1/REQ-06, REQ-07, REQ-10), par état.
    pub styles: BTreeMap<PhaseState, ResolvedStyle>,
}

/// Démolitions partielles et rebouchages du projet (REQ-05, REQ-06), dans un mur conservé.
pub fn works(p: &Project) -> Vec<Work> {
    p.levels
        .iter()
        .flat_map(|l| &l.walls)
        .flat_map(|w| wall_works(p, w))
        .collect()
}

/// Démolitions partielles et rebouchages d'un mur : aucun si le mur n'est pas conservé.
pub fn wall_works(p: &Project, w: &plancraft_model::Wall) -> Vec<Work> {
    let wp = p.phase_of(w.id);
    if wp.created != CreatedPhase::Existing || wp.demolished {
        return Vec::new();
    }
    let f = plancraft_geom::WallFrame::of(w, &p.wall_types);
    let thickness = f.hi - f.lo;
    w.openings
        .iter()
        .filter_map(|o| {
            let op = p.phase_of(o.id);
            let kind = match (op.created, op.demolished) {
                (CreatedPhase::New, _) => WorkKind::PartialDemolition,
                (CreatedPhase::Existing, true) => WorkKind::Infill,
                _ => return None,
            };
            Some(Work {
                kind,
                opening_id: o.id,
                wall_id: w.id,
                volume_mm3: o.width * o.height * thickness,
            })
        })
        .collect()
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
            styles: code(p),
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
    // Pièces selon l'état de la phase (S16.1/REQ-09) : recalculées là où des murs manquent
    // (deux pièces séparées par un mur démoli n'en font qu'une dans la vue projet).
    let types = v.wall_types.clone();
    let language = v.language.clone();
    for (level, orig) in v.levels.iter_mut().zip(&p.levels) {
        if level.walls.len() != orig.walls.len() {
            crate::room::detect_level(level, &types, &language);
        }
        if level.walls.iter().any(|w| {
            orig.walls
                .iter()
                .any(|o| o.id == w.id && o.linings.len() != w.linings.len())
        }) {
            follow_faces(level, &types);
        }
    }
    std::borrow::Cow::Owned(v)
}

/// Remet sur la face visible ce qui s'adosse à un mur dont un doublage n'est pas montré : une prise
/// existante revient sur le mur nu dans la vue d'avant travaux.
fn follow_faces(level: &mut plancraft_model::Level, types: &[plancraft_model::WallType]) {
    let mut devices = std::mem::take(&mut level.electrical_devices);
    for d in &mut devices {
        if let Some(q) = d
            .wall
            .as_ref()
            .and_then(|a| crate::elec::anchored_point(level, types, a))
        {
            d.point = q;
        }
    }
    level.electrical_devices = devices;
    let mut objects = std::mem::take(&mut level.objects);
    for o in &mut objects {
        if let Some((c, _)) = o
            .wall
            .as_ref()
            .and_then(|a| crate::object::on_face(level, types, a, o.size[1]))
        {
            o.point = c;
        }
    }
    level.objects = objects;
    let mut cabinets = std::mem::take(&mut level.cabinets);
    for c in &mut cabinets {
        if let Some((q, _)) = c
            .wall
            .as_ref()
            .and_then(|a| crate::object::on_face(level, types, a, c.depth))
        {
            c.point = q;
        }
    }
    level.cabinets = cabinets;
}

/// État d'un objet dans une vue de phase ; `None` : objet sans phase (pièce, cote…).
pub fn state_of(p: &Project, id: ProjectId) -> Option<PhaseState> {
    phased(p)
        .iter()
        .any(|o| o.id == id)
        .then(|| p.phase_of(id).state())
}

/// États des objets à phase du projet.
pub fn states(p: &Project) -> BTreeMap<ProjectId, PhaseState> {
    phased(p)
        .into_iter()
        .map(|o| (o.id, p.phase_of(o.id).state()))
        .collect()
}

// --- Code graphique (S16.1) ------------------------------------------------------------------

/// Code graphique d'un pays (`data/graphics/<pays>.json`).
#[derive(Debug, Clone, Deserialize)]
pub struct GraphicsPack {
    /// Pays, code ISO 3166-1 alpha-2.
    pub country: String,
    /// Style de chaque état d'une vue de phase ; un état absent vient du code français.
    #[serde(default)]
    pub phases: BTreeMap<PhaseState, PhaseStyle>,
}

impl GraphicsPack {
    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

/// Codes graphiques fournis, le français en premier (repli de tous les pays).
pub fn packs() -> &'static [GraphicsPack] {
    static PACKS: std::sync::OnceLock<Vec<GraphicsPack>> = std::sync::OnceLock::new();
    PACKS.get_or_init(|| {
        [include_str!("../../../data/graphics/fr.json")]
            .iter()
            .map(|s| GraphicsPack::from_json(s).expect("code graphique fourni valide"))
            .collect()
    })
}

/// Origine d'un style de phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StyleSource {
    /// Code graphique du pays (ou français à défaut).
    Pack,
    /// Réglé dans le projet par `phase.style`.
    Project,
}

/// Style complet d'un état de phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ResolvedStyle {
    /// Couleur `#RRGGBB`.
    pub color: String,
    pub line: PhaseLine,
    pub hatch: PhaseHatch,
    pub source: StyleSource,
}

impl ResolvedStyle {
    /// Couleur RGBA.
    pub fn rgba(&self) -> [u8; 4] {
        parse_color(&self.color).unwrap_or([0, 0, 0, 255])
    }
}

/// `#RRGGBB` → RGBA opaque.
pub fn parse_color(s: &str) -> Option<[u8; 4]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([c(0)?, c(2)?, c(4)?, 255])
}

/// Code graphique d'une convention (S23.5 : `locale.graphic_conventions` du projet) complété par
/// les styles du projet : projet, puis pack de la convention, puis pack français (REQ-06, REQ-07,
/// REQ-10).
pub fn resolve(
    packs: &[GraphicsPack],
    country: &str,
    project: &BTreeMap<PhaseState, PhaseStyle>,
) -> BTreeMap<PhaseState, ResolvedStyle> {
    let french = packs.iter().find(|p| p.country.eq_ignore_ascii_case("FR"));
    let own = packs
        .iter()
        .find(|p| p.country.eq_ignore_ascii_case(country));
    PhaseState::ALL
        .iter()
        .map(|&state| {
            let layers = [own, french].map(|pack| pack.and_then(|p| p.phases.get(&state)));
            let pick = |f: &dyn Fn(&PhaseStyle) -> bool| layers.iter().flatten().find(|s| f(s));
            let mine = project.get(&state).filter(|s| !s.is_empty());
            let color = mine
                .and_then(|s| s.color.clone())
                .or_else(|| pick(&|s| s.color.is_some()).and_then(|s| s.color.clone()))
                .unwrap_or_else(|| "#000000".into());
            let line = mine
                .and_then(|s| s.line)
                .or_else(|| pick(&|s| s.line.is_some()).and_then(|s| s.line))
                .unwrap_or(PhaseLine::Solid);
            let hatch = mine
                .and_then(|s| s.hatch)
                .or_else(|| pick(&|s| s.hatch.is_some()).and_then(|s| s.hatch))
                .unwrap_or(PhaseHatch::None);
            let source = if mine.is_some() {
                StyleSource::Project
            } else {
                StyleSource::Pack
            };
            (
                state,
                ResolvedStyle {
                    color,
                    line,
                    hatch,
                    source,
                },
            )
        })
        .collect()
}

/// Code graphique des vues de phase du projet.
pub fn code(p: &Project) -> BTreeMap<PhaseState, ResolvedStyle> {
    resolve(packs(), &p.locale.graphic_conventions, &p.phase_styles)
}

// --- phase.view ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewInput {
    /// Document visé.
    pub doc: String,
    /// Vue plan du document (`plan`) ou identifiant d'une vue enregistrée.
    pub view_id: String,
    /// `existing`, `demolition`, `project` ou `overlay` ; `null` : tous les objets, sans code
    /// de phase.
    pub phase: Option<ViewPhase>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ViewOutput {
    pub view_id: String,
}

/// `phase.view` : phase montrée par une vue (REQ-02 à REQ-05).
pub struct PhaseView;
impl CommandInfo for PhaseView {
    type Input = ViewInput;
    type Output = ViewOutput;
    const NAME: &'static str = "phase.view";
    const SUMMARY_KEY: &'static str = "phase-view-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}
impl Mutation<Workspace> for PhaseView {
    fn run(&self, input: ViewInput, ws: &mut Workspace) -> Result<Done<ViewOutput>, CommandError> {
        let saved = ProjectId::parse_str(&input.view_id).ok().and_then(|id| {
            ws.doc(&input.doc)
                .ok()?
                .project
                .views
                .iter()
                .position(|v| v.id == id)
        });
        let slot = match saved {
            Some(i) => &mut ws.doc_mut(&input.doc)?.project.views[i].phase,
            None => &mut crate::view::view_mut(ws, &input.doc, &input.view_id)?.phase,
        };
        let before = std::mem::replace(slot, input.phase);
        Ok(Done {
            output: ViewOutput {
                view_id: input.view_id.clone(),
            },
            inverse: Inverse::new(
                Self::NAME,
                ViewInput {
                    doc: input.doc,
                    view_id: input.view_id,
                    phase: before,
                },
            ),
        })
    }
}

// --- phase.style -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StyleInput {
    /// Document visé.
    pub doc: String,
    /// État : `kept` (existant conservé), `demolished` ou `new`.
    pub state: PhaseState,
    /// Couleur `#RRGGBB` ; `null` : celle du code graphique du pays ; absente : inchangée.
    #[serde(
        default,
        deserialize_with = "crate::template::present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub color: Option<Option<String>>,
    /// Trait : `solid`, `dashed` ou `dotted` ; `null` : celui du pays ; absent : inchangé.
    #[serde(
        default,
        deserialize_with = "crate::template::present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<PhaseLine>")]
    pub line: Option<Option<PhaseLine>>,
    /// Hachure : `none`, `solid`, `diagonal` ou `cross` ; `null` : celle du pays ; absente :
    /// inchangée.
    #[serde(
        default,
        deserialize_with = "crate::template::present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<PhaseHatch>")]
    pub hatch: Option<Option<PhaseHatch>>,
}

/// `phase.style` : couleur, trait et hachure d'un état de phase (REQ-07).
pub struct PhaseStyleSet;
impl CommandInfo for PhaseStyleSet {
    type Input = StyleInput;
    type Output = crate::file::Nothing;
    const NAME: &'static str = "phase.style";
    const SUMMARY_KEY: &'static str = "phase-style-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
}
impl Mutation<Workspace> for PhaseStyleSet {
    fn run(
        &self,
        input: StyleInput,
        ws: &mut Workspace,
    ) -> Result<Done<crate::file::Nothing>, CommandError> {
        if let Some(Some(c)) = &input.color {
            if parse_color(c).is_none() {
                return Err(CommandError::new("invalid_input")
                    .param("detail", "couleur attendue au format #RRGGBB")
                    .at("/color"));
            }
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p
            .phase_styles
            .get(&input.state)
            .cloned()
            .unwrap_or_default();
        let mut s = before.clone();
        if let Some(c) = input.color {
            s.color = c.map(|c| c.to_ascii_uppercase());
        }
        if let Some(l) = input.line {
            s.line = l;
        }
        if let Some(h) = input.hatch {
            s.hatch = h;
        }
        if s.is_empty() {
            p.phase_styles.remove(&input.state);
        } else {
            p.phase_styles.insert(input.state, s);
        }
        Ok(Done {
            output: crate::file::Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                StyleInput {
                    doc: input.doc,
                    state: input.state,
                    color: Some(before.color),
                    line: Some(before.line),
                    hatch: Some(before.hatch),
                },
            ),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(PhaseView)?;
    reg.register_mutation(PhaseStyleSet)?;
    reg.register_mutation(PhaseSet)?;
    reg.register_mutation(PhaseDemolish)?;
    reg.register_mutation(PhaseRestore)?;
    reg.register_mutation(PhaseReplace)?;
    reg.register_mutation(PhaseRollback)?;
    reg.register_query(PhaseList)
}
