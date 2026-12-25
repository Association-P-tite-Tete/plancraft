//! Accroche visée sous le curseur (S24.10) : `dimension.anchor_at`.
//!
//! Les outils de cote posés à la souris passent aux commandes une accroche d'objet
//! (`{object_id, ref}`) quand le clic tombe près d'un point remarquable d'un objet, sinon un
//! point libre (REQ-02 à REQ-04). Les points candidats sont ceux que
//! `plancraft_geom::annotation` sait résoudre : une cote accrochée suit donc l'objet. La
//! tolérance arrive en mm : l'interface convertit ses pixels écran selon le zoom.

use std::collections::BTreeSet;

use plancraft_geom::annotation::{self, Place};
use plancraft_model::{Anchor, AnchorRef, Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry};

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnchorAtInput {
    /// Document visé.
    pub doc: String,
    /// Vue : vue plan (son niveau actif) ou identifiant d'élévation.
    pub view_id: String,
    /// Point sous le curseur, en mm de la vue (`[u, z]` dans une élévation).
    pub point: [f64; 2],
    /// Distance maximale entre le curseur et le point d'accroche, en mm du projet.
    #[schemars(range(min = 0.0))]
    pub tolerance_mm: f64,
    /// Ignore les objets masqués à l'écran (`view.visibility.set`) ; sans ce choix, tout objet du
    /// niveau peut servir d'accroche.
    #[serde(default)]
    pub screen_filters: bool,
}

/// Accroche d'objet trouvée : objet et point de l'objet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PickedAnchor {
    pub object_id: ProjectId,
    #[serde(rename = "ref")]
    pub reference: AnchorRef,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AnchorAtOutput {
    /// Accroche d'objet la plus proche dans la tolérance ; absente : point libre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<PickedAnchor>,
    /// Point d'accroche (celui de l'objet) ou point libre donné.
    pub point: [f64; 2],
}

pub struct DimensionAnchorAt;
impl CommandInfo for DimensionAnchorAt {
    type Input = AnchorAtInput;
    type Output = AnchorAtOutput;
    const NAME: &'static str = "dimension.anchor_at";
    const SUMMARY_KEY: &'static str = "dimension-anchor-at-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found", "invalid_input"];
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "view_id": "plan", "point": [3980.0, 1500.0], "tolerance_mm": 100.0}"#,
        output: r#"{"point": [3980.0, 1500.0]}"#,
    }];
}

/// Points d'accroche candidats d'un niveau : extrémités, coins et milieu des murs, bords et
/// milieu des ouvertures.
fn candidates(p: &Project, place: Place) -> Vec<(PickedAnchor, [f64; 2])> {
    let Place::Plan(level) = place else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut push = |object_id: ProjectId, reference: AnchorRef| {
        let a = Anchor {
            object_id: Some(object_id),
            reference: Some(reference),
            point: None,
        };
        if let Some(q) = annotation::anchor_point(p, place, &a) {
            out.push((
                PickedAnchor {
                    object_id,
                    reference,
                },
                q,
            ));
        }
    };
    for w in &level.walls {
        for r in [
            AnchorRef::Start,
            AnchorRef::End,
            AnchorRef::StartLeft,
            AnchorRef::StartRight,
            AnchorRef::EndLeft,
            AnchorRef::EndRight,
            AnchorRef::Center,
        ] {
            push(w.id, r);
        }
        for o in &w.openings {
            for r in [AnchorRef::Start, AnchorRef::End, AnchorRef::Center] {
                push(o.id, r);
            }
        }
    }
    out
}

/// Accroche la plus proche de `point` dans la tolérance `tol` (mm) ; à distance égale, la
/// première déclarée (extrémité avant coin, coin avant milieu). Les objets `masked` sont ignorés.
pub fn anchor_at(
    p: &Project,
    place: Place,
    point: [f64; 2],
    tol: f64,
    masked: &BTreeSet<ProjectId>,
) -> AnchorAtOutput {
    let best = candidates(p, place)
        .into_iter()
        .filter(|(a, _)| !masked.contains(&a.object_id))
        .map(|(a, q)| (a, q, (q[0] - point[0]).hypot(q[1] - point[1])))
        .filter(|(_, _, d)| *d <= tol)
        .fold(None::<(PickedAnchor, [f64; 2], f64)>, |acc, c| match acc {
            Some(b) if b.2 <= c.2 + 1e-9 => Some(b),
            _ => Some(c),
        });
    match best {
        Some((a, q, _)) => AnchorAtOutput {
            anchor: Some(a),
            point: q,
        },
        None => AnchorAtOutput {
            anchor: None,
            point,
        },
    }
}

impl Query<Workspace> for DimensionAnchorAt {
    fn run(&self, input: AnchorAtInput, ws: &Workspace) -> Result<AnchorAtOutput, CommandError> {
        if !(input.point[0].is_finite() && input.point[1].is_finite())
            || !input.tolerance_mm.is_finite()
            || input.tolerance_mm < 0.0
        {
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("command", Self::NAME)
                .param("field", "/point")
                .param("detail", "point, tolerance_mm >= 0")
                .at("/point"));
        }
        let t = crate::dimension::target(ws, &input.doc, &input.view_id)?;
        let p = &ws.doc(&input.doc)?.project;
        let place = crate::annotation::place(p, t.id())
            .ok_or_else(|| crate::view::view_not_found(&input.view_id))?;
        let masked = if input.screen_filters {
            let hidden = crate::visibility::hidden(ws, &input.doc, &input.view_id);
            crate::visibility::masked(p, &hidden)
        } else {
            BTreeSet::new()
        };
        Ok(anchor_at(
            p,
            place,
            input.point,
            input.tolerance_mm,
            &masked,
        ))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(DimensionAnchorAt)
}
