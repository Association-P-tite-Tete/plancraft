//! Pose des lucarnes et des fenêtres de toit à la souris (S15.10) : emprise sous le pointeur,
//! refus affiché, pose au clic.
//!
//! La visée, l'entrée de la commande et ses refus viennent de `roof_opening::aim` : rien n'est
//! décidé ici (INV-1).

use plancraft_commands::roof_opening::{aim, holds, outlines, Aim, PLACE_COMMANDS};
use plancraft_model::ProjectId;
use plancraft_render::interactive::PlanFrame;
use serde_json::json;

use crate::{Desktop, Strokes, Tool, UiError};

/// Visée en cours : point du pointeur et résultat de l'essai.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub cursor: [f64; 2],
    pub aim: Aim,
    plan: Plan,
}

/// Pointeur à viser, sur le plan où il se trouvait.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pending {
    cursor: [f64; 2],
    plan: Plan,
}

/// Plan montré : le niveau affiché, et `true` pour le plan de toiture.
type Plan = (Option<ProjectId>, bool);

/// Toiture, pan et, s'il y en a un, lucarne ou fenêtre de toit sous un point du plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hit {
    pub roof: ProjectId,
    pub plane: u32,
    pub opening: Option<ProjectId>,
}

impl Desktop {
    /// Contours des lucarnes et des fenêtres de toit sélectionnées, en pixels (REQ-08).
    pub(crate) fn selected_openings(&self, frame: &PlanFrame) -> Vec<Vec<[f64; 2]>> {
        let ids = self.selected_ids();
        let (shown, all) = (self.active_level(), self.roof_plan());
        self.project_of_doc(|p| {
            // Celles du niveau affiché, ou toutes dans le plan de toiture.
            let on = |id| {
                let mut levels = p.levels.iter().filter(|l| all || Some(l.id) == shown);
                levels.any(|l| l.roofs.iter().any(|r| holds(r, id)))
            };
            ids.iter()
                .filter(|id| on(**id))
                .flat_map(|id| outlines(p, *id))
                .map(|o| {
                    let ring = o.iter().chain(o.first());
                    ring.map(|q| frame.to_screen(*q)).collect()
                })
                .collect()
        })
        .unwrap_or_default()
    }

    /// Commande de pose sur un pan de l'outil actif, s'il en est une.
    pub(crate) fn roof_command(&self) -> Option<&'static str> {
        match &self.tool {
            Tool::Gesture(t) if PLACE_COMMANDS.contains(&t.command) => Some(t.command),
            _ => None,
        }
    }

    /// Emprise proposée sous le pointeur (REQ-06) ; aucune hors d'une toiture. La pose n'est
    /// essayée qu'ici, au dessin de l'image : plusieurs mouvements entre deux images n'en
    /// demandent qu'une.
    pub fn roof_preview(&mut self) -> Option<&Preview> {
        let plan = self.shown_plan();
        if let Some(p) = self.roof_aim.take().filter(|p| p.plan == plan) {
            self.roof_preview = self.aim_roof(p.cursor).map(|aim| Preview {
                cursor: p.cursor,
                aim,
                plan,
            });
        }
        // Un autre niveau est affiché : l'emprise n'y a pas de sens.
        if self.roof_preview.as_ref().is_some_and(|p| p.plan != plan) {
            self.roof_preview = None;
        }
        self.roof_preview.as_ref()
    }

    fn shown_plan(&self) -> Plan {
        (self.active_level(), self.roof_plan())
    }

    /// Le pointeur est au point `cursor` : l'emprise le suivra à la prochaine image.
    pub(crate) fn track_roof(&mut self, cursor: [f64; 2]) {
        let plan = self.shown_plan();
        self.roof_aim = Some(Pending { cursor, plan });
    }

    pub(crate) fn forget_roof_preview(&mut self) {
        self.roof_preview = None;
        self.roof_aim = None;
    }

    fn aim_roof(&mut self, cursor: [f64; 2]) -> Option<Aim> {
        let command = self.roof_command()?;
        let on = self.roof_at(cursor)?;
        let Tool::Gesture(t) = &self.tool else {
            return None;
        };
        let doc = self.doc.clone()?;
        // Avant de prendre le projet : l'échelle de la vue le lit aussi.
        let near = crate::SNAP_PX / self.px_per_mm();
        let ws = self.ws();
        aim(&ws, &doc, on, (cursor, near), command, &t.params)
    }

    /// Réglage changé pendant la visée (type, dimensions) : l'emprise suit.
    pub(crate) fn refresh_roof_preview(&mut self) {
        if self.roof_aim.is_none() {
            let last = self.roof_preview.as_ref();
            self.roof_aim = last.map(|p| Pending {
                cursor: p.cursor,
                plan: p.plan,
            });
        }
    }

    /// Traits de l'emprise (mm) et leur couleur.
    pub fn roof_strokes(&mut self) -> Option<(Strokes, [u8; 4])> {
        // Toit d'annexe (S15.15) : la pièce sous le pointeur, que le clic couvrira.
        if matches!(&self.tool, Tool::Gesture(t) if t.host == Some("room")) {
            let room = self.room_at(self.cursor?)?;
            let rings = self.project_of_doc(|p| {
                let mut rooms = p.levels.iter().flat_map(|l| &l.rooms);
                rooms.find(|r| r.id == room).map(|r| r.polygon.clone())
            })??;
            let rings = rings.iter();
            let closed = rings.map(|r| r.iter().chain(r.first()).copied().collect());
            return Some((
                closed.collect(),
                plancraft_render::opening_preview::rgba(false),
            ));
        }
        let p = &self.roof_preview()?.aim;
        let closed = p
            .outlines
            .iter()
            .map(|o| o.iter().chain(o.first()).copied().collect())
            .collect();
        Some((
            closed,
            plancraft_render::opening_preview::rgba(p.error.is_some()),
        ))
    }

    /// Pose l'objet visé (REQ-05) : refus traduit, sans rien poser, s'il sort du pan (REQ-07) ;
    /// l'outil reste actif pour le suivant.
    pub(crate) fn place_on_roof(&mut self) -> Result<(), UiError> {
        let Some(command) = self.roof_command() else {
            return Ok(());
        };
        let Some(p) = self.roof_preview().cloned() else {
            return Err(self.ui_error("no_roof_here", "roof-tool-no-roof", json!({})));
        };
        if let Some(e) = &p.aim.error {
            return Err(self.error(e));
        }
        self.execute(command, p.aim.input)?;
        if let Tool::Gesture(t) = &mut self.tool {
            t.done();
        }
        self.track_roof(p.cursor);
        self.publish_gesture();
        Ok(())
    }
}
