//! Cloisons : `partition.create` (S03.3).
//!
//! Une cloison est un mur de catégorie `partition` portant un type de cloison (plaques sur
//! ossature). Ses extrémités s'accrochent aux faces des murs proches ; elle s'arrête sur la face
//! d'un mur qu'elle touche sans le couper (raccord en T de `plancraft-geom`). `wall.update`,
//! `wall.delete` et `wall.set_type` s'appliquent aux cloisons comme aux murs.

use plancraft_model::{ProjectId, WallAlignment, WallCategory};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::Workspace;
use crate::wall::{invalid, level_not_found, CreateInput, CreateOutput, WallCreate};
use crate::{CommandError, CommandInfo, Done, Example, Mutation, Registry};

/// Type « Cloison 72/48 » de la bibliothèque (`data/walltypes/fr.json`), appliqué par défaut
/// (REQ-02).
pub const DEFAULT_PARTITION_TYPE: &str = "0193d2a0-0000-7000-8000-000000000011";

/// Tolérance d'accrochage par défaut des extrémités, en mm (REQ-03).
pub const DEFAULT_SNAP: f64 = 50.0;

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartitionInput {
    /// Document visé.
    pub doc: String,
    /// Niveau qui reçoit les cloisons.
    pub level_id: ProjectId,
    /// Points de la ligne tracée `[x, y]` en mm : N points donnent N−1 cloisons raccordées.
    #[schemars(length(min = 2))]
    pub points: Vec<[f64; 2]>,
    /// Relier aussi le dernier point au premier (au moins 3 points).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<bool>,
    /// Hauteur en mm ; par défaut la hauteur d'étage du niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: Option<f64>,
    /// `center` (défaut), `left` ou `right`, comme pour `wall.create`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<WallAlignment>,
    /// Type de cloison (un type de mur du projet) ; par défaut la cloison 72/48.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partitiontype_id: Option<ProjectId>,
    /// Distance en mm sous laquelle une extrémité se pose sur la face d'un mur (défaut 50 ;
    /// 0 : pas d'accrochage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub snap: Option<f64>,
    /// Identifiants imposés, un par cloison créée (rejeu) ; par défaut de nouveaux.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_ids: Option<Vec<ProjectId>>,
}

pub struct PartitionCreate;
impl CommandInfo for PartitionCreate {
    type Input = PartitionInput;
    type Output = CreateOutput;
    const NAME: &'static str = "partition.create";
    const SUMMARY_KEY: &'static str = "partition-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "walltype_not_found",
        "wall_too_short",
        "invalid_input",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "points": [[0, 0], [3000, 0]]}"#,
        output: r#"{"wall_ids": ["01a24f84-4c00-7000-8000-000000000003"]}"#,
    }];
}

impl Mutation<Workspace> for PartitionCreate {
    fn run(
        &self,
        input: PartitionInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let type_id = match input.partitiontype_id {
            Some(id) => id,
            None => DEFAULT_PARTITION_TYPE
                .parse()
                .expect("identifiant fixe valide"),
        };
        let snap = input.snap.unwrap_or(DEFAULT_SNAP);
        if snap.is_nan() || snap < 0.0 {
            return Err(invalid(Self::NAME, "/snap"));
        }
        let p = &ws.doc(&input.doc)?.project;
        let level = p
            .levels
            .iter()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let thickness = p
            .wall_types
            .iter()
            .find(|t| t.id == type_id)
            .ok_or_else(|| {
                CommandError::new("walltype_not_found")
                    .param("walltype_id", type_id.to_string())
                    .at("/partitiontype_id")
            })?
            .thickness();
        // Extrémités accrochées aux faces des murs existants (REQ-03), sans changer la direction
        // de la cloison (#535).
        let mut points = input.points.clone();
        if snap > 0.0 && !input.closed.unwrap_or(false) && points.len() >= 2 {
            let last = points.len() - 1;
            for (i, from) in [(0, 1), (last, last - 1)] {
                // Direction du tracé demandé, avant l'accrochage de l'autre bout.
                if let Some(q) = plancraft_geom::snap_end(
                    points[i],
                    input.points[from],
                    &level.walls,
                    &p.wall_types,
                    snap,
                ) {
                    points[i] = q;
                }
            }
        }
        let done = WallCreate.run(
            CreateInput {
                doc: input.doc.clone(),
                level_id: input.level_id,
                points,
                closed: input.closed,
                thickness: Some(thickness),
                height: input.height,
                alignment: input.alignment,
                wall_ids: input.wall_ids,
            },
            ws,
        )?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .expect("niveau vérifié");
        for w in level
            .walls
            .iter_mut()
            .filter(|w| done.output.wall_ids.contains(&w.id))
        {
            w.category = WallCategory::Partition;
            w.walltype_id = Some(type_id);
        }
        Ok(done)
    }

    /// Identifiants enregistrés : le rejeu recrée les mêmes cloisons.
    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["wall_ids"] = serde_json::to_value(&output.wall_ids).expect("identifiants");
        v
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(PartitionCreate)
}
