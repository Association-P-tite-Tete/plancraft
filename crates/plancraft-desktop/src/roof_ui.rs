//! Pose des lucarnes et des fenêtres de toit à la souris (S15.10) : emprise sous le pointeur,
//! refus affiché, pose au clic.
//!
//! La visée, l'entrée de la commande et ses refus viennent de `roof_opening::aim` : rien n'est
//! décidé ici (INV-1).

use plancraft_commands::roof_opening::{aim, Aim, PLACE_COMMANDS};
use plancraft_model::ProjectId;
use serde_json::json;

use crate::{Desktop, Strokes, Tool, UiError};

/// Visée en cours : point du pointeur et résultat de l'essai.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub cursor: [f64; 2],
    pub aim: Aim,
}

impl Desktop {
    /// Commande de pose sur un pan de l'outil actif, s'il en est une.
    pub(crate) fn roof_command(&self) -> Option<&'static str> {
        match &self.tool {
            Tool::Gesture(t) if PLACE_COMMANDS.contains(&t.command) => Some(t.command),
            _ => None,
        }
    }

    /// Emprise proposée sous le pointeur (REQ-06).
    pub fn roof_preview(&self) -> Option<&Preview> {
        self.roof_preview.as_ref()
    }

    /// Recalcule l'emprise pour le pointeur au point `cursor` ; `None` hors d'une toiture.
    pub(crate) fn update_roof_preview(&mut self, cursor: [f64; 2]) {
        self.roof_preview = self.aim_roof(cursor).map(|aim| Preview { cursor, aim });
    }

    fn aim_roof(&self, cursor: [f64; 2]) -> Option<Aim> {
        let command = self.roof_command()?;
        let Tool::Gesture(t) = &self.tool else {
            return None;
        };
        let doc = self.doc.clone()?;
        let level: ProjectId = serde_json::from_value(json!(self.active_level()?)).ok()?;
        let ws = self.ws();
        aim(&ws, &doc, level, cursor, command, &t.params)
    }

    /// Réglage changé pendant la visée (type, dimensions) : l'emprise suit.
    pub(crate) fn refresh_roof_preview(&mut self) {
        if let Some(cursor) = self.roof_preview.as_ref().map(|p| p.cursor) {
            self.update_roof_preview(cursor);
        }
    }

    /// Traits de l'emprise (mm) et leur couleur.
    pub fn roof_strokes(&self) -> Option<(Strokes, [u8; 4])> {
        let p = &self.roof_preview.as_ref()?.aim;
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
        let Some(p) = self.roof_preview.clone() else {
            return Err(self.ui_error("roof_opening_no_roof", "roof-opening-no-roof", json!({})));
        };
        if let Some(e) = &p.aim.error {
            return Err(self.error(e));
        }
        self.execute(command, p.aim.input)?;
        if let Tool::Gesture(t) = &mut self.tool {
            t.done();
        }
        self.update_roof_preview(p.cursor);
        self.publish_gesture();
        Ok(())
    }
}
