//! Déclaration d'une commande (S02.1/REQ-01, REQ-07, REQ-08).

use schemars::JsonSchema;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;

use crate::CommandError;

/// Nature d'une commande, d'après le trait qu'elle implémente (REQ-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Lecture seule : reçoit le contexte en lecture (`&C`), ne peut pas le modifier.
    Read,
    /// Modifiante : reçoit le contexte en écriture et rend l'opération inverse (annulable).
    Write,
    /// Session : agit sur l'espace de travail (créer, ouvrir, fermer un document, écrire un
    /// fichier) sans modifier le contenu d'un projet. Pas d'inverse, hors historique
    /// (« Annulation : sans objet » dans les contrats de S01.1 et S01.2).
    Session,
}

/// Opération qui annule une commande modifiante : une commande du registre et son entrée.
///
/// Valeur opaque pour le registre ; l'historique (S01.3) la stocke et l'exécute pour annuler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Inverse {
    pub command: String,
    pub input: Value,
}

impl Inverse {
    /// Inverse qui appelle `command` avec `input` (sérialisé en JSON).
    pub fn new(command: &str, input: impl Serialize) -> Self {
        Self {
            command: command.to_owned(),
            input: serde_json::to_value(input).expect("entrée d'inverse sérialisable"),
        }
    }
}

/// Résultat d'une commande modifiante : sa sortie et son inverse (REQ-08).
#[derive(Debug, Clone, PartialEq)]
pub struct Done<O> {
    pub output: O,
    pub inverse: Inverse,
}

/// Description commune à toutes les commandes.
pub trait CommandInfo {
    /// Entrée, désérialisée après validation contre son schéma JSON.
    type Input: DeserializeOwned + JsonSchema;
    /// Sortie, sérialisée en JSON.
    type Output: Serialize + JsonSchema;
    /// Nom stable `domaine.verbe` en minuscules ASCII (REQ-01).
    const NAME: &'static str;
    /// Clé de traduction du résumé, affiché par `command.list`.
    const SUMMARY_KEY: &'static str;
    /// Codes d'erreur que la commande peut renvoyer (hors erreurs du registre).
    const ERRORS: &'static [&'static str] = &[];
    /// Exemples d'appel publiés dans le catalogue et vérifiés en CI (S02.5/REQ-04, REQ-08).
    const EXAMPLES: &'static [Example] = &[];
    /// Commande longue (rendu HD, export, import) : un client MCP qui déclare l'extension Tasks
    /// la reçoit en tâche suivie, et elle publie sa progression par
    /// [`Workspace::progress`](crate::Workspace::progress) (S02.6/REQ-02).
    const LONG_RUNNING: bool = false;
    /// Points où la commande demande une validation par
    /// [`Workspace::ask`](crate::Workspace::ask) (S02.7/REQ-08).
    const CONFIRMS: &'static [crate::confirm::ConfirmPoint] = &[];
}

/// Exemple d'appel d'une commande : entrée et sortie attendue, en texte JSON.
///
/// Exécuté sur un espace de travail neuf où `project.new {"name": "Maison"}` a ouvert le document
/// `doc-1`, avec une horloge et un aléa fixes : la sortie est toujours la même (S02.5/REQ-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Example {
    /// Entrée JSON.
    pub input: &'static str,
    /// Sortie JSON attendue.
    pub output: &'static str,
}

/// Commande en lecture seule sur un contexte `C`.
pub trait Query<C>: CommandInfo + Send + Sync + 'static {
    fn run(&self, input: Self::Input, ctx: &C) -> Result<Self::Output, CommandError>;
}

/// Commande modifiante sur un contexte `C` : elle rend son inverse.
///
/// Elle peut échouer après avoir modifié le contexte : le registre restaure alors l'état
/// d'avant l'appel (REQ-06), la commande n'a pas à se nettoyer elle-même.
pub trait Mutation<C>: CommandInfo + Send + Sync + 'static {
    fn run(&self, input: Self::Input, ctx: &mut C) -> Result<Done<Self::Output>, CommandError>;

    /// Entrée à enregistrer dans l'historique pour un rejeu déterministe (S01.3) : une commande
    /// qui génère des identifiants les y ajoute (tirés de `output`), pour que le rejeu les
    /// réutilise au lieu d'en générer d'autres. Par défaut : l'entrée telle quelle.
    fn recorded_input(&self, input: &Value, output: &Self::Output) -> Value {
        let _ = output;
        input.clone()
    }
}

/// Origine d'une exécution, notée dans l'historique (S01.3/REQ-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// Interface graphique (valeur par défaut de `Registry::execute`).
    Ui,
    /// Ligne de commande `plancraft-cli`.
    Cli,
    /// Serveur MCP (agent IA).
    Mcp,
}

/// Opération modifiante réussie, transmise à l'enregistreur du registre (historique).
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub command: String,
    /// Entrée à rejouer (voir [`Mutation::recorded_input`]).
    pub input: Value,
    pub inverse: Inverse,
    pub origin: Origin,
}

/// Commande de session sur un contexte `C` : elle modifie l'espace de travail, pas un projet.
///
/// Comme une commande modifiante, elle travaille sur une copie remise en place seulement si
/// elle réussit (REQ-06), mais elle ne rend pas d'inverse.
pub trait Session<C>: CommandInfo + Send + Sync + 'static {
    fn run(&self, input: Self::Input, ctx: &mut C) -> Result<Self::Output, CommandError>;
}

/// Vérifie qu'un nom suit `domaine.verbe` : au moins deux segments `[a-z0-9_]+` séparés par des
/// points, le domaine commençant par une lettre (ex. `wall.create`, `room.label.update`,
/// `view.3d.set_camera`).
pub fn is_valid_name(name: &str) -> bool {
    let mut segments = 0;
    for seg in name.split('.') {
        let mut chars = seg.chars();
        match chars.next() {
            Some(c) if c.is_ascii_lowercase() => {}
            Some(c) if c.is_ascii_digit() && segments > 0 => {}
            _ => return false,
        }
        if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            return false;
        }
        segments += 1;
    }
    segments >= 2
}
