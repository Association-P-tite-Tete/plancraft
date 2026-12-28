//! Journal des opérations (S14.11) : l'historique du document (`history.list`, S01.3) tel que
//! l'affiche le panneau Journal, la plus récente en tête, avec un résumé traduit, l'origine
//! (vous ou l'assistant) et les objets que chaque opération a créés ou modifiés (repère).

use plancraft_commands::history::Op;
use plancraft_commands::Origin;
use plancraft_model::ProjectId;
use serde::Serialize;
use serde_json::Value;

use crate::home::CREATE_GROUP;

/// Ligne du panneau Journal.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JournalRow {
    pub op_id: String,
    pub command: String,
    /// Résumé traduit : libellé du groupe, sinon action faite (« Mur créé »).
    pub summary: String,
    /// `user` (interface, ligne de commande) ou `agent` (assistant par MCP) (REQ-02).
    pub origin: &'static str,
    /// Opération annulée (à rétablir) : affichée grisée et barrée.
    pub undone: bool,
}

/// Étiquette d'origine d'une opération (REQ-02).
pub fn origin(o: Origin) -> &'static str {
    match o {
        Origin::Mcp => "agent",
        Origin::Ui | Origin::Cli => "user",
    }
}

/// Préfixe des résumés d'une action faite (S24.25/REQ-08).
pub const DONE: &str = "journal-done-";

/// Clé du résumé d'une action faite : `wall.finish_zone.create` →
/// `journal-done-wall-finish-zone-create`.
pub fn done_key(command: &str) -> String {
    format!("{DONE}{}", command.replace(['.', '_'], "-"))
}

/// Début d'un résumé de commande, jusqu'à la première précision (« Trace des murs droits
/// suivant une ligne de points, raccordés… » → « Trace des murs droits suivant une ligne de
/// points »).
pub fn short_summary(text: &str) -> String {
    let cut = [" (", " ;", " :", ",", "."]
        .iter()
        .filter_map(|sep| text.find(sep))
        .min()
        .unwrap_or(text.len());
    text[..cut].trim().to_owned()
}

/// Ligne d'une opération ; `summary` donne le résumé traduit d'une commande.
pub fn row(op: &Op, summary: impl Fn(&str) -> String) -> JournalRow {
    JournalRow {
        op_id: op.op_id.clone(),
        command: op.command.clone(),
        summary: match &op.group {
            // Création depuis l'accueil : son libellé est le nom de la commande, pas un texte.
            Some(g) if g.label == CREATE_GROUP => summary(CREATE_GROUP),
            Some(g) if !g.label.is_empty() => g.label.clone(),
            _ => summary(&op.command),
        },
        origin: origin(op.origin),
        undone: op.undone,
    }
}

/// Identifiants d'objets cités par une opération (entrée rejouée, identifiants générés compris,
/// et entrée de son inverse), sans doublon, dans l'ordre de lecture (REQ-06).
pub fn cited_ids(op: &Op) -> Vec<ProjectId> {
    fn walk(v: &Value, out: &mut Vec<ProjectId>) {
        match v {
            Value::String(s) => {
                if let Ok(id) = s.parse::<ProjectId>() {
                    if !out.contains(&id) {
                        out.push(id);
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::Object(m) => m.values().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&op.input, &mut out);
    walk(&op.inverse.input, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_court() {
        assert_eq!(
            short_summary("Trace des murs droits suivant une ligne de points, raccordés en L."),
            "Trace des murs droits suivant une ligne de points"
        );
        assert_eq!(
            short_summary("Modifie un mur (extrémités, épaisseur) ; les raccords suivent."),
            "Modifie un mur"
        );
        assert_eq!(short_summary("Sans précision"), "Sans précision");
    }
}
