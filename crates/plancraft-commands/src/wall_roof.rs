//! Murs qui suivent la toiture (S03.10) : `wall.attach_to_roof`, `wall.detach_from_roof`,
//! `wall.roof_outline`, `wall.roof_links.restore`.
//!
//! Un mur attaché garde sa hauteur propre dans le modèle ; son contour (haut découpé par la
//! sous-face des pans, ou élevé jusqu'à elle) est recalculé à chaque lecture depuis la toiture,
//! donc suit tout changement de pente ou de hauteur (REQ-03). Un lien vers un mur ou une
//! toiture supprimés est ignoré.

use plancraft_geom::roof::{self as roof_geom, RoofGeometry, WallRise};
use plancraft_geom::wall_roof;
use plancraft_model::{
    Dormer, DormerPlacement, Level, Opening, Project, ProjectId, RoofAttachment, Wall, WallSide,
    WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

fn wall_not_found(id: ProjectId, at: String) -> CommandError {
    CommandError::new("wall_not_found")
        .param("wall_id", id.to_string())
        .at(at)
}

fn find_wall(p: &Project, id: ProjectId) -> Option<(usize, &Wall)> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.walls.iter().find(|w| w.id == id).map(|w| (li, w)))
}

/// Géométrie de la toiture `id`, où qu'elle soit posée.
fn roof_by_id(p: &Project, id: ProjectId) -> Option<RoofGeometry> {
    p.levels.iter().find_map(|l| {
        l.roofs
            .iter()
            .find(|r| r.id == id)
            .and_then(|r| roof_geom::compute(p, l, r).ok())
    })
}

/// Toiture suivie par le mur `wall_id` du niveau `level`, si elle existe encore.
pub fn attached_roof(p: &Project, level: &Level, wall_id: ProjectId) -> Option<RoofGeometry> {
    level
        .roof_attachments
        .iter()
        .find(|a| a.wall_id == wall_id)
        .and_then(|a| roof_by_id(p, a.roof_id))
}

/// Contour `[t, z]` du mur attaché (ou `None` s'il n'est pas attaché ou plus couvert).
pub fn outline(p: &Project, level: &Level, w: &Wall) -> Option<Vec<[f64; 2]>> {
    let g = attached_roof(p, level, w.id)?;
    wall_roof::covered(w, &g).then(|| wall_roof::outline(level, w, &g))
}

/// Prolongements du mur jusqu'à ses lucarnes pendantes (S15.6).
pub fn rises(p: &Project, level: &Level, wall_id: ProjectId) -> Vec<WallRise> {
    let mut all = roof_geom::level_rises(p, level);
    all.retain(|r| r.wall_id == wall_id);
    all
}

/// Hauteur jusqu'où monte le mur, depuis le plancher, au droit d'une baie : sa hauteur propre, ou
/// le toit de la lucarne pendante qui le prolonge.
pub fn height_over(elevation: f64, w: &Wall, rises: &[WallRise], span: [f64; 2]) -> f64 {
    rises
        .iter()
        .filter(|r| r.wall_id == w.id)
        .filter_map(|r| r.top_over(span))
        .map(|z| z - elevation)
        .fold(w.height, f64::max)
}

/// Joues épaisses (#761) d'une lucarne pendante : ce qui peut passer devant une baie de sa façade.
#[derive(Debug, Clone)]
pub struct Cheeks {
    dormer_id: ProjectId,
    /// Milieu du pied de la façade, et direction de celle-ci, en plan.
    at: [f64; 2],
    along: [f64; 2],
    /// Demi-largeur de la façade, et demi-passage entre les joues, en mm.
    half: f64,
    clear: f64,
}

/// Joues épaisses des lucarnes pendantes du niveau.
pub fn cheeks(p: &Project, level: &Level) -> Vec<Cheeks> {
    let thick = |d: &&Dormer| {
        d.placement == DormerPlacement::Hanging && roof_geom::thicknesses(d)[2].is_some()
    };
    let roofs = level
        .roofs
        .iter()
        .filter(|r| r.dormers.iter().any(|d| thick(&d)));
    roofs
        .filter_map(|r| Some((r, roof_geom::compute(p, level, r).ok()?)))
        .flat_map(|(r, g)| {
            let of = |d: &Dormer| {
                Some(Cheeks {
                    dormer_id: d.id,
                    at: d.position,
                    along: g.outline.get(d.plane as usize)?.frame().0,
                    half: d.width / 2.0,
                    clear: roof_geom::clear_half(d),
                })
            };
            r.dormers
                .iter()
                .filter(thick)
                .filter_map(of)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Lucarne dont une joue passerait devant la baie `o` du mur `w`, qui monte au-dessus de lui, et
/// largeur de baie qu'elle cache, en mm. Une cloison qui part de la façade n'est pas concernée.
fn cheek_over(
    types: &[WallType],
    cheeks: &[Cheeks],
    w: &Wall,
    o: &Opening,
) -> Option<(ProjectId, f64)> {
    if o.top() <= w.height + 1e-6 {
        return None;
    }
    let f = plancraft_geom::WallFrame::of(w, types);
    let [a, b] = o.span();
    cheeks.iter().find_map(|c| {
        let (o, q) = (f.at(0.0, 0.0), c.at);
        let along = |v: [f64; 2]| (q[0] - o[0]) * v[0] + (q[1] - o[1]) * v[1];
        let (at, away) = (along(f.d), along(f.n));
        let hidden = (at - c.clear - a).max(0.0) + (b - at - c.clear).max(0.0);
        let over = (f.d[0] * c.along[0] + f.d[1] * c.along[1]).abs() > PARALLEL
            && (f.lo - ON_WALL..=f.hi + ON_WALL).contains(&away)
            && ((a + b) / 2.0 - at).abs() <= c.half
            && hidden > 1e-6;
        over.then_some((c.dormer_id, hidden))
    })
}

/// Lucarne dont une joue cache la baie `o`, ou la cache plus que `before` : son état d'avant, avec
/// les joues d'avant. Une baie déjà un peu cachée se modifie donc encore.
pub fn cut_by_cheek(
    types: &[WallType],
    cheeks: &[Cheeks],
    w: &Wall,
    o: &Opening,
    before: Option<(&[Cheeks], &Opening)>,
) -> Option<ProjectId> {
    let (id, hidden) = cheek_over(types, cheeks, w, o)?;
    let was = before.and_then(|(cheeks, o)| cheek_over(types, cheeks, w, o));
    (hidden > was.map_or(0.0, |(_, h)| h) + 1e-6).then_some(id)
}

/// Cosinus de l'angle sous lequel un mur longe la façade d'une lucarne : 45°, à mi-chemin d'une
/// cloison perpendiculaire.
const PARALLEL: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Écart, en mm, entre la façade d'une lucarne pendante et son mur.
const ON_WALL: f64 = 5.0;

/// Hauteur dessinée du mur au droit d'une baie, depuis le plancher : celle de [`height_over`], ou
/// plus haut le pignon qui le prolonge et la toiture qu'il suit, pris au plus bas des deux bouts de
/// la baie. `roofs` : toitures du niveau.
pub fn drawn_height(
    p: &Project,
    level: &Level,
    w: &Wall,
    roofs: &[RoofGeometry],
    span: [f64; 2],
) -> f64 {
    let gables: Vec<_> = roofs
        .iter()
        .flat_map(|g| &g.gables)
        .filter(|g| g.wall_id == w.id)
        .collect();
    let followed = attached_roof(p, level, w.id).filter(|g| wall_roof::covered(w, g));
    let top = |t: f64| {
        let gable = gables.iter().map(|g| g.top_at(t));
        let roof = followed.iter().map(|g| wall_roof::top_at(level, w, g, t));
        gable.chain(roof).fold(f64::MIN, f64::max) - level.elevation
    };
    roofs
        .iter()
        .map(|g| height_over(level.elevation, w, &g.rises, span))
        .fold(w.height, f64::max)
        .max(top(span[0]).min(top(span[1])))
}

/// Toitures posées sur le niveau, calculées.
pub fn level_roofs(p: &Project, level: &Level) -> Vec<RoofGeometry> {
    let roofs = level.roofs.iter();
    roofs
        .filter_map(|r| roof_geom::compute(p, level, r).ok())
        .collect()
}

/// Ce que la toiture ajoute à la face extérieure du mur : pignon sous le rampant, et suite du mur
/// au-dessus d'un pan plus bas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prolonged {
    /// Face extérieure ; `None` si aucune rive ne longe le mur.
    pub outer: Option<WallSide>,
    /// Surface ajoutée, en mm².
    pub area: f64,
}

/// Prolongement du mur `w` par les toitures `roofs` de son niveau. Le pignon d'un mur attaché est
/// déjà dans son contour ([`outline`]).
pub fn prolonged(p: &Project, level: &Level, w: &Wall, roofs: &[RoofGeometry]) -> Prolonged {
    let mut out = Prolonged {
        outer: None,
        area: 0.0,
    };
    for g in roofs {
        let mut add = |piece, area| {
            out.outer = out.outer.or_else(|| g.outer_side(piece));
            out.area += area;
        };
        let mine = |x: &&roof_geom::Gable| x.wall_id == w.id;
        for x in g.gables.iter().filter(mine) {
            if outline(p, level, w).is_none() {
                add(x, wall_roof::area(&x.outline));
            }
        }
        for x in g.flanks.iter().filter(|x| x.wall && !x.taken) {
            if x.piece.wall_id == w.id {
                add(&x.piece, x.seen_area());
            }
        }
    }
    out
}

/// Surface d'une face du mur en mm², contour découpé et prolongements compris (REQ-05), sans ce que
/// [`prolonged`] ajoute à la seule face extérieure.
pub fn face_area(p: &Project, level: &Level, w: &Wall) -> f64 {
    let own = outline(p, level, w).map_or(w.length() * w.height, |o| wall_roof::area(&o));
    let roof = attached_roof(p, level, w.id).filter(|g| wall_roof::covered(w, g));
    let raised: f64 = rises(p, level, w.id)
        .iter()
        .map(|r| {
            // Bande sous la toiture, déjà comptée quand le mur la suit.
            let [a, b] = r.span();
            let counted = roof.as_ref().map_or(0.0, |g| {
                (wall_roof::top_at(level, w, g, (a + b) / 2.0) - r.base).max(0.0) * (b - a)
            });
            (wall_roof::area(&r.outline) - counted).max(0.0)
        })
        .sum();
    own + raised
}

/// Toiture qui couvre le mur : celle demandée, sinon la première qui le couvre (son niveau
/// d'abord).
fn covering(p: &Project, li: usize, w: &Wall, roof_id: Option<ProjectId>) -> Option<RoofGeometry> {
    if let Some(id) = roof_id {
        return roof_by_id(p, id).filter(|g| wall_roof::covered(w, g));
    }
    let order = std::iter::once(li).chain((0..p.levels.len()).filter(|&k| k != li));
    for k in order {
        let l = &p.levels[k];
        for r in &l.roofs {
            if let Ok(g) = roof_geom::compute(p, l, r) {
                if wall_roof::covered(w, &g) {
                    return Some(g);
                }
            }
        }
    }
    None
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LevelLinks {
    pub level_id: ProjectId,
    pub attachments: Vec<RoofAttachment>,
}

/// Liens de tous les niveaux touchés, pour l'annulation.
fn snapshot(p: &Project, levels: &[usize]) -> Vec<LevelLinks> {
    levels
        .iter()
        .map(|&li| LevelLinks {
            level_id: p.levels[li].id,
            attachments: p.levels[li].roof_attachments.clone(),
        })
        .collect()
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AttachedWall {
    pub wall_id: ProjectId,
    pub roof_id: ProjectId,
    /// Contour du mur dans son plan `[t, z]` (t le long du tracé, z altitude absolue), mm.
    pub outline: Vec<[f64; 2]>,
    /// Surface d'une face en mm².
    pub area_mm2: f64,
    /// Altitude du point le plus haut du mur.
    pub top_mm: f64,
}

fn attached(level: &Level, w: &Wall, g: &RoofGeometry) -> AttachedWall {
    let o = wall_roof::outline(level, w, g);
    AttachedWall {
        wall_id: w.id,
        roof_id: g.roof_id,
        area_mm2: wall_roof::area(&o),
        top_mm: o.iter().map(|q| q[1]).fold(f64::MIN, f64::max),
        outline: o,
    }
}

// --- wall.attach_to_roof ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AttachInput {
    /// Document visé.
    pub doc: String,
    pub wall_ids: Vec<ProjectId>,
    /// Toiture à suivre ; absente : celle qui couvre chaque mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AttachOutput {
    pub attached: Vec<AttachedWall>,
}

pub struct WallAttachToRoof;
impl CommandInfo for WallAttachToRoof {
    type Input = AttachInput;
    type Output = AttachOutput;
    const NAME: &'static str = "wall.attach_to_roof";
    const SUMMARY_KEY: &'static str = "wall-attach-to-roof-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "roof_not_found",
        "no_roof_above",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for WallAttachToRoof {
    fn run(
        &self,
        input: AttachInput,
        ws: &mut Workspace,
    ) -> Result<Done<AttachOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if input.wall_ids.is_empty() {
            return Err(invalid(Self::NAME, "/wall_ids"));
        }
        if let Some(id) = input.roof_id {
            if !p.levels.iter().any(|l| l.roofs.iter().any(|r| r.id == id)) {
                return Err(CommandError::new("roof_not_found")
                    .param("roof_id", id.to_string())
                    .at("/roof_id"));
            }
        }
        let mut links = Vec::new();
        let mut out = Vec::new();
        for (i, &id) in input.wall_ids.iter().enumerate() {
            let (li, w) =
                find_wall(p, id).ok_or_else(|| wall_not_found(id, format!("/wall_ids/{i}")))?;
            let g = covering(p, li, w, input.roof_id).ok_or_else(|| {
                CommandError::new("no_roof_above")
                    .param("wall_id", id.to_string())
                    .at(format!("/wall_ids/{i}"))
            })?;
            out.push(attached(&p.levels[li], w, &g));
            links.push((
                li,
                RoofAttachment {
                    wall_id: id,
                    roof_id: g.roof_id,
                },
            ));
        }
        let mut touched: Vec<usize> = links.iter().map(|l| l.0).collect();
        touched.sort_unstable();
        touched.dedup();
        let before = snapshot(p, &touched);
        for (li, a) in links {
            let list = &mut p.levels[li].roof_attachments;
            list.retain(|x| x.wall_id != a.wall_id);
            list.push(a);
        }
        Ok(Done {
            output: AttachOutput { attached: out },
            inverse: Inverse::new(
                RoofLinksRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    levels: before,
                },
            ),
        })
    }
}

// --- wall.detach_from_roof -------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DetachInput {
    /// Document visé.
    pub doc: String,
    pub wall_ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DetachOutput {
    /// Murs qui suivaient une toiture et n'en suivent plus.
    pub detached: Vec<ProjectId>,
}

pub struct WallDetachFromRoof;
impl CommandInfo for WallDetachFromRoof {
    type Input = DetachInput;
    type Output = DetachOutput;
    const NAME: &'static str = "wall.detach_from_roof";
    const SUMMARY_KEY: &'static str = "wall-detach-from-roof-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Mutation<Workspace> for WallDetachFromRoof {
    fn run(
        &self,
        input: DetachInput,
        ws: &mut Workspace,
    ) -> Result<Done<DetachOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let touched: Vec<usize> = (0..p.levels.len())
            .filter(|&li| {
                p.levels[li]
                    .roof_attachments
                    .iter()
                    .any(|a| input.wall_ids.contains(&a.wall_id))
            })
            .collect();
        let before = snapshot(p, &touched);
        let mut detached = Vec::new();
        for &li in &touched {
            p.levels[li].roof_attachments.retain(|a| {
                let hit = input.wall_ids.contains(&a.wall_id);
                if hit {
                    detached.push(a.wall_id);
                }
                !hit
            });
        }
        Ok(Done {
            output: DetachOutput { detached },
            inverse: Inverse::new(
                RoofLinksRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    levels: before,
                },
            ),
        })
    }
}

// --- wall.roof_links.restore -----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Liens complets des niveaux, remis tels quels.
    pub levels: Vec<LevelLinks>,
}

pub struct RoofLinksRestore;
impl CommandInfo for RoofLinksRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "wall.roof_links.restore";
    const SUMMARY_KEY: &'static str = "wall-roof-links-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for RoofLinksRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut idx = Vec::new();
        for l in &input.levels {
            let li = p
                .levels
                .iter()
                .position(|x| x.id == l.level_id)
                .ok_or_else(|| level_not_found(l.level_id))?;
            idx.push(li);
        }
        let before = snapshot(p, &idx);
        for (li, l) in idx.into_iter().zip(input.levels) {
            p.levels[li].roof_attachments = l.attachments;
        }
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                RestoreInput {
                    doc: input.doc,
                    levels: before,
                },
            ),
        })
    }
}

// --- wall.roof_outline -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OutlineInput {
    /// Document visé.
    pub doc: String,
    pub wall_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct OutlineOutput {
    /// Toiture suivie ; absente : mur non attaché (contour rectangulaire de sa hauteur propre).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roof_id: Option<ProjectId>,
    pub outline: Vec<[f64; 2]>,
    pub area_mm2: f64,
    pub top_mm: f64,
}

pub struct WallRoofOutline;
impl CommandInfo for WallRoofOutline {
    type Input = OutlineInput;
    type Output = OutlineOutput;
    const NAME: &'static str = "wall.roof_outline";
    const SUMMARY_KEY: &'static str = "wall-roof-outline-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "wall_not_found"];
}

impl Query<Workspace> for WallRoofOutline {
    fn run(&self, input: OutlineInput, ws: &Workspace) -> Result<OutlineOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let (li, w) = find_wall(p, input.wall_id)
            .ok_or_else(|| wall_not_found(input.wall_id, "/wall_id".into()))?;
        let level = &p.levels[li];
        if let Some(g) = attached_roof(p, level, w.id).filter(|g| wall_roof::covered(w, g)) {
            let a = attached(level, w, &g);
            return Ok(OutlineOutput {
                roof_id: Some(a.roof_id),
                outline: a.outline,
                area_mm2: a.area_mm2,
                top_mm: a.top_mm,
            });
        }
        let (b, t, len) = (level.elevation, level.elevation + w.height, w.length());
        Ok(OutlineOutput {
            roof_id: None,
            outline: vec![[0.0, b], [len, b], [len, t], [0.0, t]],
            area_mm2: len * w.height,
            top_mm: t,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(WallAttachToRoof)?;
    reg.register_mutation(WallDetachFromRoof)?;
    reg.register_mutation(RoofLinksRestore)?;
    reg.register_query(WallRoofOutline)
}
