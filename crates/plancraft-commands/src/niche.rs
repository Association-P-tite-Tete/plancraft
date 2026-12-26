//! Niches (S03.6) : `niche.place`, `niche.update`, `niche.delete`, `niche.restore`, `niche.list`.
//!
//! Une niche est rangée dans son mur hôte, repérée comme une ouverture par `offset` depuis le
//! départ de la ligne tracée, et creusée dans une face sur une profondeur inférieure à l'épaisseur
//! du mur. Le creux est calculé à la lecture (`plancraft-geom`).

use plancraft_model::{Niche, Project, ProjectId, Wall, WallSide, WallType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found, locate};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

fn wall_not_found(id: ProjectId) -> CommandError {
    CommandError::new("wall_not_found")
        .param("wall_id", id.to_string())
        .at("/wall_id")
}

fn niche_not_found(id: ProjectId) -> CommandError {
    CommandError::new("niche_not_found")
        .param("niche_id", id.to_string())
        .at("/niche_id")
}

/// Niveau, mur et rang de la niche `id`.
fn find(p: &Project, id: ProjectId) -> Option<(usize, usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.walls.iter().enumerate().find_map(|(wi, w)| {
            w.niches
                .iter()
                .position(|x| x.id == id)
                .map(|k| (li, wi, k))
        })
    })
}

fn overlaps(a: [f64; 2], b: [f64; 2]) -> bool {
    a[0] < b[1] - 1e-9 && b[0] < a[1] - 1e-9
}

/// Épaisseur totale du mur (toutes couches), en mm.
pub(crate) fn thickness(w: &Wall, types: &[WallType]) -> f64 {
    let f = plancraft_geom::WallFrame::of(w, types);
    f.hi - f.lo
}

/// La niche tient dans le mur : longueur et hauteur (REQ-06), profondeur (REQ-07).
pub(crate) fn fits(w: &Wall, types: &[WallType], n: &Niche) -> Result<(), CommandError> {
    let [a, b] = n.span();
    if a < -1e-9 || b > w.length() + 1e-9 {
        return Err(CommandError::new("opening_out_of_wall")
            .param("length", w.length())
            .at("/offset"));
    }
    if n.sill + n.height > w.height + 1e-9 {
        return Err(CommandError::new("opening_out_of_wall")
            .param("length", w.length())
            .param("head_height", n.sill + n.height)
            .param("wall_height", w.height)
            .at("/height"));
    }
    let t = thickness(w, types);
    if n.depth >= t - 1e-9 {
        return Err(CommandError::new("niche_too_deep")
            .param("depth", n.depth)
            .param("thickness", t)
            .at("/depth"));
    }
    Ok(())
}

/// Aucune niche (hors `skip`) ne recoupe l'intervalle `span` × `z` d'une ouverture.
pub(crate) fn clear_of_niches(
    w: &Wall,
    span: [f64; 2],
    z: [f64; 2],
    skip: Option<ProjectId>,
) -> Result<(), CommandError> {
    for n in w.niches.iter().filter(|n| Some(n.id) != skip) {
        if overlaps(span, n.span()) && overlaps(z, [n.sill, n.sill + n.height]) {
            return Err(CommandError::new("opening_overlap")
                .param("niche_id", n.id.to_string())
                .at("/offset"));
        }
    }
    Ok(())
}

/// Contrôle complet d'une niche dans son mur.
pub(crate) fn check(
    command: &str,
    w: &Wall,
    types: &[WallType],
    n: &Niche,
) -> Result<(), CommandError> {
    let pos = |v: f64| v.is_finite() && v > 0.0;
    if !(n.offset.is_finite() && n.offset >= 0.0) {
        return Err(invalid(command, "/offset"));
    }
    for (v, f) in [
        (n.width, "/width"),
        (n.height, "/height"),
        (n.depth, "/depth"),
    ] {
        if !pos(v) {
            return Err(invalid(command, f));
        }
    }
    if !(n.sill.is_finite() && n.sill >= 0.0) {
        return Err(invalid(command, "/sill"));
    }
    fits(w, types, n)?;
    let z = [n.sill, n.sill + n.height];
    for o in &w.openings {
        if overlaps(n.span(), o.span()) && overlaps(z, [o.sill, o.top()]) {
            return Err(CommandError::new("opening_overlap")
                .param("opening_id", o.id.to_string())
                .at("/offset"));
        }
    }
    // Deux niches ne se recoupent pas sur la même face.
    for other in w.niches.iter().filter(|x| x.id != n.id && x.side == n.side) {
        if overlaps(n.span(), other.span()) && overlaps(z, [other.sill, other.sill + other.height])
        {
            return Err(CommandError::new("opening_overlap")
                .param("niche_id", other.id.to_string())
                .at("/offset"));
        }
    }
    Ok(())
}

// --- niche.place -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    /// Document visé.
    pub doc: String,
    /// Mur hôte.
    pub wall_id: ProjectId,
    /// Face creusée, dans le sens du tracé : `left` ou `right`.
    pub side: WallSide,
    /// Distance en mm entre le départ du mur et le bord de la niche.
    pub offset: f64,
    /// Largeur en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: f64,
    /// Hauteur en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    /// Hauteur du fond de niche en mm depuis le plancher fini.
    #[schemars(range(min = 0.0))]
    pub sill: f64,
    /// Profondeur en mm depuis la face, inférieure à l'épaisseur du mur.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth: f64,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub niche_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PlaceOutput {
    pub niche_id: ProjectId,
}

pub struct NichePlace;
impl CommandInfo for NichePlace {
    type Input = PlaceInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "niche.place";
    const SUMMARY_KEY: &'static str = "niche-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "opening_out_of_wall",
        "opening_overlap",
        "niche_too_deep",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for NichePlace {
    fn run(
        &self,
        input: PlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        let id = match input.niche_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) = locate(p, input.wall_id).ok_or_else(|| wall_not_found(input.wall_id))?;
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/niche_id"));
        }
        let n = Niche {
            id,
            side: input.side,
            offset: input.offset,
            width: input.width,
            height: input.height,
            sill: input.sill,
            depth: input.depth,
        };
        check(Self::NAME, &p.levels[li].walls[wi], &p.wall_types, &n)?;
        p.levels[li].walls[wi].niches.push(n);
        Ok(Done {
            output: PlaceOutput { niche_id: id },
            inverse: Inverse::new(
                NicheDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    niche_id: id,
                },
            ),
        })
    }

    /// Identifiant enregistré : le rejeu recrée la même niche.
    fn recorded_input(&self, input: &Value, output: &PlaceOutput) -> Value {
        let mut v = input.clone();
        v["niche_id"] = serde_json::to_value(output.niche_id).expect("identifiant");
        v
    }
}

// --- niche.update ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    /// Niche à modifier.
    pub niche_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<WallSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub sill: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth: Option<f64>,
}

pub struct NicheUpdate;
impl CommandInfo for NicheUpdate {
    type Input = UpdateInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "niche.update";
    const SUMMARY_KEY: &'static str = "niche-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "niche_not_found",
        "opening_out_of_wall",
        "opening_overlap",
        "niche_too_deep",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for NicheUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi, k) = find(p, input.niche_id).ok_or_else(|| niche_not_found(input.niche_id))?;
        let before = p.levels[li].walls[wi].niches[k].clone();
        let mut n = before.clone();
        n.side = input.side.unwrap_or(n.side);
        n.offset = input.offset.unwrap_or(n.offset);
        n.width = input.width.unwrap_or(n.width);
        n.height = input.height.unwrap_or(n.height);
        n.sill = input.sill.unwrap_or(n.sill);
        n.depth = input.depth.unwrap_or(n.depth);
        check(Self::NAME, &p.levels[li].walls[wi], &p.wall_types, &n)?;
        let w = &mut p.levels[li].walls[wi];
        w.niches[k] = n;
        Ok(Done {
            output: PlaceOutput {
                niche_id: before.id,
            },
            inverse: Inverse::new(
                NicheRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    wall_id: w.id,
                    index: Some(k),
                    niche: before,
                },
            ),
        })
    }
}

// --- niche.delete ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Niche à reboucher.
    pub niche_id: ProjectId,
}

pub struct NicheDelete;
impl CommandInfo for NicheDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "niche.delete";
    const SUMMARY_KEY: &'static str = "niche-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "niche_not_found"];
}

impl Mutation<Workspace> for NicheDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi, k) = find(p, input.niche_id).ok_or_else(|| niche_not_found(input.niche_id))?;
        let w = &mut p.levels[li].walls[wi];
        let n = w.niches.remove(k);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                NicheRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    wall_id: w.id,
                    index: Some(k),
                    niche: n,
                },
            ),
        })
    }
}

// --- niche.restore ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Mur hôte.
    pub wall_id: ProjectId,
    /// Rang parmi les niches du mur ; par défaut à la fin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// Niche complète : remplace celle de même identifiant, ou est remise au rang donné.
    pub niche: Niche,
}

pub struct NicheRestore;
impl CommandInfo for NicheRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "niche.restore";
    const SUMMARY_KEY: &'static str = "niche-restore-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "opening_out_of_wall",
        "opening_overlap",
        "niche_too_deep",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for NicheRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let undoing = ws.undoing();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) = locate(p, input.wall_id).ok_or_else(|| wall_not_found(input.wall_id))?;
        let id = input.niche.id;
        let existing = find(p, id);
        if existing.is_some_and(|(l, w, _)| (l, w) != (li, wi)) {
            return Err(invalid(Self::NAME, "/niche/id"));
        }
        // État d'avant, déjà accepté : le type du mur a pu changer depuis.
        if !undoing {
            check(
                Self::NAME,
                &p.levels[li].walls[wi],
                &p.wall_types,
                &input.niche,
            )?;
        }
        let w = &mut p.levels[li].walls[wi];
        let inverse = match existing.map(|e| e.2) {
            Some(k) => {
                let before = std::mem::replace(&mut w.niches[k], input.niche);
                Inverse::new(
                    Self::NAME,
                    RestoreInput {
                        doc: input.doc,
                        wall_id: input.wall_id,
                        index: Some(k),
                        niche: before,
                    },
                )
            }
            None => {
                let at = input.index.unwrap_or(usize::MAX).min(w.niches.len());
                w.niches.insert(at, input.niche);
                Inverse::new(
                    NicheDelete::NAME,
                    DeleteInput {
                        doc: input.doc,
                        niche_id: id,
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

// --- niche.list ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Seulement les niches de ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Seulement les niches de ce mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedNiche {
    pub niche_id: ProjectId,
    pub host_wall_id: ProjectId,
    pub level_id: ProjectId,
    pub side: WallSide,
    pub offset: f64,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
    pub depth: f64,
    /// Épaisseur de mur restant au fond de la niche, en mm.
    pub remaining: f64,
    /// Contour en plan du creux, dans le repère du niveau.
    pub outline: Vec<[f64; 2]>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub niches: Vec<ListedNiche>,
}

pub struct NicheList;
impl CommandInfo for NicheList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "niche.list";
    const SUMMARY_KEY: &'static str = "niche-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for NicheList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut niches = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            for w in l
                .walls
                .iter()
                .filter(|w| input.wall_id.is_none_or(|id| id == w.id))
            {
                for n in &w.niches {
                    niches.push(ListedNiche {
                        niche_id: n.id,
                        host_wall_id: w.id,
                        level_id: l.id,
                        side: n.side,
                        offset: n.offset,
                        width: n.width,
                        height: n.height,
                        sill: n.sill,
                        depth: n.depth,
                        remaining: thickness(w, &p.wall_types) - n.depth,
                        outline: plancraft_geom::niche_outline(w, &p.wall_types, n),
                    });
                }
            }
        }
        Ok(ListOutput { niches })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(NichePlace)?;
    reg.register_mutation(NicheUpdate)?;
    reg.register_mutation(NicheDelete)?;
    reg.register_mutation(NicheRestore)?;
    reg.register_query(NicheList)
}
