//! Ouvertures : `door.place` (S03.4), `window.place` (S03.5), `opening.free.place` (S03.6),
//! `opening.update`, `opening.delete`, `opening.restore`, `opening.list`.
//!
//! Une ouverture est rangée dans son mur hôte, repérée par `offset` depuis l'extrémité de départ
//! de la ligne tracée : elle suit le mur (REQ-11) et disparaît avec lui. Le percement et le
//! logement d'une porte à galandage sont calculés à la lecture (`plancraft-geom`).

use plancraft_model::{
    Arch, HingeSide, Lintel, Opening, OpeningKind, Project, ProjectId, Shutter, ShutterBox, Wall,
    WallSide, WallType, WindowSetting, MIN_POCKET_WALL,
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

pub(crate) fn opening_not_found(id: ProjectId) -> CommandError {
    CommandError::new("opening_not_found")
        .param("opening_id", id.to_string())
        .at("/opening_id")
}

/// Niveau, mur et rang de l'ouverture `id`.
pub(crate) fn find(p: &Project, id: ProjectId) -> Option<(usize, usize, usize)> {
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
pub(crate) fn footprint(o: &Opening) -> [f64; 2] {
    let [a, b] = o.span();
    match plancraft_geom::pocket_span(o) {
        Some([c, d]) => [a.min(c), b.max(d)],
        None => [a, b],
    }
}

/// Hauteur du mur au droit de l'ouverture `o` : la sienne, ou jusqu'au toit de la lucarne pendante
/// qui le prolonge (S15.6).
pub(crate) fn height_at(p: &Project, li: usize, wi: usize, o: &Opening) -> f64 {
    let (level, w) = (&p.levels[li], &p.levels[li].walls[wi]);
    if o.top()
        .max(o.head_height() + o.lintel.map_or(0.0, |l| l.height))
        <= w.height
    {
        return w.height;
    }
    let reach = |p: &Project, level: &plancraft_model::Level| {
        let rises = crate::wall_roof::rises(p, level, w.id);
        crate::wall_roof::height_over(level.elevation, w, &rises, o.span())
    };
    let height = reach(p, level);
    let follows = |r: &plancraft_model::Roof| r.dormers.iter().any(|d| d.height_follows_bay);
    if o.top() <= height || !level.roofs.iter().any(follows) {
        return height;
    }
    // Une lucarne dont la hauteur suit la fenêtre monte avec elle, tant qu'elle tient dans le toit.
    let mut grown = level.clone();
    grown.walls[wi].openings.retain(|x| x.id != o.id);
    grown.walls[wi].openings.push(o.clone());
    match crate::roof::fit_dormers(p, &mut grown) {
        true => reach(p, &grown).max(height),
        false => height,
    }
}

/// Refuse une baie qui monte dans une lucarne pendante et que cacherait une de ses joues (#761), sauf
/// si elle ne l'est pas plus que la baie d'avant.
pub(crate) fn between_cheeks(
    types: &[WallType],
    cheeks: &[crate::wall_roof::Cheeks],
    w: &Wall,
    o: &Opening,
    before: Option<&Opening>,
) -> Result<(), CommandError> {
    match crate::wall_roof::cut_by_cheek(types, cheeks, w, o, before.map(|b| (cheeks, b))) {
        Some(id) => Err(CommandError::new("bay_out_of_dormer").param("dormer_id", id.to_string())),
        None => Ok(()),
    }
}

/// Haut de ce que l'ouverture occupe dans le mur, comme à la pose ([`too_high`], [`above_wall`]) :
/// coffre extérieur d'une fenêtre et linteau d'une ouverture libre compris.
pub(crate) fn occupied_top(o: &Opening) -> f64 {
    if o.kind.is_window() {
        o.top()
    } else if o.kind.is_free() {
        o.head_height() + o.lintel.map_or(0.0, |l| l.height)
    } else {
        o.head_height()
    }
}

/// Contrôle d'une ouverture dans son mur ; `skip` : rang de l'ouverture modifiée ; `height` :
/// hauteur du mur à son droit ([`height_at`]).
pub(crate) fn check(
    command: &str,
    w: &Wall,
    o: &Opening,
    skip: Option<usize>,
    height: f64,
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
    if !(o.sill.is_finite() && o.sill >= 0.0) {
        return Err(invalid(command, "/sill"));
    }
    if let Some(sh) = o.shutter {
        let fits = match sh.box_side {
            ShutterBox::Inside => sh.box_height < o.height,
            ShutterBox::Outside => true,
        };
        if !(pos(sh.box_height) && fits) {
            return Err(invalid(command, "/shutter/box_height"));
        }
    }
    if let Some(a) = o.arch {
        if !(pos(a.rise) && a.rise <= o.width / 2.0 + 1e-9 && a.rise <= o.height + 1e-9) {
            return Err(invalid(command, "/arch/rise"));
        }
    }
    if let Some(l) = o.lintel {
        if !pos(l.height) {
            return Err(invalid(command, "/lintel/height"));
        }
        if !(l.bearing.is_finite() && l.bearing >= 0.0) {
            return Err(invalid(command, "/lintel/bearing"));
        }
    }
    if o.kind.is_window() {
        too_high(o, height)?;
    }
    if o.kind.is_free() {
        above_wall(o, w, height)?;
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
    crate::niche::clear_of_niches(w, o.span(), [o.sill, o.top()], None)
}

/// Fenêtre (linteau, coffre extérieur compris) plus haute que le mur (S03.5/REQ-06).
pub(crate) fn too_high(o: &Opening, wall_height: f64) -> Result<(), CommandError> {
    let top = occupied_top(o);
    if o.kind.is_window() && top > wall_height + 1e-9 {
        return Err(CommandError::new("opening_too_high")
            .param("head_height", top)
            .param("wall_height", wall_height)
            .at("/height"));
    }
    Ok(())
}

/// Ouverture libre, linteau compris, plus haute que le mur (S03.6/REQ-06).
pub(crate) fn above_wall(o: &Opening, w: &Wall, wall_height: f64) -> Result<(), CommandError> {
    let top = occupied_top(o);
    if o.kind.is_free() && top > wall_height + 1e-9 {
        return Err(CommandError::new("opening_out_of_wall")
            .param("length", w.length())
            .param("head_height", top)
            .param("wall_height", wall_height)
            .at("/height"));
    }
    Ok(())
}

/// Le type doit rester de la même famille (porte ou fenêtre) que la commande qui l'a posé.
fn same_family(command: &str, kind: OpeningKind, like: OpeningKind) -> Result<(), CommandError> {
    if kind.is_window() != like.is_window() || kind.is_free() != like.is_free() {
        return Err(invalid(command, "/kind"));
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
    /// `swing`, `double_swing`, `sliding_surface` ou `pocket` (types de portes).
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
        "bay_out_of_dormer",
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
            sill: 0.0,
            shutter: None,
            setting: None,
            arch: None,
            lintel: None,
        };
        same_family(Self::NAME, o.kind, OpeningKind::Swing)?;
        let level = &p.levels[li];
        between_cheeks(
            &p.wall_types,
            &crate::wall_roof::cheeks(p, level),
            &level.walls[wi],
            &o,
            None,
        )?;
        let height = height_at(p, li, wi, &o);
        let w = &mut p.levels[li].walls[wi];
        check(Self::NAME, w, &o, None, height)?;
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

// --- window.place ----------------------------------------------------------------------------

/// Allège par défaut d'une fenêtre, en mm.
pub const DEFAULT_SILL: f64 = 950.0;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WindowInput {
    /// Document visé.
    pub doc: String,
    /// Mur hôte.
    pub wall_id: ProjectId,
    /// Distance en mm entre le départ du mur et le bord du tableau.
    pub offset: f64,
    /// Largeur de tableau en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: f64,
    /// Hauteur de baie en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    /// Allège en mm depuis le plancher fini (défaut 950 ; forcée à 0 pour une porte-fenêtre).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub sill: Option<f64>,
    /// `single`, `double`, `tilt_turn`, `sliding`, `fixed` ou `french_door`.
    pub kind: OpeningKind,
    /// Volet roulant : `{kind: "roller", box: "inside" | "outside", box_height}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutter: Option<Shutter>,
    /// Menuiserie au nu intérieur (`inner`), extérieur (`outer`) ou en tableau (`middle`, défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<WindowSetting>,
    /// Côté des paumelles d'une fenêtre à un vantail : `start` (défaut) ou `end`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hinge_side: Option<HingeSide>,
    /// Face vers laquelle les vantaux s'ouvrent : `left` (défaut, l'intérieur) ou `right`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens_to: Option<WallSide>,
    /// Dormant en mm de chaque côté du tableau (défaut 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub frame: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct WindowOutput {
    pub opening_id: ProjectId,
    /// Hauteur du linteau en mm : allège plus hauteur de baie.
    pub head_height: f64,
}

pub struct WindowPlace;
impl CommandInfo for WindowPlace {
    type Input = WindowInput;
    type Output = WindowOutput;
    const NAME: &'static str = "window.place";
    const SUMMARY_KEY: &'static str = "window-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "bay_out_of_dormer",
        "opening_out_of_wall",
        "opening_overlap",
        "opening_too_high",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for WindowPlace {
    fn run(
        &self,
        input: WindowInput,
        ws: &mut Workspace,
    ) -> Result<Done<WindowOutput>, CommandError> {
        same_family(Self::NAME, input.kind, OpeningKind::Single)?;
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
            // Porte-fenêtre : allège nulle quelle que soit l'entrée (REQ-04).
            sill: if input.kind == OpeningKind::FrenchDoor {
                0.0
            } else {
                input.sill.unwrap_or(DEFAULT_SILL)
            },
            shutter: input.shutter,
            setting: Some(input.setting.unwrap_or_default()),
            arch: None,
            lintel: None,
        };
        let level = &p.levels[li];
        between_cheeks(
            &p.wall_types,
            &crate::wall_roof::cheeks(p, level),
            &level.walls[wi],
            &o,
            None,
        )?;
        let height = height_at(p, li, wi, &o);
        let w = &mut p.levels[li].walls[wi];
        check(Self::NAME, w, &o, None, height)?;
        let head_height = o.head_height();
        w.openings.push(o);
        Ok(Done {
            output: WindowOutput {
                opening_id: id,
                head_height,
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

    /// Identifiant enregistré : le rejeu recrée la même fenêtre.
    fn recorded_input(&self, input: &Value, output: &WindowOutput) -> Value {
        let mut v = input.clone();
        v["opening_id"] = serde_json::to_value(output.opening_id).expect("identifiant");
        v
    }
}

// --- opening.free.place ----------------------------------------------------------------------

/// Forme d'une ouverture libre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// Rectangulaire.
    #[default]
    Rect,
    /// Haut cintré (arc de cercle).
    Arch,
}

/// Linteau demandé : hauteur et appui de chaque côté, en mm.
pub type LintelInput = Lintel;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FreeInput {
    /// Document visé.
    pub doc: String,
    /// Mur hôte.
    pub wall_id: ProjectId,
    /// Distance en mm entre le départ du mur et le bord du tableau.
    pub offset: f64,
    /// Largeur en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: f64,
    /// Hauteur en mm jusqu'au sommet (clé d'un haut cintré).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    /// Allège en mm depuis le plancher fini (défaut 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub sill: Option<f64>,
    /// `rect` (défaut) ou `arch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    /// Flèche du haut cintré en mm (défaut : demi-largeur, plein cintre).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub arch_rise: Option<f64>,
    /// Linteau dessiné en coupe et en élévation : `{height, bearing}` en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lintel: Option<LintelInput>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FreeOutput {
    pub opening_id: ProjectId,
    /// Surface de la baie en m² (déduite des surfaces de mur).
    pub area_m2: f64,
}

pub struct OpeningFreePlace;
impl CommandInfo for OpeningFreePlace {
    type Input = FreeInput;
    type Output = FreeOutput;
    const NAME: &'static str = "opening.free.place";
    const SUMMARY_KEY: &'static str = "opening-free-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "bay_out_of_dormer",
        "opening_out_of_wall",
        "opening_overlap",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for OpeningFreePlace {
    fn run(&self, input: FreeInput, ws: &mut Workspace) -> Result<Done<FreeOutput>, CommandError> {
        if input.arch_rise.is_some() && input.shape != Some(Shape::Arch) {
            return Err(invalid(Self::NAME, "/arch_rise"));
        }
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
            kind: OpeningKind::Free,
            offset: input.offset,
            width: input.width,
            height: input.height,
            hinge_side: HingeSide::default(),
            opens_to: WallSide::default(),
            frame: 0.0,
            sill: input.sill.unwrap_or(0.0),
            shutter: None,
            setting: None,
            arch: match input.shape.unwrap_or_default() {
                Shape::Rect => None,
                Shape::Arch => Some(Arch {
                    rise: input.arch_rise.unwrap_or(input.width / 2.0),
                }),
            },
            lintel: input.lintel,
        };
        let level = &p.levels[li];
        between_cheeks(
            &p.wall_types,
            &crate::wall_roof::cheeks(p, level),
            &level.walls[wi],
            &o,
            None,
        )?;
        let height = height_at(p, li, wi, &o);
        let w = &mut p.levels[li].walls[wi];
        check(Self::NAME, w, &o, None, height)?;
        let area_m2 = o.face_area() / 1e6;
        w.openings.push(o);
        Ok(Done {
            output: FreeOutput {
                opening_id: id,
                area_m2,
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

    /// Identifiant enregistré : le rejeu recrée la même ouverture.
    fn recorded_input(&self, input: &Value, output: &FreeOutput) -> Value {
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
    /// Allège en mm (fenêtres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub sill: Option<f64>,
    /// Volet roulant à poser ou à changer (fenêtres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutter: Option<Shutter>,
    /// `true` : retire le volet roulant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_shutter: Option<bool>,
    /// Position de la menuiserie (fenêtres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<WindowSetting>,
    /// Forme d'une ouverture libre : `rect` ou `arch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    /// Flèche du haut cintré en mm (ouvertures libres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub arch_rise: Option<f64>,
    /// Linteau à poser ou à changer (ouvertures libres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lintel: Option<LintelInput>,
    /// `true` : retire le linteau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_lintel: Option<bool>,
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
        "bay_out_of_dormer",
        "opening_out_of_wall",
        "opening_overlap",
        "opening_too_high",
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
        let before = p.levels[li].walls[wi].openings[k].clone();
        let mut o = before.clone();
        o.offset = input.offset.unwrap_or(o.offset);
        o.width = input.width.unwrap_or(o.width);
        o.height = input.height.unwrap_or(o.height);
        o.kind = input.kind.unwrap_or(o.kind);
        o.hinge_side = input.hinge_side.unwrap_or(o.hinge_side);
        o.opens_to = input.opens_to.unwrap_or(o.opens_to);
        o.frame = input.frame.unwrap_or(o.frame);
        same_family(Self::NAME, o.kind, before.kind)?;
        if o.kind.is_window() {
            o.sill = input.sill.unwrap_or(o.sill);
            if input.shutter.is_some() {
                o.shutter = input.shutter;
            }
            if input.remove_shutter == Some(true) {
                o.shutter = None;
            }
            o.setting = input.setting.or(o.setting);
            if o.kind == OpeningKind::FrenchDoor {
                o.sill = 0.0;
            }
        } else if o.kind.is_free() {
            if input.shutter.is_some() || input.setting.is_some() {
                return Err(invalid(Self::NAME, "/shutter"));
            }
            o.sill = input.sill.unwrap_or(o.sill);
            match input.shape {
                Some(Shape::Rect) => o.arch = None,
                Some(Shape::Arch) => {
                    o.arch = Some(Arch {
                        rise: input
                            .arch_rise
                            .or(o.arch.map(|a| a.rise))
                            .unwrap_or(o.width / 2.0),
                    })
                }
                None => {
                    if let (Some(r), Some(a)) = (input.arch_rise, o.arch.as_mut()) {
                        a.rise = r;
                    } else if input.arch_rise.is_some() {
                        return Err(invalid(Self::NAME, "/arch_rise"));
                    }
                }
            }
            if input.lintel.is_some() {
                o.lintel = input.lintel;
            }
            if input.remove_lintel == Some(true) {
                o.lintel = None;
            }
        } else if input.sill.is_some()
            || input.shutter.is_some()
            || input.setting.is_some()
            || input.shape.is_some()
            || input.arch_rise.is_some()
            || input.lintel.is_some()
        {
            return Err(invalid(Self::NAME, "/sill"));
        }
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
        let level = &p.levels[li];
        let w = &level.walls[wi];
        between_cheeks(
            &p.wall_types,
            &crate::wall_roof::cheeks(p, level),
            w,
            &o,
            w.openings.get(k),
        )?;
        let height = height_at(p, li, wi, &o);
        let w = &mut p.levels[li].walls[wi];
        check(Self::NAME, w, &o, Some(k), height)?;
        w.openings[k] = o;
        Ok(Done {
            output: UpdateOutput {
                opening_id: before.id,
            },
            inverse: Inverse::new(
                OpeningRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    wall_id: w.id,
                    index: Some(k),
                    opening: before,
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
                OpeningRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    wall_id: w.id,
                    index: Some(k),
                    opening: o,
                },
            ),
        })
    }
}

// --- opening.restore -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Mur hôte.
    pub wall_id: ProjectId,
    /// Rang parmi les ouvertures du mur ; par défaut à la fin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// Ouverture complète : remplace celle de même identifiant, ou est remise au rang donné.
    pub opening: Opening,
}

pub struct OpeningRestore;
impl CommandInfo for OpeningRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "opening.restore";
    const SUMMARY_KEY: &'static str = "opening-restore-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "bay_out_of_dormer",
        "opening_out_of_wall",
        "opening_overlap",
        "opening_too_high",
        "wall_too_thin",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for OpeningRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let undoing = ws.undoing();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) = locate(p, input.wall_id).ok_or_else(|| wall_not_found(input.wall_id))?;
        let id = input.opening.id;
        let existing = find(p, id);
        if existing.is_some_and(|(l, w, _)| (l, w) != (li, wi)) {
            return Err(invalid(Self::NAME, "/opening/id"));
        }
        if !undoing {
            let level = &p.levels[li];
            between_cheeks(
                &p.wall_types,
                &crate::wall_roof::cheeks(p, level),
                &level.walls[wi],
                &input.opening,
                existing.map(|(l, w, k)| &p.levels[l].walls[w].openings[k]),
            )?;
        }
        let height = height_at(p, li, wi, &input.opening);
        let w = &mut p.levels[li].walls[wi];
        let k = existing.map(|e| e.2);
        // État d'avant, déjà accepté : son mur ou sa lucarne ont pu changer depuis (S15.6).
        if !undoing {
            check(Self::NAME, w, &input.opening, k, height)?;
        }
        let inverse = match k {
            Some(k) => {
                let before = std::mem::replace(&mut w.openings[k], input.opening);
                Inverse::new(
                    Self::NAME,
                    RestoreInput {
                        doc: input.doc,
                        wall_id: input.wall_id,
                        index: Some(k),
                        opening: before,
                    },
                )
            }
            None => {
                let at = input.index.unwrap_or(usize::MAX).min(w.openings.len());
                w.openings.insert(at, input.opening);
                Inverse::new(
                    OpeningDelete::NAME,
                    DeleteInput {
                        doc: input.doc,
                        opening_id: id,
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
    /// Allège en mm (0 pour une porte).
    pub sill: f64,
    /// Hauteur du linteau en mm (allège + hauteur).
    pub head_height: f64,
    /// Hauteur de baie visible en mm (moins un coffre de volet intérieur).
    pub visible_height: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shutter: Option<Shutter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setting: Option<WindowSetting>,
    /// Contour en plan de la menuiserie d'une fenêtre, à sa position dans le mur (S03.5/REQ-09).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_outline: Option<Vec<[f64; 2]>>,
    /// Haut cintré (ouvertures libres).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arch: Option<Arch>,
    /// Linteau (ouvertures libres).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lintel: Option<Lintel>,
    /// Longueur du linteau en mm, appuis compris.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lintel_length: Option<f64>,
    /// Surface de la baie en m².
    pub area_m2: f64,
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
                        sill: o.sill,
                        head_height: o.head_height(),
                        visible_height: o.visible_height(),
                        shutter: o.shutter,
                        setting: o.setting,
                        window_outline: plancraft_geom::window_outline(w, &p.wall_types, o),
                        arch: o.arch,
                        lintel: o.lintel,
                        lintel_length: o.lintel_span().map(|[a, b]| b - a),
                        area_m2: o.face_area() / 1e6,
                    });
                }
            }
        }
        Ok(ListOutput { openings })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(DoorPlace)?;
    reg.register_mutation(WindowPlace)?;
    reg.register_mutation(OpeningFreePlace)?;
    reg.register_mutation(OpeningUpdate)?;
    reg.register_mutation(OpeningDelete)?;
    reg.register_mutation(OpeningRestore)?;
    reg.register_query(OpeningList)?;
    crate::opening_handles::register(reg)?;
    crate::niche::register(reg)
}
