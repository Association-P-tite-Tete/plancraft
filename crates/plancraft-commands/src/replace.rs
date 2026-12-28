//! Remplacer un modèle partout (S14.6) : `object.replace_all`.
//!
//! Un « modèle » est soit un article de la bibliothèque (`sofa-3`), pour les objets posés, soit
//! un modèle d'ouverture `opening:<sorte>:<largeur>x<hauteur>` (`opening:swing:830x2040`), pour
//! les portes et fenêtres : sorte et dimensions de tableau, en mm. Chaque occurrence du modèle
//! source prend le modèle cible en gardant sa position, son orientation, son hôte et son niveau
//! (REQ-01, REQ-02) ; une occurrence où la cible ne tient pas est sautée (`does_not_fit`,
//! REQ-04). Une seule entrée d'historique annule tout (REQ-05).

use plancraft_model::{Opening, OpeningKind, PlacedObject, Project, ProjectId, Wall};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::object::{Located, ObjectRestore, RestoreInput as ObjectRestoreInput};
use crate::opening::{OpeningRestore, RestoreInput as OpeningRestoreInput};
use crate::project::Workspace;
use crate::room::{CommandSequence, SequenceInput};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry};

/// Préfixe des modèles d'ouverture.
pub const OPENING_PREFIX: &str = "opening:";
/// Écart admis sur les dimensions d'un modèle d'ouverture, en mm.
const TOLERANCE: f64 = 0.5;

/// Modèle source ou cible.
#[derive(Debug, Clone, PartialEq)]
enum Model {
    /// Article de la bibliothèque.
    Item(&'static crate::library::Item),
    /// Modèle d'ouverture.
    Opening {
        kind: OpeningKind,
        width: f64,
        height: f64,
    },
}

impl Model {
    /// Catégorie : celle de l'article, ou `door` / `window`.
    fn category(&self) -> &str {
        match self {
            Model::Item(i) => &i.category,
            Model::Opening { kind, .. } if kind.is_window() => "window",
            Model::Opening { .. } => "door",
        }
    }

    fn matches_opening(&self, o: &Opening) -> bool {
        matches!(self, Model::Opening { kind, width, height }
            if *kind == o.kind
                && (o.width - width).abs() <= TOLERANCE
                && (o.height - height).abs() <= TOLERANCE)
    }

    fn matches_object(&self, o: &PlacedObject) -> bool {
        matches!(self, Model::Item(i) if i.id == o.item_id)
    }
}

/// Lit un identifiant de modèle ; `item_not_found` à `at` s'il ne désigne rien.
fn model(id: &str, at: &str) -> Result<Model, CommandError> {
    let not_found = || crate::library::item_not_found(id, at);
    if let Some(rest) = id.strip_prefix(OPENING_PREFIX) {
        let (kind, dims) = rest.split_once(':').ok_or_else(not_found)?;
        let kind: OpeningKind = serde_json::from_value(serde_json::Value::String(kind.to_owned()))
            .map_err(|_| not_found())?;
        let (w, h) = dims.split_once('x').ok_or_else(not_found)?;
        let width: f64 = w.parse().map_err(|_| not_found())?;
        let height: f64 = h.parse().map_err(|_| not_found())?;
        if !(width > 0.0 && height > 0.0) {
            return Err(not_found());
        }
        return Ok(Model::Opening {
            kind,
            width,
            height,
        });
    }
    crate::library::item(id)
        .map(Model::Item)
        .ok_or_else(not_found)
}

/// Identifiant du modèle d'une ouverture, tel que `object.replace_all` l'attend.
pub fn opening_model_id(o: &Opening) -> String {
    let kind = serde_json::to_value(o.kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    format!(
        "{OPENING_PREFIX}{kind}:{}x{}",
        o.width.round(),
        o.height.round()
    )
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    /// Seulement ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Seulement dans cette pièce (objet dont le centre y est ; ouverture d'un mur qui la borde).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Seulement ces objets ou ouvertures (la sélection).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplaceInput {
    /// Document visé.
    pub doc: String,
    /// Modèle remplacé : article de la bibliothèque, ou `opening:<sorte>:<largeur>x<hauteur>`.
    pub source_model_id: String,
    /// Modèle mis à la place, de la même catégorie.
    pub target_model_id: String,
    /// Portée ; absente : tout le projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Scope>,
}

/// Occurrence laissée telle quelle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Skipped {
    pub object_id: ProjectId,
    /// `does_not_fit` : la cible ne tient pas dans l'hôte.
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ReplaceOutput {
    /// Occurrences remplacées.
    pub replaced: u64,
    pub skipped: Vec<Skipped>,
}

pub struct ObjectReplaceAll;
impl CommandInfo for ObjectReplaceAll {
    type Input = ReplaceInput;
    type Output = ReplaceOutput;
    const NAME: &'static str = "object.replace_all";
    const SUMMARY_KEY: &'static str = "object-replace_all-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "item_not_found",
        "category_mismatch",
        "level_not_found",
        "room_not_found",
    ];
}

/// Contrôle de portée, préparé une fois.
struct InScope<'a> {
    level: Option<ProjectId>,
    room: Option<(ProjectId, &'a plancraft_model::Room)>,
    ids: Option<&'a [ProjectId]>,
}

impl InScope<'_> {
    fn level(&self, id: ProjectId) -> bool {
        self.level.is_none_or(|l| l == id) && self.room.is_none_or(|(l, _)| l == id)
    }

    fn id(&self, id: ProjectId) -> bool {
        self.ids.is_none_or(|ids| ids.contains(&id))
    }

    fn point(&self, p: [f64; 2], tolerance: f64) -> bool {
        self.room.is_none_or(|(_, r)| {
            plancraft_geom::ceiling::contains(&r.polygon, p)
                || r.polygon.iter().any(|ring| {
                    (0..ring.len())
                        .any(|i| distance(p, ring[i], ring[(i + 1) % ring.len()]) <= tolerance)
                })
        })
    }
}

fn distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Point du tracé du mur à `along` mm de son départ.
fn on_wall(w: &Wall, along: f64) -> [f64; 2] {
    let l = w.length().max(1e-9);
    let t = along / l;
    [
        w.start[0] + (w.end[0] - w.start[0]) * t,
        w.start[1] + (w.end[1] - w.start[1]) * t,
    ]
}

impl Mutation<Workspace> for ObjectReplaceAll {
    fn run(
        &self,
        input: ReplaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<ReplaceOutput>, CommandError> {
        let source = model(&input.source_model_id, "/source_model_id")?;
        let target = model(&input.target_model_id, "/target_model_id")?;
        if source.category() != target.category() {
            return Err(CommandError::new("category_mismatch")
                .param("source", source.category().to_owned())
                .param("target", target.category().to_owned())
                .at("/target_model_id"));
        }
        let scope = input.scope.clone().unwrap_or_default();
        let p: &mut Project = &mut ws.doc_mut(&input.doc)?.project;
        if let Some(l) = scope.level_id {
            if !p.levels.iter().any(|x| x.id == l) {
                return Err(crate::wall::level_not_found(l).at("/scope/level_id"));
            }
        }
        let room = match scope.room_id {
            Some(id) => Some(
                p.levels
                    .iter()
                    .find_map(|l| {
                        l.rooms
                            .iter()
                            .find(|r| r.id == id)
                            .map(|r| (l.id, r.clone()))
                    })
                    .ok_or_else(|| {
                        CommandError::new("room_not_found")
                            .param("room_id", id.to_string())
                            .at("/scope/room_id")
                    })?,
            ),
            None => None,
        };
        let ids = scope.object_ids.clone();
        let within = InScope {
            level: scope.level_id,
            room: room.as_ref().map(|(l, r)| (*l, r)),
            ids: ids.as_deref(),
        };

        let mut steps = Vec::new();
        let mut restored_objects = Vec::new();
        let mut replaced = 0u64;
        let mut skipped = Vec::new();
        let rises: Vec<_> = p
            .levels
            .iter()
            .flat_map(|l| plancraft_geom::roof::level_rises(p, l))
            .collect();
        let cheeks: Vec<_> = (p.levels.iter())
            .map(|l| crate::wall_roof::cheeks(p, l))
            .collect();
        for (level, cheeks) in p.levels.iter_mut().zip(&cheeks) {
            if !within.level(level.id) {
                continue;
            }
            // Ouvertures.
            for wall in level.walls.iter_mut() {
                for k in 0..wall.openings.len() {
                    let o = &wall.openings[k];
                    let center = on_wall(wall, o.offset + o.width / 2.0);
                    if !source.matches_opening(o)
                        || !within.id(o.id)
                        || !within.point(center, wall.thickness + 1.0)
                    {
                        continue;
                    }
                    let Model::Opening {
                        kind,
                        width,
                        height,
                    } = target
                    else {
                        continue;
                    };
                    let before = o.clone();
                    let mut after = before.clone();
                    after.kind = kind;
                    after.width = width;
                    after.height = height;
                    // Même axe : le centre du tableau ne bouge pas.
                    after.offset = before.offset + (before.width - width) / 2.0;
                    if after.kind == OpeningKind::FrenchDoor {
                        after.sill = 0.0;
                    }
                    let limit =
                        crate::wall_roof::height_over(level.elevation, wall, &rises, after.span());
                    let hidden = crate::wall_roof::cut_by_cheek(
                        &p.wall_types,
                        cheeks,
                        wall,
                        &after,
                        Some((cheeks, &before)),
                    );
                    if hidden.is_some()
                        || crate::opening::check(Self::NAME, wall, &after, Some(k), limit).is_err()
                    {
                        skipped.push(Skipped {
                            object_id: before.id,
                            reason: "does_not_fit".into(),
                        });
                        continue;
                    }
                    wall.openings[k] = after;
                    replaced += 1;
                    steps.push(Inverse::new(
                        OpeningRestore::NAME,
                        OpeningRestoreInput {
                            doc: input.doc.clone(),
                            wall_id: wall.id,
                            index: Some(k),
                            opening: before,
                        },
                    ));
                }
            }
            // Objets posés.
            let Model::Item(item) = target else {
                continue;
            };
            let source_item = match source {
                Model::Item(i) => i,
                Model::Opening { .. } => continue,
            };
            for oi in 0..level.objects.len() {
                let o = &level.objects[oi];
                if !source.matches_object(o) || !within.id(o.id) || !within.point(o.point, 1.0) {
                    continue;
                }
                let before = o.clone();
                let mut after = before.clone();
                after.item_id = item.id.clone();
                after.size = item.size;
                if (before.elevation - source_item.elevation).abs() < 1e-6 {
                    after.elevation = item.elevation;
                }
                // Objet accroché : sa largeur doit tenir sur son mur.
                if let Some(a) = &before.wall {
                    let fits = level
                        .walls
                        .iter()
                        .find(|w| w.id == a.wall_id)
                        .is_some_and(|w| {
                            a.offset - item.size[0] / 2.0 >= -1e-6
                                && a.offset + item.size[0] / 2.0 <= w.length() + 1e-6
                        });
                    if !fits {
                        skipped.push(Skipped {
                            object_id: before.id,
                            reason: "does_not_fit".into(),
                        });
                        continue;
                    }
                }
                level.objects[oi] = after;
                replaced += 1;
                restored_objects.push(Located {
                    level_id: level.id,
                    index: oi as u64,
                    object: before,
                });
            }
        }
        // Une seule annulation pour tout (REQ-05) ; un remplacement sans effet s'annule à vide.
        steps.push(Inverse::new(
            ObjectRestore::NAME,
            ObjectRestoreInput {
                doc: input.doc.clone(),
                objects: restored_objects,
                remove: Vec::new(),
            },
        ));
        Ok(Done {
            output: ReplaceOutput { replaced, skipped },
            inverse: Inverse::new(
                CommandSequence::NAME,
                SequenceInput {
                    doc: input.doc,
                    steps,
                },
            ),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ObjectReplaceAll)?;
    Ok(())
}
