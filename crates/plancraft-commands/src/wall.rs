//! Murs : `wall.create`, `wall.update`, `wall.delete`, `wall.restore`, `wall.list` (S03.1).
//!
//! Longueurs en millimètres (INV-8), coordonnées dans le repère du niveau (x vers la droite,
//! y vers le haut). Le modèle n'enregistre que les paramètres des murs : raccords et contours
//! sont recalculés à chaque lecture (`plancraft-geom`), ce qui rend l'annulation exacte.

use plancraft_geom::TOLERANCE;
use plancraft_model::{Project, ProjectId, Wall, WallAlignment, WallCategory};

use crate::confirm::{ConfirmChoice, ConfirmPoint, Preview};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{codes, CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry};

pub(crate) fn level_not_found(id: ProjectId) -> CommandError {
    CommandError::new("level_not_found")
        .param("level_id", id.to_string())
        .at("/level_id")
}

pub(crate) fn wall_not_found(id: ProjectId, path: &str) -> CommandError {
    CommandError::new("wall_not_found")
        .param("wall_id", id.to_string())
        .at(path)
}

pub(crate) fn invalid(command: &str, field: &str) -> CommandError {
    CommandError::new(codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", field.to_owned())
        .at(field)
}

fn too_short(a: [f64; 2], b: [f64; 2], path: String) -> Result<(), CommandError> {
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    if len < TOLERANCE {
        return Err(CommandError::new("wall_too_short")
            .param("length", len)
            .at(path));
    }
    Ok(())
}

/// Niveau et rang du mur `id`.
pub(crate) fn locate(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.walls.iter().position(|w| w.id == id).map(|wi| (li, wi)))
}

fn exists(p: &Project, id: ProjectId) -> bool {
    locate(p, id).is_some()
}

// --- wall.create -----------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Niveau qui reçoit les murs.
    pub level_id: ProjectId,
    /// Points de la ligne tracée `[x, y]` en mm : N points donnent N−1 murs raccordés.
    #[schemars(length(min = 2))]
    pub points: Vec<[f64; 2]>,
    /// Relier aussi le dernier point au premier (au moins 3 points).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<bool>,
    /// Épaisseur en mm ; par défaut celle des préférences du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub thickness: Option<f64>,
    /// Hauteur en mm ; par défaut la hauteur d'étage du niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: Option<f64>,
    /// `center` (défaut) : la ligne est l'axe ; `left` : la ligne est la face gauche (corps à
    /// droite dans le sens du tracé) ; `right` : l'inverse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<WallAlignment>,
    /// Identifiants imposés, un par mur créé (rejeu) ; par défaut de nouveaux.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateOutput {
    /// Murs créés, dans l'ordre du tracé.
    pub wall_ids: Vec<ProjectId>,
}

pub struct WallCreate;
impl CommandInfo for WallCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "wall.create";
    const SUMMARY_KEY: &'static str = "wall-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "wall_too_short",
        "invalid_input",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "points": [[0, 0], [5000, 0], [5000, 4000]]}"#,
        output: r#"{"wall_ids": ["01a24f84-4c00-7000-8000-000000000003", "01a24f84-4c00-7000-8000-000000000004"]}"#,
    }];
}

impl Mutation<Workspace> for WallCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let mut pts = input.points.clone();
        let closed = input.closed.unwrap_or(false);
        if closed {
            // Dernier point posé sur le premier : la chaîne se ferme sans mur de plus.
            if pts.len() > 2 {
                let (a, b) = (pts[0], pts[pts.len() - 1]);
                if (b[0] - a[0]).hypot(b[1] - a[1]) < TOLERANCE {
                    pts.pop();
                }
            }
            if pts.len() < 3 {
                return Err(invalid(Self::NAME, "/closed"));
            }
        }
        let n = if closed { pts.len() } else { pts.len() - 1 };
        for i in 0..n {
            too_short(
                pts[i],
                pts[(i + 1) % pts.len()],
                format!("/points/{}", i + 1),
            )?;
        }
        let fresh: Vec<ProjectId> = match &input.wall_ids {
            Some(ids) if ids.len() != n => return Err(invalid(Self::NAME, "/wall_ids")),
            Some(ids) => ids.clone(),
            None => (0..n).map(|_| ws.new_id()).collect(),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if fresh.iter().any(|id| exists(p, *id)) {
            return Err(invalid(Self::NAME, "/wall_ids"));
        }
        let thickness = input.thickness.unwrap_or(p.preferences.wall_thickness);
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let level = &mut p.levels[li];
        let height = input.height.unwrap_or(level.storey_height);
        for (i, id) in fresh.iter().enumerate() {
            level.walls.push(Wall {
                id: *id,
                start: pts[i],
                end: pts[(i + 1) % pts.len()],
                thickness,
                height,
                alignment: input.alignment.unwrap_or_default(),
                walltype_id: None,
                reference: None,
                category: Default::default(),
                linings: Vec::new(),
                openings: Vec::new(),
                shape: None,
                niches: Vec::new(),
                contact: Default::default(),
                photos: Vec::new(),
            });
        }
        Ok(Done {
            output: CreateOutput {
                wall_ids: fresh.clone(),
            },
            inverse: Inverse::new(
                WallDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    wall_id: None,
                    wall_ids: Some(fresh),
                },
            ),
        })
    }

    /// Identifiants enregistrés : le rejeu recrée les mêmes murs.
    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["wall_ids"] = serde_json::to_value(&output.wall_ids).expect("identifiants");
        v
    }
}

// --- wall.update -----------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    /// Mur à modifier.
    pub wall_id: ProjectId,
    /// Nouveau début `[x, y]` en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<[f64; 2]>,
    /// Nouvelle fin `[x, y]` en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<[f64; 2]>,
    /// Épaisseur en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub thickness: Option<f64>,
    /// Hauteur en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<WallAlignment>,
    /// Épaisseur à l'extrémité de fin en mm (mur ancien, S03.7) : l'épaisseur varie depuis
    /// `thickness` au départ ; mur simple seulement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness_end: Option<f64>,
    /// Fruit de chaque face en mm (retrait horizontal en tête, positif vers l'intérieur).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batter: Option<BatterInput>,
    /// Forme complète (remplace `thickness_end` et `batter`) ; `{}` rend le mur droit
    /// d'épaisseur constante. Sert surtout d'annulation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<plancraft_model::WallShape>,
    /// Ce qui touche le mur du côté sans pièce dessinée (#696) : air extérieur, bâtiment voisin
    /// chauffé (mitoyen) ou non chauffé, terre. Change le rapport et le contrôle thermiques.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<plancraft_model::WallContact>,
}

/// Fruits des faces d'un mur (S03.7/REQ-04).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BatterInput {
    /// Fruit de la face gauche en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<f64>,
    /// Fruit de la face droite en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<f64>,
}

fn invalid_thickness(field: &str, value: f64) -> CommandError {
    CommandError::new("invalid_thickness")
        .param("thickness", value)
        .at(field)
}

/// Forme d'un mur après une modification (S03.7) : épaisseurs positives aux deux extrémités,
/// en pied et en tête (fruits retranchés), pas d'épaisseur variable sur un mur typé.
fn reshape(
    w: &Wall,
    types: &[plancraft_model::WallType],
    input: &UpdateInput,
) -> Result<Option<plancraft_model::WallShape>, CommandError> {
    let mut shape = input
        .shape
        .clone()
        .unwrap_or_else(|| w.shape.clone().unwrap_or_default());
    if let Some(e) = input.thickness_end {
        if !(e.is_finite() && e > 0.0) {
            return Err(invalid_thickness("/thickness_end", e));
        }
        shape.thickness_end = Some(e);
    }
    if let Some(b) = input.batter {
        shape.batter_left = b.left.unwrap_or(shape.batter_left);
        shape.batter_right = b.right.unwrap_or(shape.batter_right);
    }
    if shape.thickness_end.is_some() && w.walltype_id.is_some() {
        return Err(invalid_thickness(
            "/thickness_end",
            shape.thickness_end.unwrap_or(0.0),
        ));
    }
    if let Some(e) = shape.thickness_end {
        if !(e.is_finite() && e > 0.0) {
            return Err(invalid_thickness("/thickness_end", e));
        }
    }
    if !(shape.batter_left.is_finite() && shape.batter_right.is_finite()) {
        return Err(invalid_thickness("/batter", 0.0));
    }
    let probe = Wall {
        shape: Some(shape.clone()),
        ..w.clone()
    };
    let len = probe.length();
    for t in [0.0, len] {
        let foot = probe.thickness_at(types, t);
        let top = foot - shape.batter_left - shape.batter_right;
        if foot <= 0.0 || top <= 0.0 {
            return Err(invalid_thickness("/batter", top.min(foot)));
        }
    }
    Ok((shape != plancraft_model::WallShape::default()).then_some(shape))
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct WallOutput {
    pub wall_id: ProjectId,
}

pub struct WallUpdate;
impl CommandInfo for WallUpdate {
    type Input = UpdateInput;
    type Output = WallOutput;
    const NAME: &'static str = "wall.update";
    const SUMMARY_KEY: &'static str = "wall-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "wall_too_short",
        "opening_out_of_wall",
        "opening_too_high",
        "wall_too_thin",
        "invalid_thickness",
        "niche_too_deep",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for WallUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<WallOutput>, CommandError> {
        // L'annulation remet un état déjà accepté, et la lucarne qui porte une baie n'est remise
        // qu'après le mur (S15.6) : baies et niches ne se remesurent pas.
        let undoing = ws.undoing();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) =
            locate(p, input.wall_id).ok_or_else(|| wall_not_found(input.wall_id, "/wall_id"))?;
        let types = p.wall_types.clone();
        let rises = crate::wall_roof::rises(p, &p.levels[li], input.wall_id);
        let elevation = p.levels[li].elevation;
        let w = &mut p.levels[li].walls[wi];
        // Mur typé : son épaisseur est celle du type (S03.2/REQ-06).
        if input.thickness.is_some() && w.walltype_id.is_some() {
            return Err(invalid(Self::NAME, "/thickness"));
        }
        let before = w.clone();
        let start = input.start.unwrap_or(w.start);
        let end = input.end.unwrap_or(w.end);
        too_short(
            start,
            end,
            if input.end.is_some() {
                "/end"
            } else {
                "/start"
            }
            .to_owned(),
        )?;
        // Les ouvertures gardent leur distance au départ : elles doivent tenir dans le mur
        // modifié (S03.4/REQ-11), et un galandage dans son épaisseur.
        let len = (end[0] - start[0]).hypot(end[1] - start[1]);
        for o in w.openings.iter().filter(|_| !undoing) {
            crate::opening::out_of_wall(o, len).map_err(|e| {
                e.at(if input.end.is_some() {
                    "/end"
                } else {
                    "/start"
                })
            })?;
            // Une baie qui monte dans une lucarne pendante dépasse le haut du mur (S15.6).
            let own = input.height.unwrap_or(w.height);
            let height = match crate::wall_roof::height_over(elevation, w, &rises, o.span()) {
                h if h > w.height => own.max(h),
                _ => own,
            };
            crate::opening::too_high(o, height).map_err(|e| e.at("/height"))?;
            crate::opening::above_wall(o, w, height).map_err(|e| e.at("/height"))?;
            if o.kind == plancraft_model::OpeningKind::Pocket
                && input.thickness.unwrap_or(w.thickness) < plancraft_model::MIN_POCKET_WALL
            {
                return Err(CommandError::new("wall_too_thin")
                    .param("thickness", input.thickness.unwrap_or(w.thickness))
                    .param("minimum", plancraft_model::MIN_POCKET_WALL)
                    .at("/thickness"));
            }
        }
        // Niches (S03.6) : elles doivent tenir dans le mur modifié, moins profondes que lui.
        {
            let mut after = w.clone();
            after.start = start;
            after.end = end;
            after.thickness = input.thickness.unwrap_or(w.thickness);
            after.height = input.height.unwrap_or(w.height);
            for n in w.niches.iter().filter(|_| !undoing) {
                crate::niche::fits(&after, &types, n).map_err(|e| {
                    e.at(if input.thickness.is_some() {
                        "/thickness"
                    } else if input.height.is_some() {
                        "/height"
                    } else {
                        "/end"
                    })
                })?;
            }
        }
        w.start = start;
        w.end = end;
        w.thickness = input.thickness.unwrap_or(w.thickness);
        w.height = input.height.unwrap_or(w.height);
        w.alignment = input.alignment.unwrap_or(w.alignment);
        w.contact = input.contact.unwrap_or(w.contact);
        let shaped =
            input.thickness_end.is_some() || input.batter.is_some() || input.shape.is_some();
        if shaped || w.shape.is_some() {
            match reshape(w, &types, &input) {
                Ok(s) => w.shape = s,
                Err(e) => {
                    *w = before;
                    return Err(e);
                }
            }
        }
        // Désordres rattachés (S24.19) : la direction de prise de vue tourne avec le mur.
        let old = [before.start, before.end];
        crate::defect::turn_views(&mut p.defects, input.wall_id, old, [start, end]);
        Ok(Done {
            output: WallOutput {
                wall_id: input.wall_id,
            },
            inverse: Inverse::new(
                Self::NAME,
                UpdateInput {
                    doc: input.doc,
                    wall_id: before.id,
                    start: Some(before.start),
                    end: Some(before.end),
                    thickness: input.thickness.map(|_| before.thickness),
                    height: Some(before.height),
                    alignment: Some(before.alignment),
                    thickness_end: None,
                    batter: None,
                    shape: Some(before.shape.clone().unwrap_or_default()),
                    contact: input.contact.map(|_| before.contact),
                },
            ),
        })
    }
}

// --- wall.delete -----------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Mur à supprimer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Plusieurs murs à supprimer d'un coup (annulation de `wall.create`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_ids: Option<Vec<ProjectId>>,
}

pub struct WallDelete;
impl CommandInfo for WallDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "wall.delete";
    const SUMMARY_KEY: &'static str = "wall-delete-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "invalid_input",
        crate::confirm::INPUT_REQUIRED,
        crate::confirm::DECLINED,
    ];
    const CONFIRMS: &'static [ConfirmPoint] = &[DELETE_LOAD_BEARING];
}

/// Validation avant de supprimer un mur porteur (S02.7) : un mur dont le type a une couche
/// porteuse.
pub const DELETE_LOAD_BEARING: ConfirmPoint = ConfirmPoint {
    id: "delete_load_bearing",
    question_key: "confirm-wall-delete-load-bearing",
    choices: &[
        ConfirmChoice {
            id: "delete",
            label_key: "confirm-choice-delete",
        },
        ConfirmChoice {
            id: "keep",
            label_key: "confirm-choice-keep",
        },
    ],
    default: "delete",
    preview: true,
};

/// Vrai si le mur porte la structure : catégorie mur et type à couche porteuse.
pub fn is_load_bearing(p: &Project, w: &Wall) -> bool {
    w.category == WallCategory::Wall
        && w.walltype_id.is_some_and(|t| {
            p.wall_types
                .iter()
                .any(|wt| wt.id == t && wt.layers.iter().any(|l| l.load_bearing))
        })
}

impl Mutation<Workspace> for WallDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let targets: Vec<(ProjectId, String)> = match (&input.wall_id, &input.wall_ids) {
            (Some(id), None) => vec![(*id, "/wall_id".to_owned())],
            (None, Some(ids)) if !ids.is_empty() => ids
                .iter()
                .enumerate()
                .map(|(i, id)| (*id, format!("/wall_ids/{i}")))
                .collect(),
            _ => return Err(invalid(Self::NAME, "/wall_id")),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut found = Vec::new();
        for (id, path) in &targets {
            let (li, wi) = locate(p, *id).ok_or_else(|| wall_not_found(*id, path))?;
            found.push((li, wi));
        }
        // Retrait du rang le plus grand au plus petit : les rangs restent justes.
        found.sort_unstable();
        found.dedup();
        let mut removed = Vec::new();
        for &(li, wi) in found.iter().rev() {
            let level = &mut p.levels[li];
            removed.push(RestoredWall {
                level_id: level.id,
                index: wi,
                wall: level.walls.remove(wi),
            });
        }
        removed.reverse();
        // Mur porteur : la suppression est montrée puis validée (S02.7). Le refus arrête la
        // commande ; le registre remet le projet tel qu'avant.
        let bearing: Vec<&RestoredWall> = removed
            .iter()
            .filter(|r| is_load_bearing(p, &r.wall))
            .collect();
        if let Some(first) = bearing.first() {
            let mut params = serde_json::Map::new();
            params.insert("count".into(), bearing.len().into());
            let preview = Preview {
                doc: input.doc.clone(),
                level_id: Some(first.level_id),
            };
            if ws.ask(&DELETE_LOAD_BEARING, params, Some(preview))? == "keep" {
                return Err(CommandError::new(crate::confirm::DECLINED)
                    .param("point", DELETE_LOAD_BEARING.id));
            }
        }
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                WallRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    walls: removed,
                },
            ),
        })
    }
}

// --- wall.restore ----------------------------------------------------------------------------

/// Mur à remettre à son rang dans son niveau.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoredWall {
    pub level_id: ProjectId,
    /// Rang dans les murs du niveau (l'ordre décide des croisements).
    pub index: usize,
    pub wall: Wall,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Murs à remettre, par niveau et rang croissants.
    #[schemars(length(min = 1))]
    pub walls: Vec<RestoredWall>,
}

pub struct WallRestore;
impl CommandInfo for WallRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "wall.restore";
    const SUMMARY_KEY: &'static str = "wall-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}

impl Mutation<Workspace> for WallRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        for (i, r) in input.walls.iter().enumerate() {
            if !p.levels.iter().any(|l| l.id == r.level_id) {
                return Err(level_not_found(r.level_id).at(format!("/walls/{i}/level_id")));
            }
            if exists(p, r.wall.id) {
                return Err(invalid(Self::NAME, &format!("/walls/{i}/wall/id")));
            }
        }
        let ids: Vec<ProjectId> = input.walls.iter().map(|r| r.wall.id).collect();
        for r in input.walls {
            let level = p
                .levels
                .iter_mut()
                .find(|l| l.id == r.level_id)
                .expect("niveau vérifié");
            let at = r.index.min(level.walls.len());
            level.walls.insert(at, r.wall);
        }
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                WallDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    wall_id: None,
                    wall_ids: Some(ids),
                },
            ),
        })
    }
}

fn is_wall(c: &WallCategory) -> bool {
    *c == WallCategory::Wall
}

// --- wall.list -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Seulement les murs de ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedWall {
    pub wall_id: ProjectId,
    pub level_id: ProjectId,
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub thickness: f64,
    pub height: f64,
    pub alignment: WallAlignment,
    /// Longueur de la ligne tracée en mm.
    pub length: f64,
    /// Type de mur (S03.2), absent pour un mur simple.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub walltype_id: Option<ProjectId>,
    /// `partition` pour une cloison (S03.3) ; absent pour un mur.
    #[serde(skip_serializing_if = "is_wall")]
    pub category: WallCategory,
    /// Contour calculé, raccords compris : un polygone par morceau (plusieurs si un mur plus
    /// ancien le croise).
    pub outline: Vec<Vec<[f64; 2]>>,
    /// Couches raccordées, de l'extérieur vers l'intérieur (une seule pour un mur simple).
    pub layers: Vec<ListedLayer>,
    /// Épaisseur à l'extrémité de fin (mur d'épaisseur variable, S03.7).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thickness_end: Option<f64>,
    /// Fruits `{left, right}` en mm (S03.7), absents pour un mur d'aplomb.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batter: Option<[f64; 2]>,
    /// Ce qui touche le mur du côté sans pièce (#696) ; absent pour l'air extérieur.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact: Option<plancraft_model::WallContact>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedLayer {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    pub load_bearing: bool,
    pub outline: Vec<Vec<[f64; 2]>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub walls: Vec<ListedWall>,
}

pub struct WallList;
impl CommandInfo for WallList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "wall.list";
    const SUMMARY_KEY: &'static str = "wall-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for WallList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut walls = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            let geom = plancraft_geom::level_walls_typed(&l.walls, &p.wall_types);
            for ((w, outline), layers) in l.walls.iter().zip(geom.pieces).zip(geom.layers) {
                walls.push(ListedWall {
                    wall_id: w.id,
                    level_id: l.id,
                    start: w.start,
                    end: w.end,
                    thickness: w.thickness,
                    height: w.height,
                    alignment: w.alignment,
                    length: w.length(),
                    walltype_id: w.walltype_id,
                    category: w.category,
                    outline,
                    layers: layers
                        .into_iter()
                        .map(|l| ListedLayer {
                            material_id: l.material_id,
                            load_bearing: l.load_bearing,
                            outline: l.polygons,
                        })
                        .collect(),
                    thickness_end: w.shape.as_ref().and_then(|s| s.thickness_end),
                    batter: w
                        .shape
                        .as_ref()
                        .filter(|s| s.batter_left != 0.0 || s.batter_right != 0.0)
                        .map(|s| [s.batter_left, s.batter_right]),
                    contact: Some(w.contact)
                        .filter(|c| *c != plancraft_model::WallContact::OpenAir),
                });
            }
        }
        Ok(ListOutput { walls })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(WallCreate)?;
    reg.register_mutation(WallUpdate)?;
    reg.register_mutation(WallDelete)?;
    reg.register_mutation(WallRestore)?;
    crate::wall_edit::register(reg)?;
    reg.register_query(WallList)?;
    crate::finish_zone::register(reg)?;
    // Murs qui suivent la toiture (S03.10).
    crate::wall_roof::register(reg)
}
