//! Étiquettes de pièces (S05.3) : `room_label.style`, `room_label.move`, `room_label.list` et
//! `room_label.restore`.
//!
//! Chaque pièce porte en plan une étiquette dont le texte est calculé à chaque lecture depuis la
//! pièce : nom, surface au sol, surface habitable (S05.2), hauteur sous plafond (S04.4). Elle suit
//! donc toujours le modèle (REQ-03). Sa position est le point intérieur le plus éloigné des bords
//! (REQ-01), sauf si elle a été déplacée (`Room::label_point`, REQ-06) ; une étiquette déplacée
//! qui sort de sa pièce redevient automatique à la détection des pièces (REQ-07,
//! [`keep_inside`]). Le style (champs, police, taille, cadre) est rangé par niveau, comme la
//! cotation des vues plan (REQ-05).

use std::collections::BTreeMap;

use plancraft_geom::rooms::Region;
use plancraft_model::{
    clear_height, Level, Project, ProjectId, Room, RoomLabelField, RoomLabelFont, RoomLabelStyle,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Précision de la recherche du point d'étiquette, en mm.
const POLE_PRECISION: f64 = 1.0;
/// Écart en dessous duquel une hauteur sous plafond est dite constante, en mm.
const HEIGHT_TOLERANCE: f64 = 0.5;

/// Style des étiquettes du niveau `level` : celui enregistré, sinon le style par défaut.
pub fn style(p: &Project, level: ProjectId) -> RoomLabelStyle {
    p.room_labels.get(&level).cloned().unwrap_or_default()
}

/// Point d'étiquette automatique d'une pièce (REQ-01).
pub fn auto_point(polygon: &Region) -> Option<[f64; 2]> {
    plancraft_geom::label::pole(polygon, POLE_PRECISION)
}

/// Vrai si `p` est dans la pièce (bord exclu).
fn inside(polygon: &Region, p: [f64; 2]) -> bool {
    plancraft_geom::label::signed_distance(polygon, p) > 0.0
}

/// Position de l'étiquette d'une pièce : point déplacé s'il est encore dans la pièce, sinon point
/// automatique.
pub fn point(room: &Room) -> Option<[f64; 2]> {
    room.label_point
        .filter(|p| inside(&room.polygon, *p))
        .or_else(|| auto_point(&room.polygon))
}

/// REQ-07 : une étiquette déplacée qui n'est plus dans sa pièce redevient automatique.
pub fn keep_inside(room: &mut Room) {
    if room.label_point.is_some_and(|p| !inside(&room.polygon, p)) {
        room.label_point = None;
    }
}

/// Langue des textes : sous-étiquette principale (`fr` pour `fr-FR`).
fn lang(language: &str) -> &str {
    language.split('-').next().unwrap_or(language)
}

/// Nombre à deux décimales, séparateur décimal de la langue (REQ-04).
fn decimal(v: f64, language: &str) -> String {
    let s = format!("{v:.2}");
    let s = match s.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_owned(),
        _ => s,
    };
    if language.starts_with("en") {
        s
    } else {
        s.replace('.', ",")
    }
}

fn text(language: &str, key: &str, params: &[(&str, String)]) -> String {
    let mut m = Map::new();
    for (k, v) in params {
        m.insert((*k).into(), Value::String(v.clone()));
    }
    crate::i18n::translate(lang(language), key, &m)
}

/// Surface en mm² affichée en m² à deux décimales : `20,00 m²` en français (REQ-04).
pub fn format_area(mm2: f64, language: &str) -> String {
    text(
        language,
        "label-room-floor-area",
        &[("area", decimal(mm2 / 1_000_000.0, language))],
    )
}

/// Hauteur sous plafond : `h 2,50 m`, ou `h 1,00–2,60 m` sous un plafond rampant (REQ-08).
pub fn format_height(min: f64, max: f64, language: &str) -> String {
    if max - min > HEIGHT_TOLERANCE {
        text(
            language,
            "label-room-height-range",
            &[
                ("min", decimal(min / 1000.0, language)),
                ("max", decimal(max / 1000.0, language)),
            ],
        )
    } else {
        text(
            language,
            "label-room-height",
            &[("height", decimal(min / 1000.0, language))],
        )
    }
}

/// Étiquette d'une pièce, prête à dessiner.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct RoomLabel {
    pub room_id: ProjectId,
    pub level_id: ProjectId,
    /// Centre de l'étiquette en mm.
    pub point: [f64; 2],
    /// Position déplacée à la main (sinon automatique).
    pub moved: bool,
    /// Lignes de texte, dans l'ordre des champs du style.
    pub lines: Vec<String>,
}

/// Étiquettes des pièces d'un niveau selon `style` (REQ-02) ; une pièce sans contour n'en a pas.
pub fn labels(p: &Project, level: &Level, style: &RoomLabelStyle) -> Vec<RoomLabel> {
    let habitable: BTreeMap<ProjectId, f64> =
        if style.fields.contains(&RoomLabelField::HabitableArea) {
            crate::surface::report_with(
                p,
                plancraft_rules::Referential::builtin(),
                Some(level.id),
                crate::surface::ReportPhase::Projected,
            )
            .levels
            .into_iter()
            .flat_map(|l| l.rooms)
            .filter_map(|r| r.habitable_mm2.map(|h| (r.room_id, h)))
            .collect()
        } else {
            BTreeMap::new()
        };
    let flat = clear_height(level, &p.levels);
    let language = p.language.as_str();
    level
        .rooms
        .iter()
        .filter_map(|room| {
            let at = point(room)?;
            let lines = style
                .fields
                .iter()
                .filter_map(|f| match f {
                    RoomLabelField::Name => Some(room.name.clone()),
                    RoomLabelField::FloorArea => Some(format_area(
                        plancraft_geom::slabs::area(&room.polygon),
                        language,
                    )),
                    RoomLabelField::HabitableArea => habitable.get(&room.id).map(|h| {
                        text(
                            language,
                            "label-room-habitable-area",
                            &[("area", decimal(h / 1_000_000.0, language))],
                        )
                    }),
                    RoomLabelField::Height => {
                        let (min, max) = plancraft_geom::ceiling::height_range(
                            &room.polygon,
                            room.ceiling.as_ref(),
                            flat,
                        );
                        Some(format_height(min, max, language))
                    }
                })
                .collect();
            Some(RoomLabel {
                room_id: room.id,
                level_id: level.id,
                point: at,
                moved: room.label_point == Some(at),
                lines,
            })
        })
        .collect()
}

/// Niveau montré par la vue `view_id` : vue plan ouverte ou vue enregistrée (S06.6).
fn view_level(ws: &Workspace, doc: &str, view_id: &str) -> Result<ProjectId, CommandError> {
    let p = &ws.doc(doc)?.project;
    if let Some(s) = crate::saved_view::by_view(p, view_id) {
        if let Some(l) = s.level_id.filter(|id| p.levels.iter().any(|l| l.id == *id)) {
            return Ok(l);
        }
        let v = crate::view::view(ws, doc, crate::view::DEFAULT_VIEW)?;
        return v
            .active_level(p)
            .ok_or_else(|| crate::view::view_not_found(view_id));
    }
    let v = crate::view::view(ws, doc, view_id)?;
    v.active_level(p)
        .ok_or_else(|| crate::view::view_not_found(view_id))
}

fn default_view() -> String {
    crate::view::DEFAULT_VIEW.into()
}

fn room_not_found(id: ProjectId) -> CommandError {
    CommandError::new("room_not_found")
        .param("room_id", id.to_string())
        .at("/room_id")
}

// --- room_label.restore ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Styles d'étiquettes des vues plan, par niveau, à remettre.
    pub room_labels: BTreeMap<ProjectId, RoomLabelStyle>,
}

/// `room_label.restore` : remet les styles d'étiquettes (annulation de `room_label.style`).
pub struct RoomLabelRestore;
impl CommandInfo for RoomLabelRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "room_label.restore";
    const SUMMARY_KEY: &'static str = "room-label-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Mutation<Workspace> for RoomLabelRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.room_labels, input.room_labels);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                RestoreInput {
                    doc: input.doc,
                    room_labels: before,
                },
            ),
        })
    }
}

// --- room_label.style ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StyleInput {
    /// Document visé.
    pub doc: String,
    /// Vue plan (`plan` par défaut) ou vue enregistrée : le style vaut pour son niveau.
    #[serde(default = "default_view")]
    pub view_id: String,
    /// Champs affichés, une ligne chacun dans cet ordre : `name`, `floor_area`,
    /// `habitable_area`, `height`.
    #[schemars(length(min = 1))]
    pub fields: Vec<RoomLabelField>,
    /// Police : `regular` ou `bold` ; absente : inchangée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<RoomLabelFont>,
    /// Hauteur des textes en mm sur le papier ; absente : inchangée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub size_mm: Option<f64>,
    /// Cadre autour des étiquettes ; absent : inchangé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct StyleOutput {
    /// Nombre d'étiquettes de la vue concernées.
    pub count: u64,
}

pub struct RoomLabelStyleCommand;
impl CommandInfo for RoomLabelStyleCommand {
    type Input = StyleInput;
    type Output = StyleOutput;
    const NAME: &'static str = "room_label.style";
    const SUMMARY_KEY: &'static str = "room-label-style-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found", "invalid_input"];
}

impl Mutation<Workspace> for RoomLabelStyleCommand {
    fn run(
        &self,
        input: StyleInput,
        ws: &mut Workspace,
    ) -> Result<Done<StyleOutput>, CommandError> {
        let level = view_level(ws, &input.doc, &input.view_id)?;
        for (i, f) in input.fields.iter().enumerate() {
            if input.fields[..i].contains(f) {
                return Err(crate::wall::invalid(Self::NAME, &format!("/fields/{i}")));
            }
        }
        if input.fields.is_empty() {
            return Err(crate::wall::invalid(Self::NAME, "/fields"));
        }
        if input.size_mm.is_some_and(|v| !(v.is_finite() && v > 0.0)) {
            return Err(crate::wall::invalid(Self::NAME, "/size_mm"));
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.room_labels.clone();
        let mut s = style(p, level);
        s.fields = input.fields;
        if let Some(f) = input.font {
            s.font = f;
        }
        if let Some(v) = input.size_mm {
            s.size_mm = v;
        }
        if let Some(v) = input.frame {
            s.frame = v;
        }
        p.room_labels.insert(level, s);
        let count = p
            .levels
            .iter()
            .find(|l| l.id == level)
            .map_or(0, |l| l.rooms.len()) as u64;
        Ok(Done {
            output: StyleOutput { count },
            inverse: Inverse::new(
                RoomLabelRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    room_labels: before,
                },
            ),
        })
    }
}

// --- room_label.move -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveInput {
    /// Document visé.
    pub doc: String,
    pub room_id: ProjectId,
    /// Nouveau centre de l'étiquette `[x, y]` en mm, dans la pièce ; `null` : position
    /// automatique.
    pub point: Option<[f64; 2]>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct MoveOutput {
    pub room_id: ProjectId,
}

pub struct RoomLabelMove;
impl CommandInfo for RoomLabelMove {
    type Input = MoveInput;
    type Output = MoveOutput;
    const NAME: &'static str = "room_label.move";
    const SUMMARY_KEY: &'static str = "room-label-move-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "room_not_found", "point_outside_room"];
}

impl Mutation<Workspace> for RoomLabelMove {
    fn run(&self, input: MoveInput, ws: &mut Workspace) -> Result<Done<MoveOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let room = p
            .levels
            .iter_mut()
            .flat_map(|l| l.rooms.iter_mut())
            .find(|r| r.id == input.room_id)
            .ok_or_else(|| room_not_found(input.room_id))?;
        if let Some(pt) = input.point {
            if !(pt[0].is_finite() && pt[1].is_finite() && inside(&room.polygon, pt)) {
                return Err(CommandError::new("point_outside_room")
                    .param("room_id", input.room_id.to_string())
                    .at("/point"));
            }
        }
        let before = std::mem::replace(&mut room.label_point, input.point);
        Ok(Done {
            output: MoveOutput {
                room_id: input.room_id,
            },
            inverse: Inverse::new(
                Self::NAME,
                MoveInput {
                    doc: input.doc,
                    room_id: input.room_id,
                    point: before,
                },
            ),
        })
    }
}

// --- room_label.list -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Seulement les étiquettes de ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct LevelLabels {
    pub level_id: ProjectId,
    /// Style des étiquettes du niveau.
    pub style: RoomLabelStyle,
    pub labels: Vec<RoomLabel>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub levels: Vec<LevelLabels>,
}

pub struct RoomLabelList;
impl CommandInfo for RoomLabelList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "room_label.list";
    const SUMMARY_KEY: &'static str = "room-label-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for RoomLabelList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(crate::wall::level_not_found(id));
            }
        }
        let levels = p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
            .map(|l| {
                let style = style(p, l.id);
                LevelLabels {
                    level_id: l.id,
                    labels: labels(p, l, &style),
                    style,
                }
            })
            .collect();
        Ok(ListOutput { levels })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(RoomLabelStyleCommand)?;
    reg.register_mutation(RoomLabelMove)?;
    reg.register_mutation(RoomLabelRestore)?;
    reg.register_query(RoomLabelList)
}
