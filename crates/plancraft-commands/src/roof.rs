//! Toitures simples (S15.4) : `roof.generate`, `roof.update`, `roof.delete`, `roof.restore`,
//! `roof.list`.
//!
//! Une toiture à deux ou quatre pans couvre le contour extérieur des murs d'un niveau. Seuls ses
//! paramètres sont enregistrés (forme, pente, direction du faîtage, débords, épaisseur, hauteur
//! de base) ; pans, faîtage et pignons sont recalculés depuis les murs à chaque lecture
//! ([`plancraft_geom::roof`]) : quand un mur extérieur bouge, la toiture suit en gardant ses
//! paramètres (REQ-11), et la hauteur des murs pignons n'est jamais écrite dans les murs
//! (REQ-07) : supprimer la toiture les rend à leur hauteur.
//!
//! `roof.list` donne aussi les plans de plafond rampant dérivés de la sous-face, à passer tels
//! quels à `ceiling.set` (REQ-10, S04.4).

use plancraft_geom::roof::{compute, RoofError, RoofGeometry};
use plancraft_model::{CeilingPlane, Level, Project, ProjectId, Roof, RoofShape};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Pente par défaut, en degrés.
pub const DEFAULT_PITCH_DEG: f64 = 35.0;
/// Débord d'égout par défaut, en mm.
pub const DEFAULT_EAVE: f64 = 400.0;
/// Débord de rive par défaut, en mm.
pub const DEFAULT_VERGE: f64 = 200.0;
/// Épaisseur de complexe par défaut, en mm.
pub const DEFAULT_THICKNESS: f64 = 250.0;
/// Pente admise, en degrés.
const PITCH_RANGE: std::ops::RangeInclusive<f64> = 1.0..=80.0;

fn roof_not_found(id: ProjectId) -> CommandError {
    CommandError::new("roof_not_found")
        .param("roof_id", id.to_string())
        .at("/roof_id")
}

fn no_exterior_walls(level: ProjectId) -> CommandError {
    CommandError::new("no_exterior_walls").param("level_id", level.to_string())
}

fn find(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.roofs.iter().position(|r| r.id == id).map(|ri| (li, ri)))
}

/// Pente en degrés depuis l'une ou l'autre forme ; les deux à la fois sont refusées.
fn pitch_of(
    command: &str,
    deg: Option<f64>,
    pct: Option<f64>,
) -> Result<Option<f64>, CommandError> {
    match (deg, pct) {
        (Some(_), Some(_)) => Err(invalid(command, "/pitch_pct")),
        (Some(d), None) => Ok(Some(d)),
        (None, Some(p)) => Ok(Some((p / 100.0).atan().to_degrees())),
        (None, None) => Ok(None),
    }
}

fn check(command: &str, r: &Roof) -> Result<(), CommandError> {
    let bad = |path: &str| Err(invalid(command, path));
    if !PITCH_RANGE.contains(&r.pitch_deg) {
        return bad("/pitch_deg");
    }
    if !(r.eave_overhang >= 0.0 && r.eave_overhang.is_finite()) {
        return bad("/eave_overhang");
    }
    if !(r.verge_overhang >= 0.0 && r.verge_overhang.is_finite()) {
        return bad("/verge_overhang");
    }
    if !(r.thickness >= 1.0 && r.thickness.is_finite()) {
        return bad("/thickness");
    }
    if r.base_height.is_some_and(|h| !(h > 0.0 && h.is_finite())) {
        return bad("/base_height");
    }
    if r.ridge_direction_deg.is_some_and(|d| !d.is_finite()) {
        return bad("/ridge_direction_deg");
    }
    Ok(())
}

fn geometry(p: &Project, level: &Level, r: &Roof) -> Result<RoofGeometry, CommandError> {
    compute(p, level, r).map_err(|e| match e {
        RoofError::NoExteriorWalls => no_exterior_walls(level.id),
    })
}

/// Avertissements d'une toiture calculée : `roof_simplified` si le contour n'est pas un
/// rectangle (REQ-08).
fn warnings(g: &RoofGeometry) -> Vec<String> {
    if g.simplified {
        vec!["roof_simplified".into()]
    } else {
        Vec::new()
    }
}

fn restore_inverse(doc: String, level: &Level) -> Inverse {
    Inverse::new(
        RoofRestore::NAME,
        RestoreInput {
            doc,
            level_id: level.id,
            roofs: level.roofs.clone(),
        },
    )
}

/// Résultat de création et de modification.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RoofOutput {
    pub roof_id: ProjectId,
    /// `roof_simplified` : contour non rectangulaire, toiture posée sur le rectangle englobant
    /// orienté.
    pub warnings: Vec<String>,
}

// --- roof.generate ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GenerateInput {
    /// Document visé.
    pub doc: String,
    /// Niveau dont les murs extérieurs portent la toiture.
    pub level_id: ProjectId,
    /// `gable` (deux pans) ou `hip` (quatre pans).
    pub shape: RoofShape,
    /// Pente en degrés (35 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_deg: Option<f64>,
    /// Pente en pourcentage, à la place de `pitch_deg`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_pct: Option<f64>,
    /// Direction du faîtage en degrés (trigonométrique depuis +x) ; par défaut parallèle au
    /// plus grand côté.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridge_direction_deg: Option<f64>,
    /// Débord d'égout en mm (400 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eave_overhang: Option<f64>,
    /// Débord de rive en mm (200 par défaut ; deux pans seulement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verge_overhang: Option<f64>,
    /// Épaisseur du complexe en mm, perpendiculaire au pan (250 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f64>,
    /// Hauteur de la sous-face au droit de la face extérieure des murs, en mm depuis le dessus
    /// du plancher ; par défaut le haut du plus haut mur extérieur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_height: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof_id: Option<ProjectId>,
}

pub struct RoofGenerate;
impl CommandInfo for RoofGenerate {
    type Input = GenerateInput;
    type Output = RoofOutput;
    const NAME: &'static str = "roof.generate";
    const SUMMARY_KEY: &'static str = "roof-generate-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "no_exterior_walls",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for RoofGenerate {
    fn run(
        &self,
        input: GenerateInput,
        ws: &mut Workspace,
    ) -> Result<Done<RoofOutput>, CommandError> {
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let id = input.roof_id.unwrap_or(fresh);
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/roof_id"));
        }
        let roof = Roof {
            id,
            shape: input.shape,
            pitch_deg: pitch_of(Self::NAME, input.pitch_deg, input.pitch_pct)?
                .unwrap_or(DEFAULT_PITCH_DEG),
            ridge_direction_deg: input.ridge_direction_deg,
            eave_overhang: input.eave_overhang.unwrap_or(DEFAULT_EAVE),
            verge_overhang: input.verge_overhang.unwrap_or(DEFAULT_VERGE),
            thickness: input.thickness.unwrap_or(DEFAULT_THICKNESS),
            base_height: input.base_height,
        };
        check(Self::NAME, &roof)?;
        let g = geometry(p, &p.levels[li], &roof)?;
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        level.roofs.push(roof);
        Ok(Done {
            output: RoofOutput {
                roof_id: id,
                warnings: warnings(&g),
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &RoofOutput) -> Value {
        let mut v = input.clone();
        v["roof_id"] = Value::String(output.roof_id.to_string());
        v
    }
}

// --- roof.update -----------------------------------------------------------------------------

/// Paramètre à rendre automatique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reset {
    /// Faîtage de nouveau parallèle au plus grand côté.
    RidgeDirection,
    /// Hauteur de base de nouveau celle du plus haut mur extérieur.
    BaseHeight,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub roof_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<RoofShape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridge_direction_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eave_overhang: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verge_overhang: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_height: Option<f64>,
    /// Paramètres à rendre automatiques : `ridge_direction`, `base_height`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reset: Vec<Reset>,
}

pub struct RoofUpdate;
impl CommandInfo for RoofUpdate {
    type Input = UpdateInput;
    type Output = RoofOutput;
    const NAME: &'static str = "roof.update";
    const SUMMARY_KEY: &'static str = "roof-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "roof_not_found",
        "no_exterior_walls",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for RoofUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<RoofOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) = find(p, input.roof_id).ok_or_else(|| roof_not_found(input.roof_id))?;
        let mut r = p.levels[li].roofs[ri].clone();
        for x in &input.reset {
            match x {
                Reset::RidgeDirection => r.ridge_direction_deg = None,
                Reset::BaseHeight => r.base_height = None,
            }
        }
        r.shape = input.shape.unwrap_or(r.shape);
        if let Some(d) = pitch_of(Self::NAME, input.pitch_deg, input.pitch_pct)? {
            r.pitch_deg = d;
        }
        r.ridge_direction_deg = input.ridge_direction_deg.or(r.ridge_direction_deg);
        r.eave_overhang = input.eave_overhang.unwrap_or(r.eave_overhang);
        r.verge_overhang = input.verge_overhang.unwrap_or(r.verge_overhang);
        r.thickness = input.thickness.unwrap_or(r.thickness);
        r.base_height = input.base_height.or(r.base_height);
        check(Self::NAME, &r)?;
        let g = geometry(p, &p.levels[li], &r)?;
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        level.roofs[ri] = r;
        Ok(Done {
            output: RoofOutput {
                roof_id: input.roof_id,
                warnings: warnings(&g),
            },
            inverse,
        })
    }
}

// --- roof.delete -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub roof_id: ProjectId,
}

pub struct RoofDelete;
impl CommandInfo for RoofDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "roof.delete";
    const SUMMARY_KEY: &'static str = "roof-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "roof_not_found"];
}

impl Mutation<Workspace> for RoofDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) = find(p, input.roof_id).ok_or_else(|| roof_not_found(input.roof_id))?;
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        level.roofs.remove(ri);
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- roof.restore ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Toitures du niveau, telles quelles.
    pub roofs: Vec<Roof>,
}

pub struct RoofRestore;
impl CommandInfo for RoofRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "roof.restore";
    const SUMMARY_KEY: &'static str = "roof-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for RoofRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let before = std::mem::replace(&mut level.roofs, input.roofs);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: input.level_id,
                    roofs: before,
                },
            ),
        })
    }
}

// --- roof.list -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Niveau ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

/// Pan calculé.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedPan {
    /// Contour du dessus en plan `[[x, y]…]`, sens trigonométrique.
    pub outline: Vec<[f64; 2]>,
    /// Altitudes du dessus aux sommets du contour, en mm.
    pub heights: Vec<f64>,
}

/// Mur pignon prolongé.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedGable {
    pub wall_id: ProjectId,
    /// Altitude du haut du mur (bas du pignon), en mm.
    pub base: f64,
    /// Altitude du sommet du pignon, en mm.
    pub top: f64,
}

/// Toiture calculée.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RoofComputed {
    /// Rectangle couvert (faces extérieures des murs) : quatre coins, sens trigonométrique.
    pub rectangle: Vec<[f64; 2]>,
    pub pans: Vec<ListedPan>,
    /// Faîtage `[[x, y, z], [x, y, z]]` sur le dessus des pans.
    pub ridge: [[f64; 3]; 2],
    /// Altitude de la sous-face au droit de la face extérieure des murs, en mm.
    pub eave_z: f64,
    /// Épaisseur du complexe à la verticale, en mm.
    pub vertical_thickness: f64,
    pub gables: Vec<ListedGable>,
    /// Plans de plafond rampant dérivés de la sous-face (entrée `planes` de `ceiling.set`).
    pub ceiling_planes: Vec<CeilingPlane>,
    /// `roof_simplified`.
    pub warnings: Vec<String>,
}

impl RoofComputed {
    fn of(g: &RoofGeometry, level: &Level) -> Self {
        Self {
            rectangle: g.rect.corners().to_vec(),
            pans: g
                .pans
                .iter()
                .map(|p| ListedPan {
                    outline: p.outline.clone(),
                    heights: p.outline.iter().map(|q| p.top(*q)).collect(),
                })
                .collect(),
            ridge: g.ridge,
            eave_z: g.eave_z,
            vertical_thickness: g.vertical_thickness,
            gables: g
                .gables
                .iter()
                .map(|x| ListedGable {
                    wall_id: x.wall_id,
                    base: x.base,
                    top: x.outline.iter().map(|q| q[1]).fold(x.base, f64::max),
                })
                .collect(),
            ceiling_planes: g.ceiling_planes(level),
            warnings: warnings(g),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedRoof {
    pub roof_id: ProjectId,
    pub level_id: ProjectId,
    /// Paramètres enregistrés.
    pub roof: Roof,
    /// Calcul : absent si la toiture ne peut plus être calculée (murs extérieurs supprimés).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub computed: Option<RoofComputed>,
    /// Code d'erreur du calcul impossible (`no_exterior_walls`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub roofs: Vec<ListedRoof>,
}

pub struct RoofList;
impl CommandInfo for RoofList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "roof.list";
    const SUMMARY_KEY: &'static str = "roof-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for RoofList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut roofs = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            for r in &l.roofs {
                let g = geometry(p, l, r);
                roofs.push(ListedRoof {
                    roof_id: r.id,
                    level_id: l.id,
                    roof: r.clone(),
                    error: g.as_ref().err().map(|e| e.code.to_string()),
                    computed: g.ok().map(|g| RoofComputed::of(&g, l)),
                });
            }
        }
        Ok(ListOutput { roofs })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(RoofGenerate)?;
    reg.register_mutation(RoofUpdate)?;
    reg.register_mutation(RoofDelete)?;
    reg.register_mutation(RoofRestore)?;
    reg.register_query(RoofList)
}
