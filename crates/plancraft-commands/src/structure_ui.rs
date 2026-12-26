//! Aides du métier Structure pour l'interface (S24.5) : `structure.room_outline`, qui rend le
//! contour de la pièce fermée sous un point (Maj+clic des outils à contour), et le contrôle d'un
//! escalier proposé, calculé sur une copie du document sans rien poser (aperçu de l'outil
//! Escalier).

use plancraft_model::{ProjectId, RoomState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::project::{Document, Workspace};
use crate::room::{ListInput, RoomList};
use crate::stair::{CheckInput, CheckOutput, StairCheckCmd, StairCreate};
use crate::{CommandError, CommandInfo, Mutation, Query, Registry};

/// Point dans un anneau (règle pair-impair).
fn in_ring(p: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let n = ring.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

// --- structure.room_outline ------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OutlineInput {
    /// Document visé.
    pub doc: String,
    /// Niveau des pièces.
    pub level_id: ProjectId,
    /// Point cliqué, en mm.
    pub point: [f64; 2],
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct OutlineOutput {
    pub room_id: ProjectId,
    /// Anneau extérieur de la pièce, sans répéter le premier sommet, en mm.
    pub polygon: Vec<[f64; 2]>,
}

/// `structure.room_outline` (REQ-02, REQ-03) : contour de la pièce fermée qui contient le point,
/// tel que `room.list` le donne (face intérieure des doublages comprise).
pub struct StructureRoomOutline;
impl CommandInfo for StructureRoomOutline {
    type Input = OutlineInput;
    type Output = OutlineOutput;
    const NAME: &'static str = "structure.room_outline";
    const SUMMARY_KEY: &'static str = "structure-room_outline-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "level_not_found", "structure_no_room"];
}

impl Query<Workspace> for StructureRoomOutline {
    fn run(&self, input: OutlineInput, ws: &Workspace) -> Result<OutlineOutput, CommandError> {
        let rooms = RoomList.run(
            ListInput {
                doc: input.doc,
                level_id: Some(input.level_id),
                phase: None,
            },
            ws,
        )?;
        let room = rooms
            .rooms
            .into_iter()
            .filter(|r| r.state == RoomState::Closed)
            .find(|r| {
                r.polygon.first().is_some_and(|o| in_ring(input.point, o))
                    && !r.polygon[1..].iter().any(|h| in_ring(input.point, h))
            })
            .ok_or_else(|| CommandError::new("structure_no_room").at("/point"))?;
        let mut polygon = room.polygon.into_iter().next().unwrap_or_default();
        if polygon.len() > 1 && polygon.first() == polygon.last() {
            polygon.pop();
        }
        Ok(OutlineOutput {
            room_id: room.room_id,
            polygon,
        })
    }
}

// --- contrôle d'un escalier proposé ----------------------------------------------------------

/// Contrôle (REQ-08, REQ-09) de l'escalier que poserait `stair.create` avec `input` : la pose et
/// `stair.check` s'exécutent sur une copie du document, sans historique ; le projet n'est pas
/// touché. Les seuils viennent du référentiel, comme pour un escalier posé (INV-7). Sortie : celle
/// de `stair.create` (`riser_height`, `going`, `footprint`…) plus `checks` de `stair.check`.
pub fn stair_preview(ws: &Workspace, input: &Value) -> Result<Value, CommandError> {
    let doc = input["doc"].as_str().unwrap_or_default();
    let project = ws.doc(doc)?.project.clone();
    let mut scratch = ws.scratch();
    let id = scratch.insert(Document::new(project));
    let mut create = input.clone();
    create["doc"] = json!(id);
    let create = serde_json::from_value(create).map_err(|e| {
        CommandError::new("invalid_input")
            .param("command", StairCreate::NAME)
            .param("field", e.to_string())
    })?;
    let done = StairCreate.run(create, &mut scratch)?;
    let check: CheckOutput = StairCheckCmd.run(
        CheckInput {
            doc: id,
            stair_id: done.output.stair_id,
        },
        &scratch,
    )?;
    let mut out = serde_json::to_value(&done.output).expect("sortie sérialisable");
    out["checks"] = serde_json::to_value(&check.checks).expect("contrôles sérialisables");
    Ok(out)
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(StructureRoomOutline)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_dans_un_anneau() {
        let r = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]];
        assert!(in_ring([100.0, 100.0], &r));
        assert!(!in_ring([5000.0, 100.0], &r));
    }
}
