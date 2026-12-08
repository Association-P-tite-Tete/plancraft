//! Ouvertures : `door.place`, `opening.update`, `opening.delete`, `opening.list` (S03.4).
//!
//! Une ouverture est rangée dans son mur hôte, repérée par `offset` depuis l'extrémité de départ
//! de la ligne tracée : elle suit le mur (REQ-11) et disparaît avec lui. Le percement et le
//! logement d'une porte à galandage sont calculés à la lecture (`plancraft-geom`).

use plancraft_model::{
    HingeSide, Opening, OpeningKind, Project, ProjectId, Wall, WallSide, MIN_POCKET_WALL,
};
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

fn opening_not_found(id: ProjectId) -> CommandError {
    CommandError::new("opening_not_found")
        .param("opening_id", id.to_string())
        .at("/opening_id")
}

/// Niveau, mur et rang de l'ouverture `id`.
fn find(p: &Project, id: ProjectId) -> Option<(usize, usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.walls.iter().enumerate().find_map(|(wi, w)| {
            w.openings
                .iter()
                .position(|x| x.id == id)
                .map(|k| (li, wi, k))
        })
    })
}

/// Intervalle occupé le long du mur : tableau et, pour une porte à galandage, son logement.
fn footprint(o: &Opening) -> [f64; 2] {
    let [a, b] = o.span();
    match plancraft_geom::pocket_span(o) {
        Some([c, d]) => [a.min(c), b.max(d)],
        None => [a, b],
    }
}

/// Contrôle d'une ouverture dans son mur ; `skip` : rang de l'ouverture modifiée.
pub(crate) fn check(
    command: &str,
    w: &Wall,
    o: &Opening,
    skip: Option<usize>,
) -> Result<(), CommandError> {
    let pos = |v: f64| v.is_finite() && v > 0.0;
    if !(o.offset.is_finite() && o.offset >= 0.0) {
        return Err(invalid(command, "/offset"));
    }
    if !pos(o.width) {
        return Err(invalid(command, "/width"));
    }
    if !pos(o.height) {
        return Err(invalid(command, "/height"));
    }
    if !(o.frame.is_finite() && o.frame >= 0.0 && 2.0 * o.frame < o.width) {
        return Err(invalid(command, "/frame"));
    }
    if o.kind == OpeningKind::Pocket && w.thickness < MIN_POCKET_WALL {
        return Err(CommandError::new("wall_too_thin")
            .param("thickness", w.thickness)
            .param("minimum", MIN_POCKET_WALL)
            .at("/kind"));
    }
    out_of_wall(o, w.length())?;
    let [a, b] = footprint(o);
    for (k, other) in w.openings.iter().enumerate() {
        if Some(k) == skip {
            continue;
        }
        let [c, d] = footprint(other);
        if a < d - 1e-9 && c < b - 1e-9 {
            return Err(CommandError::new("opening_overlap")
                .param("opening_id", other.id.to_string())
                .at("/offset"));
        }
    }
    Ok(())
}

/// Ouverture (logement compris) hors de la longueur `len` du mur.
pub(crate) fn out_of_wall(o: &Opening, len: f64) -> Result<(), CommandError> {
    let [a, b] = footprint(o);
    if a < -1e-9 || b > len + 1e-9 {
        return Err(CommandError::new("opening_out_of_wall")
            .param("length", len)
            .at("/offset"));
    }
    Ok(())
}

// --- door.place ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    /// Document visé.
    pub doc: String,
    /// Mur hôte.
    pub wall_id: ProjectId,
    /// Distance en mm entre le départ du mur et le bord du tableau.
    pub offset: f64,
    /// Largeur de tableau en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: f64,
    /// Hauteur de tableau en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    /// `swing`, `double_swing`, `sliding_surface` ou `pocket`.
    pub kind: OpeningKind,
    /// Côté des paumelles ou du logement : `start` (défaut) ou `end`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hinge_side: Option<HingeSide>,
    /// Face vers laquelle la porte s'ouvre ou coulisse : `left` (défaut) ou `right`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens_to: Option<WallSide>,
    /// Huisserie en mm de chaque côté du tableau (défaut 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub frame: Option<f64>,
    /// Identifiant imposé (rejeu, annulation) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<ProjectId>,
    /// Rang parmi les ouvertures du mur (annulation) ; par défaut à la fin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PlaceOutput {
    pub opening_id: ProjectId,
    /// Passage libre en mm (largeur de tableau moins l'huisserie).
    pub clear_width: f64,
}

pub struct DoorPlace;
impl CommandInfo for DoorPlace {
    type Input = PlaceInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "door.place";
    const SUMMARY_KEY: &'static str = "door-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "opening_out_of_wall",
        "opening_overlap",
        "wall_too_thin",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for DoorPlace {
    fn run(
        &self,
        input: PlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        let id = match input.opening_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) = locate(p, input.wall_id).ok_or_else(|| wall_not_found(input.wall_id))?;
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/opening_id"));
        }
        let o = Opening {
            id,
            kind: input.kind,
            offset: input.offset,
            width: input.width,
            height: input.height,
            hinge_side: input.hinge_side.unwrap_or_default(),
            opens_to: input.opens_to.unwrap_or_default(),
            frame: input.frame.unwrap_or(0.0),
        };
        let w = &mut p.levels[li].walls[wi];
        check(Self::NAME, w, &o, None)?;
        let clear_width = o.clear_width();
        let at = input.index.unwrap_or(usize::MAX).min(w.openings.len());
        w.openings.insert(at, o);
        Ok(Done {
            output: PlaceOutput {
                opening_id: id,
                clear_width,
            },
            inverse: Inverse::new(
                OpeningDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    opening_id: id,
                },
            ),
        })
    }

    /// Identifiant enregistré : le rejeu recrée la même porte.
    fn recorded_input(&self, input: &Value, output: &PlaceOutput) -> Value {
        let mut v = input.clone();
        v["opening_id"] = serde_json::to_value(output.opening_id).expect("identifiant");
        v
    }
}

// --- opening.update --------------------------------------------------------------------------

/// Côté à inverser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Flip {
    /// Paumelles (ou logement) à l'autre bord du tableau.
    Hinge,
    /// Ouverture vers l'autre face du mur.
    Side,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    /// Ouverture à modifier.
    pub opening_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<OpeningKind>,
    /// Inverse le côté des paumelles (`hinge`) ou le côté d'ouverture (`side`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flip: Option<Flip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hinge_side: Option<HingeSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens_to: Option<WallSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub frame: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct UpdateOutput {
    pub opening_id: ProjectId,
}

pub struct OpeningUpdate;
impl CommandInfo for OpeningUpdate {
    type Input = UpdateInput;
    type Output = UpdateOutput;
    const NAME: &'static str = "opening.update";
    const SUMMARY_KEY: &'static str = "opening-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "opening_not_found",
        "opening_out_of_wall",
        "opening_overlap",
        "wall_too_thin",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for OpeningUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<UpdateOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi, k) =
            find(p, input.opening_id).ok_or_else(|| opening_not_found(input.opening_id))?;
        let w = &mut p.levels[li].walls[wi];
        let before = w.openings[k].clone();
        let mut o = before.clone();
        o.offset = input.offset.unwrap_or(o.offset);
        o.width = input.width.unwrap_or(o.width);
        o.height = input.height.unwrap_or(o.height);
        o.kind = input.kind.unwrap_or(o.kind);
        o.hinge_side = input.hinge_side.unwrap_or(o.hinge_side);
        o.opens_to = input.opens_to.unwrap_or(o.opens_to);
        o.frame = input.frame.unwrap_or(o.frame);
        match input.flip {
            Some(Flip::Hinge) => {
                o.hinge_side = match o.hinge_side {
                    HingeSide::Start => HingeSide::End,
                    HingeSide::End => HingeSide::Start,
                }
            }
            Some(Flip::Side) => {
                o.opens_to = match o.opens_to {
                    WallSide::Left => WallSide::Right,
                    WallSide::Right => WallSide::Left,
                }
            }
            None => {}
        }
        check(Self::NAME, w, &o, Some(k))?;
        w.openings[k] = o;
        Ok(Done {
            output: UpdateOutput {
                opening_id: before.id,
            },
            inverse: Inverse::new(
                Self::NAME,
                UpdateInput {
                    doc: input.doc,
                    opening_id: before.id,
                    offset: Some(before.offset),
                    width: Some(before.width),
                    height: Some(before.height),
                    kind: Some(before.kind),
                    flip: None,
                    hinge_side: Some(before.hinge_side),
                    opens_to: Some(before.opens_to),
                    frame: Some(before.frame),
                },
            ),
        })
    }
}

// --- opening.delete --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Ouverture à retirer.
    pub opening_id: ProjectId,
}

pub struct OpeningDelete;
impl CommandInfo for OpeningDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "opening.delete";
    const SUMMARY_KEY: &'static str = "opening-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "opening_not_found"];
}

impl Mutation<Workspace> for OpeningDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi, k) =
            find(p, input.opening_id).ok_or_else(|| opening_not_found(input.opening_id))?;
        let w = &mut p.levels[li].walls[wi];
        let o = w.openings.remove(k);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                DoorPlace::NAME,
                PlaceInput {
                    doc: input.doc,
                    wall_id: w.id,
                    offset: o.offset,
                    width: o.width,
                    height: o.height,
                    kind: o.kind,
                    hinge_side: Some(o.hinge_side),
                    opens_to: Some(o.opens_to),
                    frame: Some(o.frame),
                    opening_id: Some(o.id),
                    index: Some(k),
                },
            ),
        })
    }
}

// --- opening.list ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Seulement les ouvertures de ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Seulement les ouvertures de ce mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedOpening {
    pub opening_id: ProjectId,
    pub host_wall_id: ProjectId,
    pub level_id: ProjectId,
    pub kind: OpeningKind,
    pub offset: f64,
    /// Largeur de tableau en mm.
    pub width: f64,
    /// Hauteur de tableau en mm.
    pub height: f64,
    pub hinge_side: HingeSide,
    pub opens_to: WallSide,
    pub frame: f64,
    /// Passage libre en mm (REQ-06).
    pub clear_width: f64,
    /// Largeur d'un vantail en mm (rayon du débattement d'une porte battante).
    pub leaf_width: f64,
    /// Logement d'une porte à galandage dans le mur (REQ-07).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pocket: Option<Vec<[f64; 2]>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub openings: Vec<ListedOpening>,
}

pub struct OpeningList;
impl CommandInfo for OpeningList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "opening.list";
    const SUMMARY_KEY: &'static str = "opening-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for OpeningList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut openings = Vec::new();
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
                for o in &w.openings {
                    openings.push(ListedOpening {
                        opening_id: o.id,
                        host_wall_id: w.id,
                        level_id: l.id,
                        kind: o.kind,
                        offset: o.offset,
                        width: o.width,
                        height: o.height,
                        hinge_side: o.hinge_side,
                        opens_to: o.opens_to,
                        frame: o.frame,
                        clear_width: o.clear_width(),
                        leaf_width: o.leaf_width(),
                        pocket: plancraft_geom::pocket_outline(w, &p.wall_types, o),
                    });
                }
            }
        }
        Ok(ListOutput { openings })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(DoorPlace)?;
    reg.register_mutation(OpeningUpdate)?;
    reg.register_mutation(OpeningDelete)?;
    reg.register_query(OpeningList)
}
