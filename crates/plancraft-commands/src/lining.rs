//! Doublages : `lining.create`, `lining.delete`, `lining.list` (S03.3).
//!
//! Un doublage est rangé dans son mur hôte (face `left` ou `right` dans le sens du tracé, portion
//! `from`..`to` le long de la ligne tracée) : il suit le mur quand celui-ci bouge et disparaît
//! avec lui (REQ-08). Son contour est recalculé à chaque lecture (`plancraft-geom`).

use plancraft_model::{Lining, LiningMode, Project, ProjectId, WallSide};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found, locate, ListedLayer};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

fn face_not_found(id: ProjectId) -> CommandError {
    CommandError::new("wall_face_not_found")
        .param("wall_id", id.to_string())
        .at("/wall_id")
}

fn lining_not_found(id: ProjectId) -> CommandError {
    CommandError::new("lining_not_found")
        .param("lining_id", id.to_string())
        .at("/lining_id")
}

/// Niveau, mur et rang du doublage `id`.
fn find(p: &Project, id: ProjectId) -> Option<(usize, usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.walls.iter().enumerate().find_map(|(wi, w)| {
            w.linings
                .iter()
                .position(|x| x.id == id)
                .map(|k| (li, wi, k))
        })
    })
}

// --- lining.create ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Mur hôte.
    pub wall_id: ProjectId,
    /// Face du mur dans le sens du tracé ; un mur typé a son extérieur à droite.
    pub side: WallSide,
    /// Début en mm le long de la ligne tracée depuis le début du mur (défaut 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    /// Fin en mm le long de la ligne tracée (défaut : longueur du mur).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// `glued` (complexe collé) ou `framed` (sur ossature, avec lame d'air).
    pub mode: LiningMode,
    /// Épaisseur d'isolant en mm (0 : sans isolant).
    #[schemars(range(min = 0.0))]
    pub insulation: f64,
    /// Lame d'air entre le mur et l'ossature en mm (mode `framed` seulement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub air_gap: Option<f64>,
    /// Épaisseur de plaque en mm (12,5 courant).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub board: f64,
    /// Identifiant imposé (rejeu, annulation) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lining_id: Option<ProjectId>,
    /// Rang parmi les doublages du mur (annulation) ; par défaut à la fin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateOutput {
    pub lining_id: ProjectId,
    /// Épaisseur totale en mm (lame d'air, isolant et plaque).
    pub thickness: f64,
}

pub struct LiningCreate;
impl CommandInfo for LiningCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "lining.create";
    const SUMMARY_KEY: &'static str = "lining-create-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "wall_face_not_found", "invalid_input"];
}

impl Mutation<Workspace> for LiningCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let finite_pos = |v: f64| v.is_finite() && v >= 0.0;
        if !finite_pos(input.insulation) {
            return Err(invalid(Self::NAME, "/insulation"));
        }
        if !(input.board.is_finite() && input.board > 0.0) {
            return Err(invalid(Self::NAME, "/board"));
        }
        match (input.mode, input.air_gap) {
            (LiningMode::Glued, Some(a)) if a != 0.0 => {
                return Err(invalid(Self::NAME, "/air_gap"))
            }
            (_, Some(a)) if !finite_pos(a) => return Err(invalid(Self::NAME, "/air_gap")),
            _ => {}
        }
        let id = match input.lining_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let undoing = ws.undoing();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) = locate(p, input.wall_id).ok_or_else(|| face_not_found(input.wall_id))?;
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/lining_id"));
        }
        let w = &mut p.levels[li].walls[wi];
        let len = w.length();
        // À l'annulation, le mur a pu être raccourci depuis la pose du doublage.
        if !undoing {
            for (v, field) in [(input.from, "/from"), (input.to, "/to")] {
                if v.is_some_and(|v| !(v.is_finite() && (0.0..=len).contains(&v))) {
                    return Err(invalid(Self::NAME, field));
                }
            }
            let (a, b) = (input.from.unwrap_or(0.0), input.to.unwrap_or(len));
            if b - a < plancraft_geom::TOLERANCE {
                return Err(invalid(Self::NAME, "/to"));
            }
        }
        let lining = Lining {
            id,
            side: input.side,
            from: input.from,
            to: input.to,
            mode: input.mode,
            insulation: input.insulation,
            air_gap: input.air_gap.filter(|_| input.mode == LiningMode::Framed),
            board: input.board,
        };
        let thickness = lining.thickness();
        let at = input.index.unwrap_or(usize::MAX).min(w.linings.len());
        w.linings.insert(at, lining);
        Ok(Done {
            output: CreateOutput {
                lining_id: id,
                thickness,
            },
            inverse: Inverse::new(
                LiningDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    lining_id: id,
                },
            ),
        })
    }

    /// Identifiant enregistré : le rejeu recrée le même doublage.
    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["lining_id"] = serde_json::to_value(output.lining_id).expect("identifiant");
        v
    }
}

// --- lining.delete ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Doublage à supprimer.
    pub lining_id: ProjectId,
}

pub struct LiningDelete;
impl CommandInfo for LiningDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "lining.delete";
    const SUMMARY_KEY: &'static str = "lining-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "lining_not_found"];
}

impl Mutation<Workspace> for LiningDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi, k) =
            find(p, input.lining_id).ok_or_else(|| lining_not_found(input.lining_id))?;
        let w = &mut p.levels[li].walls[wi];
        let l = w.linings.remove(k);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                LiningCreate::NAME,
                CreateInput {
                    doc: input.doc,
                    wall_id: w.id,
                    side: l.side,
                    from: l.from,
                    to: l.to,
                    mode: l.mode,
                    insulation: l.insulation,
                    air_gap: l.air_gap,
                    board: l.board,
                    lining_id: Some(l.id),
                    index: Some(k),
                },
            ),
        })
    }
}

// --- lining.list -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Seulement les doublages de ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Seulement les doublages de ce mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedLining {
    pub lining_id: ProjectId,
    pub host_wall_id: ProjectId,
    pub level_id: ProjectId,
    pub side: WallSide,
    /// Portion le long du mur hôte en mm, bornée à sa longueur.
    pub from: f64,
    pub to: f64,
    pub mode: LiningMode,
    pub insulation: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub air_gap: Option<f64>,
    pub board: f64,
    /// Épaisseur totale en mm.
    pub thickness: f64,
    /// Contour calculé : un polygone par morceau (coupé par les murs voisins, les doublages
    /// plus anciens et les ouvertures).
    pub outline: Vec<Vec<[f64; 2]>>,
    /// Couches depuis la face du mur : lame d'air, isolant, plaque.
    pub layers: Vec<ListedLayer>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub linings: Vec<ListedLining>,
}

pub struct LiningList;
impl CommandInfo for LiningList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "lining.list";
    const SUMMARY_KEY: &'static str = "lining-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for LiningList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut linings = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            if !l.walls.iter().any(|w| !w.linings.is_empty()) {
                continue;
            }
            let lw = plancraft_geom::level_walls_typed(&l.walls, &p.wall_types);
            for s in plancraft_geom::level_linings(&l.walls, &p.wall_types, &lw, &[]) {
                let w = &l.walls[s.wall];
                if input.wall_id.is_some_and(|id| id != w.id) {
                    continue;
                }
                let x = &w.linings[s.lining];
                let len = w.length();
                linings.push(ListedLining {
                    lining_id: x.id,
                    host_wall_id: w.id,
                    level_id: l.id,
                    side: x.side,
                    from: x.from.unwrap_or(0.0).clamp(0.0, len),
                    to: x.to.unwrap_or(len).clamp(0.0, len),
                    mode: x.mode,
                    insulation: x.insulation,
                    air_gap: x.air_gap,
                    board: x.board,
                    thickness: x.thickness(),
                    outline: s.polygons,
                    layers: s
                        .layers
                        .into_iter()
                        .map(|y| ListedLayer {
                            material_id: y.material_id,
                            load_bearing: y.load_bearing,
                            outline: y.polygons,
                        })
                        .collect(),
                });
            }
        }
        Ok(ListOutput { linings })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(LiningCreate)?;
    reg.register_mutation(LiningDelete)?;
    reg.register_query(LiningList)?;
    crate::lining_pose::register(reg)
}
