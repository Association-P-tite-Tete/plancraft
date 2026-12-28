//! Cœur de l'application de bureau PlanCraft (S14.1), sans dépendance à la fenêtre : la coquille
//! Tauri (`apps/desktop`) lui passe souris, clavier et menus, affiche ce qu'il rend.
//!
//! - Tout passe par le registre (INV-2) : ouvrir, dessiner, sélectionner, modifier dans
//!   l'inspecteur sont des commandes, notées dans le journal avec leur origine (REQ-04, REQ-06).
//! - L'espace de travail est partagé avec le pont MCP (`plancraft-cli mcp --connect`) : ce que
//!   fait l'assistant apparaît dans la vue et le journal (REQ-14).
//! - Un seul document par fenêtre.

pub mod annotate;
#[cfg(not(target_arch = "wasm32"))]
mod autosave;
pub mod commandbar;
pub mod elec_ui;
pub mod energy_ui;
pub mod export;
pub mod gesture;
pub mod handles;
pub mod help;
pub mod home;
pub mod inspector;
pub mod journal;
pub mod keyboard;
pub mod lang;
pub mod layout;
pub mod log;
pub mod model_import;
pub mod openings;
pub mod palette;
pub mod phase;
pub mod plumb_ui;
pub mod proposal;
pub mod renovation;
pub mod replace;
pub mod roof_ui;
pub mod selection;
pub mod sheet_editor;
pub mod sketch_ui;
pub mod structure;
mod sun;
pub mod task;
pub mod touch;
pub mod views;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::active_tool::{self, ActiveTool};
use plancraft_commands::selection::SelectionOutput;
use plancraft_commands::visibility::{self, Trade};
use plancraft_commands::{i18n, CommandError, Env, Origin, Registry, Workspace};
#[cfg(not(target_arch = "wasm32"))]
use plancraft_mcp::bridge::{self, Bridge};
#[cfg(not(target_arch = "wasm32"))]
use plancraft_mcp::{CallOutcome, PlanCraftServer};
use plancraft_model::ProjectId;
use plancraft_render::gpu::Adapter;
use plancraft_render::grid::AnchorMark;
use plancraft_render::interactive::{self, PlanFrame};
use plancraft_render::tools::{wall_snap_targets, SnapTarget, ToolEvent, WallTool};
#[cfg(not(target_arch = "wasm32"))]
use plancraft_render::Image;
use plancraft_render::PlanRenderer;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::inspector::Form;
use crate::journal::JournalRow;
use crate::log::{CommandLog, LogEntry, LogOrigin};

/// Panneau déclaré qui liste les remarques (`data/ui/panels.json`, S14.17).
const ISSUES_PANEL: &str = "issues";
/// Vue plan du document affichée au centre.
pub const PLAN_VIEW: &str = "plan";

/// Préfixes des clés de l'interface (catalogues `app`, `menu`, `inspector`, `dialog`, `tool`,
/// `status`, `log`).
pub const UI_PREFIXES: &[&str] = &[
    "about-",
    "app-",
    "menu-",
    "inspector-",
    "dialog-unsaved-",
    "tool-",
    "trade-",
    "icon-",
    "legend-phase-",
    "journal-",
    "status-",
    "log-",
    "panel-",
    "material-panel-",
    "material-brush-",
    "material-texture-",
    "levels-",
    "layers-",
    "views-",
    "sheet-editor-",
    "mode-",
    "theme-",
    "commandbar-",
    "gesture-",
    "prefs-",
    "home-",
    "keymap-",
    "newproject-",
    "opening-hint-",
    "opening-handle-",
    "edit-hint-",
    "variant-",
    "structure-",
    "sketch-hint-",
    "sketch-accept",
    "sketch-redo",
    "sketch-angles",
    "dimension-hint-",
    "renovation-",
    "replace_all-",
    "web-",
    "recovery-",
    "crash-",
    "drop-",
    "model-import-",
    "diagnostic-type-",
    "survey-",
    "diagnostic-status-",
    "diagnostic-usage-",
    "dossier-section-",
    // Panneau Désordres (S24.19).
    "defect-panel-",
    "defect-photo-",
    "defect-severity-",
    // Visite guidée (S25.6).
    "tour-",
    // Barre du bas du téléphone (S14.18).
    "nav-",
    // Panneau Remarques (S14.17).
    "issue-panel-",
    // Panneau Tableau (S24.8) : types d'appareils, usages des circuits.
    "elec-kind-",
    "elec-circuit-usage-",
    "elec-panel-equipment-",
    // Messages de `elec.check` dans le panneau Conformité (S08.4).
    "elec-check-finding-",
    "room-usage-",
    "opening-kind-",
    // Types par petits dessins (S15.10).
    "dormer-kind-",
    "dormer-placement-",
    "roof-window-operation-",
    "roof-type-",
    // Listes de la barre de commande : toit, lucarne, trémie, raccord.
    "roof-shape-",
    "slab-opening-usage-",
    "plumb-connection-",
    "plumb-fixture-kind-",
    "lot-kind-",
    "defect-kind-",
    "kitchen-appliance-kind-",
    "kitchen-cabinet-kind-",
    "schedule-category-",
    "finding-",
    "profile-",
    "checks-",
    "takeoff-category-",
    "warning-",
    "assistant-",
    "proposal-banner-",
    "a11y-",
    // Panneau Objets (S24.22).
    "outline-",
    "export-dialog-",
    "export-format-",
    "export-option-",
    "export-value-",
    "print-dialog-",
    "site-panel-",
    "site-north",
    "site-altitude-",
    // Panneau Aide (S25.4).
    "help-panel-",
    "energy-",
    "hvac-type-",
];

/// Repères de construction d'un niveau, pour l'accrochage des outils (S24.18).
fn level_guides(
    p: &plancraft_model::Project,
    level: ProjectId,
) -> Vec<plancraft_render::snap::GuideLine> {
    p.levels
        .iter()
        .filter(|l| l.id == level)
        .flat_map(|l| &l.guides)
        .map(|g| plancraft_render::snap::GuideLine {
            from: g.from,
            direction: g.direction,
        })
        .collect()
}

/// Commandes de navigation de la vue, non notées au journal (elles suivent chaque mouvement).
const QUIET: &[&str] = &[
    "view.pan",
    "view.zoom",
    "view.fit",
    "view.3d.mode",
    "view.3d.walk",
    "view.show_level",
    "ui.layout.set",
];

/// Distance d'accrochage et de fermeture de l'outil Mur, en pixels d'écran.
const SNAP_PX: f64 = 8.0;
/// Distance écran sous laquelle un clic d'outil de cote prend l'accroche d'un objet plutôt
/// qu'un point libre (S24.10/REQ-04).
const ANCHOR_PX: f64 = 10.0;
/// Distance écran d'un double-clic au texte ou à la ligne de cote qu'il édite (S24.10/REQ-12).
const EDIT_PX: f64 = 6.0;

/// Pas de déplacement d'un objet aux flèches du clavier, en mm (S14.4/REQ-07).
pub const NUDGE_MM: f64 = 10.0;
/// Pas de rotation d'un objet à la touche `r` (S14.4/REQ-07), en degrés.
pub const ROTATE_STEP_DEG: f64 = 90.0;
/// Demi-taille des poignées dessinées en vue plan, en pixels.
pub const HANDLE_PX: f64 = 6.0;

/// Erreur rendue à l'interface : code stable et message traduit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiError {
    pub code: String,
    pub message: String,
    pub path: Option<String>,
}

/// Nom à l'écran du fichier `path` : un chemin entier, souvent très long, déformait les fenêtres.
fn file_label(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
}

/// Paramètres du message affiché pour `e` : les fichiers par leur nom ([`file_label`]). Un réglage
/// qui ne s'enregistre pas garde son chemin : c'est le dossier à débloquer.
pub(crate) fn shown_params(e: &CommandError) -> serde_json::Map<String, Value> {
    let mut params = e.params.clone();
    if e.code == "storage_failed" {
        return params;
    }
    if let Some(Value::String(path)) = params.get_mut("path") {
        *path = file_label(path).to_owned();
    }
    params
}

/// Outil actif de la vue plan.
#[derive(Debug, Clone)]
pub enum Tool {
    Select,
    Wall(Box<WallTool>),
    /// Pose d'un objet de la bibliothèque (S14.4/REQ-06) : un clic le pose et le sélectionne.
    Place(PlaceTool),
    /// Outil qui exécute sa commande d'un geste : plan de travail, découpe, crédence, toiture.
    Apply(ApplyTool),
    /// Outil conduit par le geste qu'il déclare au registre (S24.1) : point, hôte, segment,
    /// polyligne, contour, rectangle.
    Gesture(Box<gesture::GestureTool>),
    /// Outil Liaison (S24.8/REQ-05) : une commande puis les points qu'elle pilote, Entrée.
    Link(elec_ui::LinkTool),
    /// Croquis (S14.16) : un trait à main levée, puis le mur ou la cloison proposé.
    Sketch(Box<sketch_ui::SketchTool>),
    /// Cote ou annotation posée à la souris (S24.10) : accroches visées, texte en place.
    Annotate(Box<annotate::AnnotateTool>),
}

/// Outil qui exécute sa commande d'un geste. Les champs obligatoires de contexte viennent de
/// l'application, d'après le schéma d'entrée de la commande : document, niveau actif, objets
/// sélectionnés (`<catégorie>_ids`), objet visé (`<catégorie>_id` : sous le clic, sinon
/// sélectionné), point cliqué (`center`, `point`). Les autres valeurs sont les paramètres de la
/// barre de commande (S14.10).
#[derive(Debug, Clone, PartialEq)]
pub struct ApplyTool {
    pub id: &'static str,
    pub command: &'static str,
    pub params: serde_json::Map<String, Value>,
}

impl Tool {
    pub fn name(&self) -> &'static str {
        match self {
            Tool::Select => "select",
            Tool::Wall(t) if t.command == "partition.create" => "partition",
            Tool::Wall(_) => "wall",
            Tool::Place(_) => "place",
            Tool::Apply(t) => t.id,
            Tool::Gesture(t) => t.id,
            Tool::Link(_) => elec_ui::LINK_TOOL,
            Tool::Sketch(_) => sketch_ui::SKETCH_TOOL,
            Tool::Annotate(t) => t.id,
        }
    }
}

/// Outil de pose : objet choisi dans le panneau Bibliothèque, orientation, position du curseur.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceTool {
    /// Article posé ; vide pour un bloc.
    pub item_id: String,
    /// Bloc de la bibliothèque de l'utilisateur posé (S14.5), à la place d'un article.
    pub block_id: Option<ProjectId>,
    pub rotation_deg: f64,
    pub cursor: Option<[f64; 2]>,
}

impl PlaceTool {
    /// Emprise de l'objet sous le curseur, contour fermé (aperçu).
    pub fn preview(&self) -> Vec<[f64; 2]> {
        let (Some(c), Some(item)) = (
            self.cursor,
            plancraft_commands::library::item(&self.item_id),
        ) else {
            return Vec::new();
        };
        let o = plancraft_model::PlacedObject {
            id: ProjectId::nil(),
            item_id: self.item_id.clone(),
            point: c,
            elevation: 0.0,
            rotation_deg: self.rotation_deg,
            size: item.size,
            wall: None,
        };
        let fp = plancraft_commands::object::footprint(&o);
        let mut v = fp.to_vec();
        v.push(fp[0]);
        v
    }
}

/// Évènement de pointeur dans la vue plan, en pixels physiques de la vue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pointer {
    Move([f64; 2]),
    Click([f64; 2]),
}

/// Raccourci d'une entrée de menu (S25.3).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MenuShortcut {
    /// Entrée de menu, sans préfixe.
    pub action: String,
    pub shortcut: String,
    /// Choisi par l'utilisateur : le navigateur ne lui oppose pas ses propres raccourcis.
    pub changed: bool,
}

/// Barre d'état.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
    /// Identifiant du document ouvert : il change à chaque projet ouvert, même de même nom.
    pub doc: Option<String>,
    /// Projet ouvert (nom), ou rien.
    pub project: Option<String>,
    pub path: Option<String>,
    pub modified: bool,
    pub tool: &'static str,
    /// Échelle `1:50`.
    pub scale: Option<String>,
    /// Zoom en pourcentage.
    pub zoom: Option<f64>,
    pub level_id: Option<ProjectId>,
    /// Position du curseur dans le projet, en mm.
    pub cursor: Option<[f64; 2]>,
    /// Longueur du segment en cours de l'outil Mur, en mm.
    pub drawing_length: Option<f64>,
    /// Champ de texte en place ouvert par un outil d'annotation ou un double-clic (S24.10).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline_text: Option<annotate::InlineText>,
    /// Nombre d'assistants connectés par `mcp --connect` (indicateur « assistant connecté »).
    pub assistants: usize,
    pub log_len: usize,
    /// Opérations de l'historique (journal, S14.11) et nombre d'appliquées.
    pub history_len: usize,
    pub history_applied: usize,
    /// Mode d'interface : `simple` ou `advanced` (S14.3).
    pub mode: &'static str,
    /// Outils visibles dans ce mode, dans l'ordre de la barre (S14.3/REQ-03).
    pub tools: Vec<String>,
    /// Thème choisi : `light`, `dark` ou `system` (S14.7) ; posé sur la racine des panneaux.
    pub theme: &'static str,
    /// Rail des métiers et palettes, générés depuis les outils du registre et filtrés par le
    /// mode (S14.9).
    pub palette: Vec<palette::Trade>,
    /// Raccourcis en vigueur des menus, pour les coquilles sans menu natif (S25.3).
    pub shortcuts: Vec<MenuShortcut>,
    /// Barre de commande : outil actif, paramètres, commande (S14.10).
    pub command_bar: Option<commandbar::CommandBar>,
    /// Légende des phases et phase de la vue plan (S14.12) ; absente sans projet.
    pub phases: Option<phase::Phases>,
    /// État que portera l'objet créé par l'outil actif (S14.12/REQ-05) ; absent pour la
    /// sélection.
    pub tool_state: Option<&'static str>,
    /// Glisser-déposer en cours (S25.9) : clé du texte de la zone de dépôt (`drop-open` ou
    /// `drop-import`), absent hors survol.
    pub dropping: Option<&'static str>,
    /// Récupération qui n'a pas pu être écrite (S01.7/REQ-10) : texte de l'avertissement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autosave_warning: Option<String>,
    /// Ce que le dernier fichier de remarques ouvert n'a pas pu apporter (S14.17) : captures
    /// laissées de côté, objets absents du projet.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub issue_notes: Vec<String>,
}

/// Fichier de remarques ouvert : ce qui n'a pas pu être repris.
struct ReceivedIssues {
    doc: String,
    /// Opérations appliquées juste après l'import : annulé, son compte rendu ne s'affiche plus.
    applied: usize,
    skipped_snapshots: u64,
    missing_objects: usize,
}

/// L'application : espace de travail, document affiché, outil, journal, rendu.
pub struct Desktop {
    registry: Arc<Registry<Workspace>>,
    workspace: Arc<Mutex<Workspace>>,
    lang: String,
    doc: Option<String>,
    /// Dossier des fichiers donnés sans chemin entier, tant que le projet n'a pas le sien.
    files_dir: Option<std::path::PathBuf>,
    /// Fichiers écrits depuis l'ouverture de l'application, les seuls montrés par le système.
    written: std::collections::BTreeSet<String>,
    received: Option<ReceivedIssues>,
    log: Arc<Mutex<CommandLog>>,
    /// Incrémenté à chaque changement venu d'ailleurs que l'interface (assistant) : la coquille
    /// rafraîchit la vue et les panneaux quand il bouge.
    generation: Arc<AtomicU64>,
    assistants: Arc<AtomicUsize>,
    tool: Tool,
    viewport: [u32; 2],
    /// Zone de dessin entière (S24.3) ; `viewport` est la part du plan.
    area: [u32; 2],
    /// Abscisse de la vue plan dans la zone de dessin, en pixels (S24.3).
    plan_offset: [f64; 2],
    /// Type de la vue survolée en dernier (S24.3).
    last_pane: Option<plancraft_commands::ui_views::ViewKind>,
    /// Éditeur de feuilles (S24.11).
    sheet_edit: sheet_editor::SheetEdit,
    /// Image composée des deux moitiés (S24.3).
    #[cfg(not(target_arch = "wasm32"))]
    composed: Option<Image>,
    cursor: Option<[f64; 2]>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    adapter: Adapter,
    renderer: Option<PlanRenderer>,
    #[cfg(target_arch = "wasm32")]
    canvas: Option<plancraft_render::gpu::Canvas>,
    frame: Option<PlanFrame>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    env: Arc<dyn Env>,
    /// Nature de chaque commande (`read`, `write`, `session`…), lue une fois au démarrage.
    kinds: BTreeMap<String, String>,
    /// Soleil réglé dans la bande et pas encore écrit (S24.24/REQ-07).
    sun: sun::Pending,
    /// Outil actif partagé tel que l'application l'a vu en dernier (S14.10) : un autre état
    /// dans l'espace de travail vient de `tool.set` d'un assistant ou de la CLI.
    shared_seen: Option<ActiveTool>,
    /// Dernier matériau choisi pour le Pinceau (S24.14) : repris quand l'outil est activé sans
    /// matériau (barre d'outils, touche B).
    last_material: Option<String>,
    /// Poignée en cours de glissement (S24.1/REQ-19).
    drag: Option<handles::Drag>,
    /// Bouton gauche enfoncé (S24.17).
    press: Option<selection::Press>,
    /// Stylet, doigts et éventail d'outils (S14.15).
    touch: touch::Touch,
    /// Repère déplacé aux flèches, en mm (S14.14) ; absent quand la souris a la main.
    keyboard_cursor: Option<[f64; 2]>,
    /// Raccourcis en vigueur (S25.3), relus après chaque changement des préférences.
    keymap: Vec<plancraft_commands::keymap::Action>,
    /// Rectangle de sélection en cours (S24.17).
    marquee: Option<plancraft_render::selection_box::SelectionBox>,
    /// Contours de la sélection au début du glissement d'une poignée (S24.17/REQ-09).
    ghost: Strokes,
    /// Élément visé par l'outil Démolir (S24.19).
    demolition: Option<selection::Overlaid>,
    /// Endroit de la remarque ouverte (S14.17/REQ-06), sur son niveau.
    issue_mark: Option<IssueMark>,
    /// Alt maintenu : accrochages suspendus (S24.18/REQ-07).
    snap_suspended: bool,
    /// Vue où se posent cotes et annotations (S24.10/REQ-13).
    annotation_view: String,
    /// Texte en cours d'édition après un double-clic (S24.10/REQ-12).
    editing: Option<annotate::Editing>,
    /// Clé du résumé de chaque commande (journal, S14.11).
    summaries: BTreeMap<String, String>,
    /// Objets de l'opération survolée dans le journal, surlignés dans la vue (S14.11/REQ-06).
    hover: Vec<ProjectId>,
    /// Projet créé par l'assistant (S25.1/REQ-09) : document et opération de création ; son
    /// annulation ferme le projet et rend l'écran d'accueil.
    created: Option<(String, Option<String>)>,
    /// Aperçu coté de l'ouverture proposée par un outil du métier Ouvertures (S24.4).
    opening_preview: Option<openings::Preview>,
    /// Emprise de la lucarne ou de la fenêtre de toit visée (S15.10).
    roof_preview: Option<roof_ui::Preview>,
    /// Pointeur dont la pose sur un toit reste à essayer (S15.10).
    roof_aim: Option<roof_ui::Pending>,
    /// Fichiers survolés pendant un glisser-déposer (S25.9) : clé du texte de la zone de dépôt.
    dropping: Option<&'static str>,
    /// Page demandée au panneau Aide par F1 (S25.4).
    help: help::HelpRequest,
    /// Touche Maj enfoncée, donnée par la coquille (S24.5 : Maj+clic reprend un contour).
    shift: bool,
    /// Contrôle de l'escalier en aperçu (S24.5/REQ-08) : sortie de `stair.create` et `checks`.
    stair_check: Option<Value>,
    /// Avertissements de la dernière pose (découpe réduite ou trop près du bord) et son outil,
    /// montrés dans la barre jusqu'à la pose suivante.
    pose_note: Option<(String, String)>,
    /// Projet ouvert sans son fichier d'origine : document et phrase de la barre d'état.
    path_note: Option<(String, String)>,
    /// Demande à l'assistant intégré (S14.13), partagée avec le fil qui l'attend.
    ask: Arc<Mutex<proposal::Ask>>,
    /// Objets 3D déposés qui attendent leur licence, dans l'ordre du dépôt.
    models: std::collections::VecDeque<String>,
    /// Aperçu de la proposition montrée.
    outline: Option<proposal::Cached>,
    /// Proposition dont la validation a échoué et objets en conflit (S14.13/REQ-09).
    conflicts: Option<(String, std::collections::BTreeSet<ProjectId>)>,
    /// Export en cours ou dernier export du dialogue Exporter (S24.16).
    export: Arc<export::ExportJob>,
    /// Tâche longue d'un panneau (S24.15).
    task: Arc<task::TaskJob>,
    /// Minuterie de la sauvegarde automatique (S01.7), de `begin_session` à `end_session`.
    #[cfg(not(target_arch = "wasm32"))]
    autosave: Option<autosave::Timer>,
    #[cfg(not(target_arch = "wasm32"))]
    autosave_failure: autosave::Failure,
    /// Tenu pendant un passage de la minuterie : ce qui touche aux récupérations l'attend.
    autosave_pass: std::sync::Arc<std::sync::Mutex<()>>,
}

/// Traits dessinés par-dessus la vue (lignes brisées).
pub type Strokes = Vec<Vec<[f64; 2]>>;

/// Tracés par-dessus la vue du navigateur (S14.2), en pixels du canevas.
#[derive(Debug, Clone, Serialize)]
pub struct Overlay {
    /// Contours des objets sélectionnés.
    pub selection: Vec<Vec<[f64; 2]>>,
    /// Aperçu de l'outil en cours (ligne brisée), vide sans aperçu.
    pub preview: Vec<[f64; 2]>,
    pub selection_rgba: [u8; 4],
    pub preview_rgba: [u8; 4],
    /// Défauts du réseau de plomberie (S24.9/REQ-10, REQ-11), en pixels, libellé traduit.
    pub issues: Vec<OverlayIssue>,
    pub issues_rgba: [u8; 4],
    /// Pastilles des sanitaires raccordés (S24.9/REQ-09), en pixels.
    pub connected: Vec<[f64; 2]>,
    pub connected_rgba: [u8; 4],
    /// Liaisons électriques en arcs, outil Liaison actif (S24.8/REQ-07).
    pub links: Vec<Vec<[f64; 2]>>,
    pub links_rgba: [u8; 4],
    /// Accroche proposée d'un appareil, à tracer en tireté (S24.8/REQ-03) ; vide sans
    /// proposition.
    pub suggestion: Vec<[f64; 2]>,
    /// Aperçu de la proposition en attente (S14.13/REQ-01).
    pub proposal: ProposalOverlay,
    /// Aperçu coté d'une ouverture (S24.4) : traits et couleur.
    pub opening: Vec<Vec<[f64; 2]>>,
    pub opening_rgba: [u8; 4],
    /// Sélection en cours (S24.17) : aperçu d'un glissement, rectangle, poignées ;
    /// marque de l'accroche visée par un outil de cote (S24.10/REQ-02).
    pub marks: Vec<Mark>,
    /// Éventail d'outils de la tablette (S14.15), dans l'ordre du dessin.
    pub fan: Vec<touch::FanItem>,
}

/// Aperçu d'une proposition tracé par la page, en pixels du canevas.
#[derive(Debug, Clone, Serialize)]
pub struct ProposalOverlay {
    /// Contours proposés, en tireté.
    pub lines: Vec<Vec<[f64; 2]>>,
    /// Longueurs écrites, centrées sur leur point.
    pub labels: Vec<(String, [f64; 2])>,
    /// Contours des objets en conflit.
    pub conflicts: Vec<Vec<[f64; 2]>>,
    pub dash: [f64; 2],
    pub rgba: [u8; 4],
    pub conflict_rgba: [u8; 4],
}

/// Endroit d'une remarque ouverte, en mm sur le plan de son niveau.
struct IssueMark {
    doc: String,
    level: ProjectId,
    point: [f64; 2],
}

/// Ligne brisée tracée par-dessus la vue du navigateur, en pixels du canevas.
#[derive(Debug, Clone, Serialize)]
pub struct Mark {
    pub points: Vec<[f64; 2]>,
    pub width: f64,
    pub rgba: [u8; 4],
}

/// Défaut d'un segment de réseau tracé par-dessus la vue.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OverlayIssue {
    pub points: Vec<[f64; 2]>,
    pub label: String,
    /// Contre-pente : couleur d'erreur, trait épais.
    pub error: bool,
}

/// Outil Pinceau (S24.14).
const BRUSH: &str = "brush";

/// Mise à l'échelle d'un fond de plan : deux clics, puis la longueur réelle.
const UNDERLAY_SCALE: &str = "underlay.scale";

/// Matériau `m` donné au Pinceau `at` activé sans matériau ; `null` (retrait) est gardé.
fn fill_brush(at: &mut ActiveTool, m: String) {
    if at.tool == BRUSH {
        at.params
            .entry("material_id")
            .or_insert_with(|| Value::String(m));
    }
}

impl Desktop {
    /// Application sur un espace de travail neuf. `lang` : langue du système (`en-GB`,
    /// `fr_FR.UTF-8`) ; l'interface prend la langue choisie par l'utilisateur s'il en a gardé
    /// une, sinon la langue livrée la plus proche de `lang`, sinon le français (S22.2/REQ-01).
    pub fn new(env: Arc<dyn Env>, lang: &str) -> Self {
        Self::with_adapter(env, lang, Adapter::Auto)
    }

    /// Comme [`Desktop::new`], avec l'adaptateur graphique choisi (tests : logiciel).
    pub fn with_adapter(env: Arc<dyn Env>, lang: &str, adapter: Adapter) -> Self {
        let registry = plancraft_render::command::registry();
        let mut probe = Workspace::new(env.clone());
        let described: Vec<(String, Value)> = registry
            .names()
            .into_iter()
            .filter_map(|name| {
                let d = registry
                    .execute("command.describe", json!({ "name": name }), &mut probe)
                    .ok()?;
                Some((name.to_owned(), d.output))
            })
            .collect();
        let field = |key: &str| -> BTreeMap<String, String> {
            described
                .iter()
                .filter_map(|(name, d)| Some((name.clone(), d[key].as_str()?.to_owned())))
                .collect()
        };
        let kinds = field("kind");
        let summaries = field("summary_key");
        let mut workspace = Workspace::new(env.clone());
        workspace.system_languages = vec![lang.to_owned()];
        // Préférences relues avant d'afficher la fenêtre (S25.2/REQ-04, REQ-10).
        plancraft_commands::prefs::apply_startup(&mut workspace);
        let lang = plancraft_commands::language::current(&workspace);
        let keymap = plancraft_commands::keymap::actions(&registry, &workspace);
        Self {
            registry: Arc::new(registry),
            workspace: Arc::new(Mutex::new(workspace)),
            env,
            kinds,
            sun: Default::default(),
            summaries,
            hover: Vec::new(),
            created: None,
            opening_preview: None,
            roof_preview: None,
            roof_aim: None,
            dropping: None,
            help: Default::default(),
            export: Arc::default(),
            task: Arc::default(),
            #[cfg(not(target_arch = "wasm32"))]
            autosave: None,
            #[cfg(not(target_arch = "wasm32"))]
            autosave_failure: Default::default(),
            autosave_pass: Default::default(),
            lang,
            shift: false,
            stair_check: None,
            pose_note: None,
            path_note: None,
            doc: None,
            received: None,
            log: Arc::default(),
            generation: Arc::default(),
            assistants: Arc::default(),
            tool: Tool::Select,
            viewport: [800, 600],
            area: [800, 600],
            plan_offset: [0.0, 0.0],
            last_pane: None,
            sheet_edit: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            composed: None,
            cursor: None,
            adapter,
            renderer: None,
            #[cfg(target_arch = "wasm32")]
            canvas: None,
            frame: None,
            shared_seen: None,
            last_material: None,
            drag: None,
            press: None,
            touch: Default::default(),
            marquee: None,
            keyboard_cursor: None,
            keymap,
            ghost: Vec::new(),
            demolition: None,
            issue_mark: None,
            snap_suspended: false,
            ask: Arc::default(),
            models: Default::default(),
            outline: None,
            conflicts: None,
            annotation_view: PLAN_VIEW.to_owned(),
            editing: None,
            files_dir: None,
            written: Default::default(),
        }
    }

    /// Espace de travail partagé avec le pont MCP et les fils de l'application.
    pub fn shared_workspace(&self) -> Arc<Mutex<Workspace>> {
        self.workspace.clone()
    }

    fn ws(&self) -> MutexGuard<'_, Workspace> {
        self.workspace.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Langue de l'interface (S22.2).
    pub fn lang(&self) -> &str {
        &self.lang
    }

    /// Relit la langue de l'interface (changée par `app.language.set`, depuis l'interface ou
    /// par l'assistant) ; vrai si elle a changé : textes, menus et étiquettes sont à refaire
    /// (S22.2/REQ-02).
    pub fn sync_language(&mut self) -> bool {
        let lang = plancraft_commands::language::current(&self.ws());
        if lang == self.lang {
            return false;
        }
        self.lang = lang;
        // Étiquettes du plan mises en cache dans la langue précédente.
        if let Some(r) = self.renderer.as_mut() {
            r.invalidate();
        }
        self.generation.fetch_add(1, Ordering::SeqCst);
        true
    }

    /// Change la langue de l'interface par `app.language.set`, sans redémarrer (S22.2/REQ-02).
    pub fn set_language(&mut self, lang: &str) -> Result<(), UiError> {
        self.execute("app.language.set", json!({ "lang": lang }))
            .map(|_| ())
    }

    /// Fenêtre Préférences (S25.2/REQ-13) : schéma et groupes de `prefs.schema`, valeurs de
    /// `prefs.get`. La fenêtre est générée de là, sans liste de champs à elle.
    pub fn prefs(&mut self) -> Result<Value, UiError> {
        let mut form = self.execute("prefs.schema", json!({}))?;
        let values = self.execute("prefs.get", json!({}))?;
        form["values"] = values["values"].clone();
        form["defaults"] = values["defaults"].clone();
        Ok(form)
    }

    /// Préférences rechargées du stockage (navigateur : stockage local relu au lancement) :
    /// sauvegarde automatique et langue appliquées (S25.2/REQ-04, REQ-12).
    pub fn apply_preferences(&mut self) {
        plancraft_commands::prefs::apply_startup(&mut self.ws());
        self.sync_keymap();
        self.sync_language();
    }

    /// Règle une préférence par `prefs.set` (appliquée tout de suite).
    pub fn set_pref(&mut self, key: &str, value: Value) -> Result<(), UiError> {
        let mut values = serde_json::Map::new();
        values.insert(key.to_owned(), value);
        self.execute("prefs.set", json!({ "values": values }))
            .map(|_| ())
    }

    /// Rétablit les valeurs par défaut des clés `keys` (toutes si vide) par `prefs.reset`.
    pub fn reset_prefs(&mut self, keys: &[String]) -> Result<(), UiError> {
        self.execute("prefs.reset", json!({ "keys": keys }))
            .map(|_| ())
    }

    /// Document affiché.
    pub fn doc(&self) -> Option<&str> {
        self.doc.as_deref()
    }

    /// Compteur des changements venus de l'assistant.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    /// Le compteur lui-même, à surveiller sans verrouiller l'application.
    pub fn generation_counter(&self) -> Arc<AtomicU64> {
        self.generation.clone()
    }

    fn error(&self, e: &CommandError) -> UiError {
        UiError {
            code: e.code.clone(),
            message: i18n::translate(&self.lang, &e.message_key, &shown_params(e)),
            path: (!e.path.is_empty()).then(|| e.path.clone()),
        }
    }

    /// Dossier où vont les fichiers donnés sans chemin entier (documents de l'utilisateur).
    pub fn set_files_dir(&mut self, dir: std::path::PathBuf) {
        self.files_dir = Some(dir);
    }

    /// Prend la place du fichier `path` donné sans dossier : dans celui du projet, sinon dans les
    /// documents, sous un nom libre. Le fichier est créé vide, pour qu'aucun autre programme ne
    /// prenne ce nom entre-temps. `None` pour un chemin entier, déjà choisi, et sans système de
    /// fichiers (navigateur).
    pub(crate) fn reserve(&self, path: &str) -> Option<String> {
        /// Noms essayés avant de laisser la commande dire son erreur.
        const TRIES: usize = 1000;
        let documents = self.files_dir.as_ref()?;
        let given = std::path::Path::new(path);
        if given.is_absolute() {
            return None;
        }
        let project = self.path().map(std::path::PathBuf::from);
        let beside = project
            .as_ref()
            .and_then(|p| p.parent())
            .filter(|p| p.is_absolute());
        let first = beside.unwrap_or(documents).join(given);
        let stem = first.file_stem().unwrap_or_default().to_string_lossy();
        let extension = first.extension().unwrap_or_default().to_string_lossy();
        let named = |n: usize| match (n, extension.as_ref()) {
            (1, _) => first.clone(),
            (n, "") => first.with_file_name(format!("{stem} {n}")),
            (n, e) => first.with_file_name(format!("{stem} {n}.{e}")),
        };
        let mut new = std::fs::OpenOptions::new();
        new.write(true).create_new(true);
        let free = (1..=TRIES).map(named).find(|p| {
            let taken = new.open(p).err().map(|e| e.kind());
            taken != Some(std::io::ErrorKind::AlreadyExists)
        });
        Some(free.unwrap_or(first).to_string_lossy().into_owned())
    }

    /// Retient un fichier écrit à la demande de l'utilisateur ([`Desktop::wrote`]).
    pub(crate) fn note_written(&mut self, path: &str) {
        self.written.insert(path.to_owned());
    }

    /// `path` a-t-il été écrit depuis l'ouverture de l'application ?
    pub fn wrote(&self, path: &str) -> bool {
        self.written.contains(path)
    }

    /// Fichier que le système ne trouve plus.
    pub fn missing_file(&self, path: &str) -> UiError {
        self.ui_error(
            "file_not_found",
            "error-file-not-found",
            json!({ "path": file_label(path) }),
        )
    }

    /// Exécute une commande du registre avec l'origine `ui` et la note au journal.
    pub fn execute(&mut self, name: &str, input: Value) -> Result<Value, UiError> {
        if self.settles_sun(name) {
            // Un refus (projet fermé, lieu retiré) n'empêche pas la commande demandée.
            let _ = self.settle_sun();
        }
        let walk = input["mode"] == "walk";
        let asked = input["issue_id"].clone();
        let result = {
            let mut ws = self.ws();
            self.registry
                .execute_from(name, input, &mut ws, Origin::Ui)
                .map(|o| o.output)
        };
        let read = self.kinds.get(name).is_some_and(|k| k == "read");
        if !read && !QUIET.contains(&name) {
            let error = result.as_ref().err().map(|e| e.code.clone());
            self.log
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(name, LogOrigin::Ui, error);
        }
        if !read && result.is_ok() {
            // L'élément visé par Démolir a pu changer ou disparaître (annulation, autre projet) :
            // remontré au prochain mouvement (S24.19).
            self.demolition = None;
            // Onglets ouverts, fermés ou vues supprimées : la zone de dessin se redécoupe.
            self.relayout();
        }
        // Remarque ouverte : son point reste marqué jusqu'au geste suivant.
        if name == "issue.open" && result.is_ok() {
            self.issue_mark = self.issue_mark(&asked);
        } else if !read && !name.starts_with("view.") && !name.starts_with("ui.") {
            self.issue_mark = None;
        }
        if !read && result.is_ok() {
            self.sketch_sync();
        }
        // Outil déjà en main : ses accroches suivent ce qui est montré (S24.21/REQ-05).
        if name == "view.visibility.set" && result.is_ok() {
            self.retarget();
        }
        // Entrée en visite : les flèches vont à la 3D, même en vue partagée (S24.24/REQ-05).
        if name == "view.3d.mode" && walk && result.is_ok() {
            self.last_pane = Some(plancraft_commands::ui_views::ViewKind::View3d);
        }
        // Langue à chaud, par sa commande ou par les préférences (S22.2, S25.2/REQ-11).
        if matches!(name, "app.language.set" | "prefs.set" | "prefs.reset") && result.is_ok() {
            self.sync_language();
        }
        // Raccourcis à chaud : palette, clavier et menus (S25.3/REQ-07).
        if matches!(name, "keymap.set" | "keymap.reset") && result.is_ok() {
            self.sync_keymap();
        }
        result.map_err(|e| self.error(&e))
    }

    /// Point et niveau de la remarque `id` du document actif.
    fn issue_mark(&self, id: &Value) -> Option<IssueMark> {
        let doc = self.doc.clone()?;
        let mut ws = self.ws();
        let listed = self
            .registry
            .execute_from("issue.list", json!({ "doc": doc }), &mut ws, Origin::Ui)
            .ok()?;
        let issues = listed.output["issues"].as_array()?;
        let i = issues.iter().find(|i| i["issue_id"] == *id)?;
        Some(IssueMark {
            level: serde_json::from_value(i["level_id"].clone()).ok()?,
            point: serde_json::from_value(i["point"].clone()).ok()?,
            doc,
        })
    }

    fn sync_keymap(&mut self) {
        let keymap = plancraft_commands::keymap::actions(&self.registry, &self.ws());
        self.keymap = keymap;
    }

    /// Raccourci en vigueur de l'entrée de menu `action` (S25.3).
    pub fn menu_shortcut(&self, action: &str) -> Option<&str> {
        self.keymap
            .iter()
            .find(|a| a.id.strip_prefix(plancraft_commands::keymap::MENU) == Some(action))
            .and_then(|a| a.effective.as_deref())
    }

    fn menu_shortcuts(&self) -> Vec<MenuShortcut> {
        self.keymap
            .iter()
            .filter_map(|a| {
                Some(MenuShortcut {
                    action: a
                        .id
                        .strip_prefix(plancraft_commands::keymap::MENU)?
                        .to_owned(),
                    shortcut: a.effective.clone()?,
                    changed: a.effective != a.default,
                })
            })
            .collect()
    }

    /// Accroches de l'outil en main, relues d'après ce qui est montré (S24.21/REQ-05).
    pub(crate) fn retarget(&mut self) {
        if let Some(targets) = self.active_level().map(|l| self.snap_targets(l)) {
            match &mut self.tool {
                Tool::Wall(t) => t.snap_targets = targets,
                Tool::Gesture(t) => t.snap_targets = targets,
                _ => {}
            }
        }
    }

    /// Exécute la commande de pose de l'outil `tool` ; son métier, masqué entre-temps, est montré
    /// de nouveau : rien ne se pose sans se voir (S24.21/REQ-06). Un matériau ne crée pas
    /// d'objet, il ne montre rien.
    fn pose(&mut self, tool: &str, command: &str, input: Value) -> Result<Value, UiError> {
        self.pose_note = None;
        let out = self.execute(command, input)?;
        if command.starts_with("kitchen.") {
            let text: Vec<String> = out["warnings"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|w| {
                    let key = format!("warning-{}", w["code"].as_str()?.replace('_', "-"));
                    Some(i18n::translate(&self.lang, &key, w.as_object()?))
                })
                .collect();
            self.pose_note = (!text.is_empty()).then(|| (tool.to_owned(), text.join(" ")));
        }
        if !command.starts_with("material.") {
            self.reveal_tool(tool)?;
        }
        Ok(out)
    }

    fn doc_or_err(&self) -> Result<String, UiError> {
        self.doc.clone().ok_or_else(|| UiError {
            code: "doc_not_found".into(),
            message: i18n::translate(&self.lang, "app-no-project", &Default::default()),
            path: None,
        })
    }

    /// Nouveau projet `name`, affiché à la place du précédent (fermé sans question : la coquille
    /// demande d'abord, REQ-12).
    pub fn new_project(&mut self, name: &str) -> Result<String, UiError> {
        let out = self.execute("project.new", json!({ "name": name }))?;
        self.show(out["doc"].as_str().unwrap_or_default())
    }

    /// Ouvre un fichier `.plancraft` par `project.open` (REQ-03).
    pub fn open(&mut self, path: &str) -> Result<String, UiError> {
        let out = self.execute("project.open", json!({ "path": path }))?;
        self.note_path(&out);
        self.show(out["doc"].as_str().unwrap_or_default())
    }

    /// Retient l'avertissement d'un projet ouvert sans son fichier (`save_path_unknown`).
    fn note_path(&mut self, out: &Value) {
        let unknown = |w: &&Value| w["code"] == "save_path_unknown";
        let mut warnings = out["warnings"].as_array().into_iter().flatten();
        if warnings.find(unknown).is_some() {
            let text =
                i18n::translate(&self.lang, "warning-save-path-unknown", &Default::default());
            self.path_note = Some((out["doc"].as_str().unwrap_or_default().to_owned(), text));
        }
    }

    /// Phrase de [`Self::note_path`] tant que le projet affiché n'a pas de fichier.
    fn path_warning(&self) -> Option<String> {
        let (doc, text) = self.path_note.as_ref()?;
        (self.doc.as_ref() == Some(doc) && self.path().is_none()).then(|| text.clone())
    }

    /// Démarrage de l'application (S25.10/REQ-02) : pose la marque de session et lance la
    /// sauvegarde automatique (S01.7) ; rend `true` si la session précédente ne s'est pas
    /// terminée normalement.
    pub fn begin_session(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        self.start_autosave();
        plancraft_commands::recovery::begin_session(&mut self.ws())
    }

    /// Fermeture normale de l'application : arrête la sauvegarde automatique, écriture en cours
    /// comprise, puis retire la marque de session.
    pub fn end_session(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.autosave = None;
        }
        plancraft_commands::recovery::end_session(&self.ws());
    }

    /// Récupérations à proposer au démarrage (REQ-01, REQ-03) : plus récentes que leur fichier,
    /// ou avec du travail qu'il n'a pas, ou illisibles (REQ-10). Celles d'un projet ouvert dans un
    /// autre programme ne sont pas proposées.
    pub fn recoveries(&mut self) -> Result<Vec<Value>, UiError> {
        let out = self.execute("recovery.list", json!({}))?;
        Ok(out["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["in_use"] != true)
            .filter(|i| {
                ["newer_than_file", "missing_from_file", "unreadable"]
                    .iter()
                    .any(|k| i[*k] == true)
            })
            .cloned()
            .collect())
    }

    /// Restaurer (REQ-04) : la récupération devient le projet affiché, modifié, lié à son
    /// fichier d'origine.
    pub fn restore_recovery(&mut self, item: &Value) -> Result<String, UiError> {
        let _ = self.settle_sun();
        let pass = self.autosave_pass.clone();
        let _pass = pass.lock().unwrap_or_else(|e| e.into_inner());
        let out = self.execute("recovery.open", recovery_target(item))?;
        let doc = out["doc"].as_str().unwrap_or_default().to_owned();
        self.note_path(&out);
        // Projet déjà affiché : son travail non enregistré est gardé.
        if let Some(old) = &self.doc {
            let mut ws = self.ws();
            if let Err(w) = plancraft_commands::autosave::set_aside(&mut ws, old) {
                ws.docs.remove(&doc);
                return Err(UiError {
                    message: i18n::translate(&self.lang, &w.message_key, &w.params),
                    code: w.code,
                    path: None,
                });
            }
        }
        self.doc = None;
        self.show(&doc)
    }

    /// Comparer à l'enregistré (REQ-03) : écart entre la récupération et son fichier
    /// (`model.compare`), sans rien ouvrir ni retirer. `None` sans fichier d'origine.
    pub fn compare_recovery(&mut self, item: &Value) -> Result<Option<Value>, UiError> {
        let mut target = recovery_target(item);
        target["preview"] = true.into();
        let out = self.execute("recovery.open", target)?;
        let doc = out["doc"].as_str().unwrap_or_default().to_owned();
        let path = self.ws().doc(&doc).ok().and_then(|d| d.path.clone());
        let result = match path {
            Some(p) => self
                .execute("model.compare", json!({ "doc": doc, "reference_path": p }))
                .map(Some),
            None => Ok(None),
        };
        self.execute("project.close", json!({ "doc": doc }))?;
        result
    }

    /// Abandonner (REQ-05) : la récupération va dans les archives datées.
    pub fn discard_recovery(&mut self, item: &Value) -> Result<Value, UiError> {
        self.execute("recovery.discard", recovery_target(item))
    }

    /// Ouvre un travail mis de côté (`archive.kept`), sans fichier et à enregistrer ; il reste dans la
    /// liste jusqu'à ce que l'utilisateur le supprime.
    pub fn open_kept(&mut self, project_id: &str, archive_id: &str) -> Result<String, UiError> {
        let input = json!({ "project_id": project_id, "archive_id": archive_id });
        let out = self.execute("archive.restore", input)?;
        self.show(out["doc"].as_str().unwrap_or_default())
    }

    /// Format reconnu d'un fichier (S25.9/REQ-06), pour savoir avant `open_any` si le projet
    /// affiché sera remplacé (`plancraft`) ou recevra un import.
    pub fn detect(&self, path: &str) -> Result<&'static str, UiError> {
        plancraft_commands::open_any::detect_path(&self.ws(), path).map_err(|e| self.error(&e))
    }

    /// Ouvre ou importe un fichier par `file.open_any` (S25.9/REQ-05, REQ-07, REQ-08) : un
    /// projet est affiché (le même s'il l'est déjà, REQ-04), un import va dans le projet
    /// affiché, ou dans un projet créé pour lui.
    ///
    /// Un objet 3D attend sa licence dans une fiche : `{"action": "license"}`, rien n'est importé.
    pub fn open_any(&mut self, path: &str) -> Result<Value, UiError> {
        if self.queue_model(path) {
            return Ok(json!({ "action": "license" }));
        }
        self.open_file(json!({ "path": path }))
    }

    /// Ce que contient le fichier `path`, sans l'ouvrir ni quitter le projet affiché : format, et
    /// s'il contient un projet lisible, son identifiant, sa date d'enregistrement et si un relevé y
    /// est en cours. La page s'en sert pour demander avant de remplacer le projet, pour reconnaître
    /// la copie d'un autre projet de même nom et pour nommer une copie de secours (S14.19).
    pub fn probe(&self, path: &str) -> Result<Value, UiError> {
        let ws = self.ws();
        let format =
            plancraft_commands::open_any::detect_path(&ws, path).map_err(|e| self.error(&e))?;
        let project = (format == "plancraft")
            .then(|| ws.env().read_file(path).ok())
            .flatten()
            .and_then(|b| plancraft_model::read_archive(&b).ok())
            .map(|a| {
                let survey = !a.project.surveys.is_empty();
                json!({ "project": a.project.id, "saved_at": a.manifest.saved_at.0, "survey": survey })
            });
        let mut found = project
            .unwrap_or_else(|| json!({ "project": null, "saved_at": null, "survey": false }));
        found["format"] = json!(format);
        Ok(found)
    }

    /// `file.open_any` avec l'entrée `input`, dans le projet affiché.
    pub(crate) fn open_file(&mut self, mut input: Value) -> Result<Value, UiError> {
        if let Some(doc) = &self.doc {
            input["doc"] = doc.clone().into();
        }
        let out = self.execute("file.open_any", input)?;
        self.note_path(&out["result"]);
        let doc = out["doc"].as_str().unwrap_or_default().to_owned();
        if self.doc.as_deref() != Some(doc.as_str()) {
            self.show(&doc)?;
        }
        // Image ou PDF : posé à une échelle provisoire, d'où l'outil qui la règle tout de suite.
        if out["command"] == "underlay.import" {
            self.fit_plan();
            let _ = self.set_tool("underlay-scale");
        }
        // Remarques reçues (S14.17/REQ-06) : montrées tout de suite.
        if out["command"] == "bcf.import" {
            let result = &out["result"];
            self.received = Some(ReceivedIssues {
                doc,
                applied: self.history_applied(),
                skipped_snapshots: result["skipped_snapshots"].as_u64().unwrap_or(0),
                missing_objects: result["warnings"].as_array().map_or(0, Vec::len),
            });
            let _ = self.show_panel(ISSUES_PANEL);
        }
        Ok(out)
    }

    /// Lignes du panneau Remarques sur le dernier fichier ouvert dans le projet affiché.
    fn issue_notes(&self) -> Vec<String> {
        let shown = self.received.as_ref().filter(|r| {
            self.doc.as_deref() == Some(r.doc.as_str()) && self.history_applied() >= r.applied
        });
        let Some(r) = shown else {
            return Vec::new();
        };
        let note = |key: &str, count: u64| {
            let mut params = serde_json::Map::new();
            params.insert("count".into(), count.into());
            (count > 0).then(|| i18n::translate(&self.lang, key, &params))
        };
        [
            note("issue-panel-skipped-snapshots", r.skipped_snapshots),
            note("issue-panel-missing-objects", r.missing_objects as u64),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Plan entier dans la vue.
    fn fit_plan(&mut self) {
        if let Some(doc) = self.doc.clone() {
            let _ = self.execute("view.fit", json!({ "doc": doc, "view_id": PLAN_VIEW }));
        }
    }

    fn show(&mut self, doc: &str) -> Result<String, UiError> {
        if let Some(old) = self.doc.take() {
            let _ = self.execute("project.close", json!({ "doc": old }));
        }
        self.doc = Some(doc.to_owned());
        self.select_tool();
        self.frame = None;
        self.sync_viewport();
        let _ = self.execute("view.fit", json!({ "doc": doc, "view_id": PLAN_VIEW }));
        Ok(doc.to_owned())
    }

    /// Enregistre le projet (sous `path` s'il est donné).
    pub fn save(&mut self, path: Option<&str>) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        let mut input = json!({ "doc": doc });
        if let Some(p) = path {
            input["path"] = p.into();
        }
        self.execute("project.save", input)
    }

    /// Octets du projet affiché, sans le compter comme enregistré (copie gardée par le navigateur
    /// pendant un relevé, S14.19).
    pub fn backup_copy(&self) -> Result<Vec<u8>, UiError> {
        let doc = self.doc_or_err()?;
        let copy = plancraft_commands::file::backup_copy(&self.ws(), &doc);
        copy.map_err(|e| self.error(&e))
    }

    /// Projet modifié depuis le dernier enregistrement (REQ-12).
    pub fn modified(&self) -> bool {
        let Some(doc) = &self.doc else {
            return false;
        };
        self.ws()
            .doc(doc)
            .map(|d| d.save_state.modified())
            .unwrap_or(false)
            || self.sun_unwritten()
    }

    /// Le projet a-t-il un fichier (sinon « Enregistrer » demande un chemin).
    pub fn path(&self) -> Option<String> {
        let doc = self.doc.as_ref()?;
        self.ws().doc(doc).ok()?.path.clone()
    }

    /// Ferme le projet affiché, sans question (la coquille a demandé avant, REQ-12).
    pub fn close(&mut self) -> Result<(), UiError> {
        if let Some(doc) = self.doc.take() {
            self.execute("project.close", json!({ "doc": doc }))?;
        }
        self.select_tool();
        self.frame = None;
        Ok(())
    }

    pub fn undo(&mut self) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        let _ = self.settle_sun();
        if self.undo_creation_first(&doc)? {
            return Ok(json!({ "undone": [], "closed": true }));
        }
        let out = self.execute("history.undo", json!({ "doc": doc }))?;
        self.undo_creation(&doc, &out)?;
        Ok(out)
    }

    pub fn redo(&mut self) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        self.execute("history.redo", json!({ "doc": doc }))
    }

    /// Niveaux du projet et niveau affiché (sélecteur de niveau).
    pub fn levels(&mut self) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        let mut list = self.execute("level.list", json!({ "doc": doc }))?;
        list["active"] = json!(self.active_level());
        // L'inspecteur explique le toit choisi, au-dessus de ses réglages.
        let selected = self.selected_ids();
        let mut notices = json!(self
            .project_of_doc(plancraft_commands::roof::notices)
            .unwrap_or_default());
        for n in notices.as_array_mut().into_iter().flatten() {
            n["selected"] = json!(json!([n["roof_id"]]) == json!(selected));
        }
        let undrawn = match selected.as_slice() {
            [id] => self
                .project_of_doc(|p| plancraft_commands::roof_opening::undrawn(p, *id))
                .flatten(),
            _ => None,
        };
        // Plan de toiture (S24.23) : proposé si le projet a un toit, affiché ou non.
        list["roof"] = json!({
            "available": self.project_of_doc(|p| plancraft_commands::view::covered_level(p).is_some()),
            "shown": self.roof_plan(),
            "notices": notices,
        });
        // Emprises proposées pour le toit choisi (#726).
        if let [id] = selected.as_slice() {
            let choices = self.project_of_doc(|p| plancraft_commands::roof::choices(p, *id));
            list["roof"]["choices"] = json!(choices.unwrap_or_default());
        }
        // Lucarne ou fenêtre de toit choisie qui ne tient plus dans son pan.
        if let Some(kind) = undrawn {
            list["roof"]["undrawn"] = json!(kind);
        }
        // Éléments restés dans un doublage : la barre d'état mène au contrôle qui les repose.
        list["off_face"] = json!(self
            .project_of_doc(plancraft_commands::lining_pose::count)
            .unwrap_or_default());
        // Ouvertures restées au-dessus de leur mur après le départ de leur lucarne.
        list["above_wall"] = json!(self
            .project_of_doc(plancraft_commands::roof_check::count_above_wall)
            .unwrap_or_default());
        Ok(list)
    }

    /// Variantes du projet (S13.3/REQ-05) : `variant.list`, la courante marquée `active`.
    pub fn variants(&mut self) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        self.execute("variant.list", json!({ "doc": doc }))
    }

    /// Montre et édite la variante `variant_id` (`variant.switch`, annulable). L'outil en cours
    /// repart sur le niveau affiché.
    pub fn switch_variant(&mut self, variant_id: &str) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        self.execute(
            "variant.switch",
            json!({ "doc": doc, "variant_id": variant_id }),
        )?;
        self.restart_tool();
        Ok(())
    }

    /// Indicateurs et plans de deux à quatre variantes côte à côte (S13.3/REQ-05), au niveau
    /// affiché : `variant.compare`.
    pub fn compare_variants(
        &mut self,
        variant_ids: &[String],
        width: u32,
        height: u32,
    ) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        if !(2..=4).contains(&variant_ids.len()) {
            let mut params = serde_json::Map::new();
            params.insert("count".to_owned(), json!(variant_ids.len()));
            return Err(UiError {
                code: "invalid_input".into(),
                message: i18n::translate(&self.lang, "variant-compare-count", &params),
                path: Some("/variant_ids".into()),
            });
        }
        let mut input = json!({ "doc": doc, "variant_ids": variant_ids,
                                "width": width, "height": height });
        if let Some(level) = self.active_level() {
            input["level_id"] = json!(level);
        }
        self.execute("variant.compare", input)
    }

    fn active_level(&self) -> Option<ProjectId> {
        let doc = self.doc.as_ref()?;
        let ws = self.ws();
        let p = &ws.doc(doc).ok()?.project;
        plancraft_commands::view::view(&ws, doc, PLAN_VIEW)
            .ok()?
            .active_level(p)
    }

    /// Le plan de toiture est affiché (S24.23).
    pub(crate) fn roof_plan(&self) -> bool {
        let Some(doc) = &self.doc else {
            return false;
        };
        let ws = self.ws();
        let Ok(d) = ws.doc(doc) else {
            return false;
        };
        plancraft_commands::view::view(&ws, doc, PLAN_VIEW).is_ok_and(|v| v.shows_roofs(&d.project))
    }

    /// Montre tous les toits vus de dessus (S24.23), jusqu'au choix d'un niveau.
    pub fn show_roof_plan(&mut self) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        self.execute(
            "view.show_level",
            json!({ "doc": doc, "view_id": PLAN_VIEW }),
        )?;
        self.sync_tool();
        Ok(())
    }

    /// L'outil `name` pose autre chose qu'un toit : le plan de toiture ne montrerait pas l'objet
    /// posé (S24.23/REQ-06). Un outil sans métier (sélection, symétrie, réseau) y reste.
    fn off_roof(&self, name: &str) -> bool {
        name == "place"
            || name.starts_with("place:")
            || name.starts_with("block:")
            // Ses pièces se choisissent sur le plan de l'étage (S15.15).
            || name == "roof-annex"
            || palette::tool(&self.registry, name).is_some_and(|(_, t)| t.trade != "roof")
    }

    /// Revient du plan de toiture au niveau qu'il couvre.
    fn leave_roof_plan(&mut self) -> Result<(), UiError> {
        match self.active_level() {
            Some(level) if self.roof_plan() => self.set_level(level),
            _ => Ok(()),
        }
    }

    /// Choix du sélecteur de niveau : un identifiant de niveau, ou `roof` pour la toiture.
    pub fn choose_level(&mut self, choice: &str) -> Result<(), UiError> {
        if choice == "roof" {
            return self.show_roof_plan();
        }
        let id = choice
            .parse()
            .map_err(|_| self.ui_error("level_not_found", "app-no-level", json!({})))?;
        self.set_level(id)
    }

    /// Toit et pan sous un point du plan, par `roof.pick` : tous les toits dans le plan de
    /// toiture, ceux du niveau affiché sinon. Un toit masqué, seul ou avec son métier, est ignoré
    /// (S24.21/REQ-05) ; le plan de toiture dessine tous les métiers.
    pub(crate) fn roof_at(&mut self, world: [f64; 2]) -> Option<(ProjectId, u32)> {
        self.roof_hit(world).map(|h| (h.roof, h.plane))
    }

    fn roof_hit(&mut self, world: [f64; 2]) -> Option<roof_ui::Hit> {
        let doc = self.doc.clone()?;
        let mut input = json!({ "doc": doc, "point": world });
        let mut hidden = visibility::hidden(&self.ws(), &doc, PLAN_VIEW);
        if self.roof_plan() {
            hidden.trades.clear();
        } else {
            input["level_id"] = json!(self.active_level()?);
        }
        let hit = self.execute("roof.pick", input).ok()?;
        let roof: ProjectId = serde_json::from_value(hit["roof_id"].clone()).ok()?;
        if !hidden.is_empty() && self.project_of_doc(|p| hidden.masked(p).contains(&roof))? {
            return None;
        }
        Some(roof_ui::Hit {
            roof,
            plane: hit["plane_index"].as_u64()? as u32,
            opening: serde_json::from_value(hit["opening_id"].clone()).ok(),
        })
    }

    /// Lucarne ou fenêtre de toit (S24.23/REQ-06) : le pan cliqué la porte. Faux hors d'un toit.
    fn on_roof(&mut self, command: &str, params: &mut serde_json::Map<String, Value>) -> bool {
        if !matches!(command, "dormer.create" | "roof_window.place") {
            return true;
        }
        let at = params
            .get("position")
            .and_then(|p| serde_json::from_value(p.clone()).ok());
        let Some((roof, plane)) = at.and_then(|p| self.roof_at(p)) else {
            return false;
        };
        params.insert("roof_id".into(), json!(roof));
        params.insert("plane_id".into(), json!(plane));
        true
    }

    /// Change le niveau affiché.
    pub fn set_level(&mut self, level_id: ProjectId) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        self.execute(
            "view.show_level",
            json!({ "doc": doc, "view_id": PLAN_VIEW, "level_id": level_id }),
        )?;
        self.restart_tool();
        Ok(())
    }

    /// Taille de la vue centrale, en pixels physiques.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.area = [width.max(1), height.max(1)];
        self.viewport = self.area;
        self.relayout();
    }

    /// Taille de la fenêtre reportée sur la vue plan du document (état d'affichage de la
    /// session, comme le centre et le zoom). Pas par `view.plan.set` : cette commande modifie le
    /// projet et entre dans l'historique, alors qu'une fenêtre redimensionnée ne change rien au
    /// projet.
    pub(crate) fn sync_viewport(&mut self) {
        let Some(doc) = self.doc.clone() else {
            return;
        };
        let viewport = self.viewport;
        if let Ok(d) = self.ws().doc_mut(&doc) {
            if let Some(v) = d.views.get_mut(PLAN_VIEW) {
                v.viewport = viewport;
            }
        }
    }

    /// Cadre tout le niveau.
    pub fn fit(&mut self) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        self.execute("view.fit", json!({ "doc": doc, "view_id": PLAN_VIEW }))
            .map(|_| ())
    }

    /// Zoom d'un facteur autour du pixel `px` (molette).
    pub fn zoom_at(&mut self, factor: f64, px: [f64; 2]) -> Result<(), UiError> {
        if factor > 0.0 && self.orbit(0.0, 0.0, 1.0 / factor, Some(px))? {
            return Ok(());
        }
        let doc = self.doc_or_err()?;
        let center = self.to_world(px);
        let mut input = json!({ "doc": doc, "view_id": PLAN_VIEW, "factor": factor });
        if let Some(c) = center {
            input["center"] = json!(c);
        }
        self.execute("view.zoom", input).map(|_| ())
    }

    /// Zoom d'un facteur autour du centre de la vue (menus).
    pub fn zoom_center(&mut self, factor: f64) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        self.execute(
            "view.zoom",
            json!({ "doc": doc, "view_id": PLAN_VIEW, "factor": factor }),
        )
        .map(|_| ())
    }

    /// Glisse la vue de `(dx, dy)` pixels (le dessin suit le pointeur).
    pub fn pan_px(&mut self, dx: f64, dy: f64) -> Result<(), UiError> {
        if self.orbit(dx, dy, 1.0, None)? {
            return Ok(());
        }
        let doc = self.doc_or_err()?;
        let k = {
            let ws = self.ws();
            plancraft_commands::view::view(&ws, &doc, PLAN_VIEW)
                .map(|v| v.px_per_mm())
                .unwrap_or(1.0)
        };
        self.execute(
            "view.pan",
            json!({ "doc": doc, "view_id": PLAN_VIEW, "dx": -dx / k, "dy": dy / k }),
        )
        .map(|_| ())
    }

    fn view(&self) -> Option<plancraft_commands::view::PlanView> {
        let doc = self.doc.as_ref()?;
        let ws = self.ws();
        let mut v = plancraft_commands::view::view(&ws, doc, PLAN_VIEW)
            .ok()?
            .clone();
        v.viewport = self.viewport;
        Some(v)
    }

    /// Point du projet (mm) → pixels de la vue.
    pub fn to_screen(&self, world: [f64; 2]) -> Option<[f64; 2]> {
        let o = self.plan_offset;
        self.view().map(|v| {
            let p = v.to_screen(world);
            [p[0] + o[0], p[1] + o[1]]
        })
    }

    fn to_world(&self, px: [f64; 2]) -> Option<[f64; 2]> {
        let o = self.plan_offset;
        self.view()
            .map(|v| v.to_world([px[0] - o[0], px[1] - o[1]]))
    }

    /// Outil actif.
    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    /// Choisit l'outil : `select`, `wall` ou `place:<objet>` (objet de la bibliothèque). Un
    /// métier masqué dans le plan est montré de nouveau (S24.21/REQ-06).
    pub fn set_tool(&mut self, name: &str) -> Result<(), UiError> {
        self.pick_tool(name)?;
        if self.off_roof(name) {
            self.leave_roof_plan()?;
        }
        self.reveal_tool(name)
    }

    /// Efface ce que l'outil quitté montrait sous le pointeur : ouverture, toit, démolition.
    fn forget_previews(&mut self) {
        self.opening_preview = None;
        self.forget_roof_preview();
        self.demolition = None;
    }

    fn pick_tool(&mut self, name: &str) -> Result<(), UiError> {
        self.forget_previews();
        let key = if name.starts_with("place:") {
            "place"
        } else {
            name
        };
        if plancraft_commands::mode::tool_command(key).is_some() || key == "select" {
            let profile = plancraft_commands::mode::profile(self.mode());
            if !profile.tools.iter().any(|t| t == key) {
                let mut params = serde_json::Map::new();
                params.insert("tool".to_owned(), json!(key));
                return Err(UiError {
                    code: "tool_hidden".into(),
                    message: i18n::translate(&self.lang, "mode-tool-hidden", &params),
                    path: None,
                });
            }
        }
        if let Some(id) = name.strip_prefix("block:") {
            self.doc_or_err()?;
            let block_id: ProjectId = id.parse().map_err(|_| UiError {
                code: "block_not_found".into(),
                message: i18n::translate(
                    &self.lang,
                    "error-block-not-found",
                    &json!({ "block_id": id })
                        .as_object()
                        .cloned()
                        .unwrap_or_default(),
                ),
                path: None,
            })?;
            self.tool = Tool::Place(PlaceTool {
                item_id: String::new(),
                block_id: Some(block_id),
                rotation_deg: 0.0,
                cursor: self.cursor,
            });
            self.share_tool(None);
            return Ok(());
        }
        if let Some(item_id) = name.strip_prefix("place:") {
            self.doc_or_err()?;
            if plancraft_commands::library::item(item_id).is_none() {
                return Err(self.error(&plancraft_commands::library::item_not_found(item_id, "")));
            }
            self.tool = Tool::Place(PlaceTool {
                item_id: item_id.to_owned(),
                block_id: None,
                rotation_deg: 0.0,
                cursor: self.cursor,
            });
            self.share_tool(None);
            return Ok(());
        }
        if palette::tool(&self.registry, name).is_some() {
            palette::check(&self.registry, name, self.mode()).map_err(|code| {
                let mut params = serde_json::Map::new();
                params.insert("tool".to_owned(), json!(name));
                let key = if code == "tool_hidden" {
                    "mode-tool-hidden"
                } else {
                    "tool-unavailable-named"
                };
                UiError {
                    code: code.into(),
                    message: i18n::translate(&self.lang, key, &params),
                    path: None,
                }
            })?;
        }
        self.tool = match name {
            "wall" | "partition" => {
                let doc = self.doc_or_err()?;
                let level = self.active_level().ok_or_else(|| UiError {
                    code: "level_not_found".into(),
                    message: i18n::translate(&self.lang, "app-no-level", &Default::default()),
                    path: None,
                })?;
                let unit = {
                    let ws = self.ws();
                    ws.doc(&doc)
                        .map(|d| d.project.display_units.length)
                        .map_err(|e| self.error(&e))?
                };
                let mut t = WallTool::new(doc.clone(), level, unit);
                if name == "partition" {
                    t.command = "partition.create";
                }
                t.params = self.shared_params(name);
                self.tune(&mut t);
                Tool::Wall(Box::new(t))
            }
            sketch_ui::SKETCH_TOOL => self.sketch_tool(self.shared_params(name))?,
            elec_ui::LINK_TOOL => {
                self.doc_or_err()?;
                Tool::Link(elec_ui::LinkTool::default())
            }
            _ if annotate::Kind::of(name).is_some() => {
                self.doc_or_err()?;
                let id = plancraft_commands::tools::TOOLS
                    .iter()
                    .find(|t| t.id == name)
                    .map_or("dimension", |t| t.id);
                let scale = self.view().map(|v| f64::from(v.scale)).unwrap_or(1.0);
                let mut t = annotate::AnnotateTool::new(id, self.annotation_view.clone())
                    .expect("outil d'annotation");
                t.scale = scale;
                t.set_params(self.shared_params(name));
                Tool::Annotate(Box::new(t))
            }
            _ => match palette::apply_tool(name) {
                Some((id, command)) => {
                    self.doc_or_err()?;
                    Tool::Apply(ApplyTool {
                        id,
                        command,
                        params: self.shared_params(name),
                    })
                }
                None => match self.gesture_tool(name)? {
                    Some(t) => Tool::Gesture(Box::new(t)),
                    None => Tool::Select,
                },
            },
        };
        let shared = (name == active_tool::SELECT || palette::tool(&self.registry, name).is_some())
            .then_some(name);
        self.share_tool(shared.or(Some(active_tool::SELECT)));
        self.share_stair_levels();
        Ok(())
    }

    /// Niveaux par défaut de l'escalier (S24.5/REQ-07) recopiés dans l'outil actif partagé :
    /// la barre de commande et `tool.get` les montrent, un réglage de la barre les garde.
    fn share_stair_levels(&mut self) {
        let Tool::Gesture(t) = &self.tool else {
            return;
        };
        if t.command != "stair.create" {
            return;
        }
        let params = t.params.clone();
        let shared = {
            let mut ws = self.ws();
            if let Some(at) = ws.active_tool.as_mut() {
                for k in ["from_level_id", "to_level_id"] {
                    if let Some(v) = params.get(k) {
                        at.params.entry(k).or_insert_with(|| v.clone());
                    }
                }
            }
            ws.active_tool.clone()
        };
        self.shared_seen = shared;
    }

    /// Outil `name` conduit par son geste (S24.1) : geste, hôte et champs remplis déclarés au
    /// registre ; accrochage aux murs du niveau actif.
    fn gesture_tool(&self, name: &str) -> Result<Option<gesture::GestureTool>, UiError> {
        let Some((id, command, gesture, host)) = palette::gesture_tool(name) else {
            return Ok(None);
        };
        self.doc_or_err()?;
        let fills = palette::tool(&self.registry, name)
            .map(|(_, t)| t.fills.clone())
            .unwrap_or_default();
        // Points à 3 coordonnées dans le schéma (réseaux posés en altitude) : z = 0.
        let dims = fills
            .first()
            .and_then(|f| {
                let prop = &self.registry.input_schema(command).ok()?["properties"][f];
                let item = if prop["items"]["type"] == "array" {
                    &prop["items"]
                } else {
                    prop
                };
                item["minItems"].as_u64()
            })
            .unwrap_or(2) as usize;
        let mut t = gesture::GestureTool::new(id, command, gesture, fills);
        t.dims = dims;
        t.host = host;
        t.params = self.shared_params(name);
        // S24.8/REQ-04 : une longueur tapée avant le clic règle la hauteur de l'appareil.
        if command == elec_ui::PLACE {
            t.typed_field = elec_ui::kind(&t.params).map(elec_ui::typed_field);
        }
        if command == UNDERLAY_SCALE {
            t.measured_field = Some("distance_mm");
        }
        // S24.5/REQ-07 : escalier du niveau actif au niveau immédiatement supérieur.
        if command == "stair.create" {
            if let Some(level) = self.active_level() {
                let doc = self.doc.clone().unwrap_or_default();
                let upper = self
                    .ws()
                    .doc(&doc)
                    .ok()
                    .and_then(|d| structure::upper_level(&d.project, level));
                t.params
                    .entry("from_level_id")
                    .or_insert_with(|| json!(level));
                if let Some(u) = upper {
                    t.params.entry("to_level_id").or_insert_with(|| json!(u));
                }
            }
        }
        t.unit = self.length_unit();
        self.aim(&mut t);
        Ok(Some(t))
    }

    /// Cibles d'accrochage du niveau `level` ; aucune quand les murs sont masqués à l'écran
    /// (S24.21/REQ-05).
    pub(crate) fn snap_targets(&self, level: ProjectId) -> Vec<SnapTarget> {
        let Some(doc) = &self.doc else {
            return Vec::new();
        };
        let ws = self.ws();
        let hidden = visibility::hidden(&ws, doc, PLAN_VIEW);
        if hidden.trades.contains(&Trade::Structure) {
            return Vec::new();
        }
        ws.doc(doc)
            .map(|d| wall_snap_targets(&hidden.visible_project(&d.project), level))
            .unwrap_or_default()
    }

    /// Accrochages d'un outil conduit par son geste : murs, réglages et repères du niveau actif.
    pub(crate) fn aim(&self, t: &mut gesture::GestureTool) {
        let k = self.view().map(|v| v.px_per_mm()).unwrap_or(1.0);
        t.snap_tolerance = SNAP_PX / k;
        t.close_tolerance = SNAP_PX / k;
        let targets = self.active_level().map(|l| self.snap_targets(l));
        let targets = targets.unwrap_or_default();
        if let (Some(level), Ok(d)) = (
            self.active_level(),
            self.ws().doc(&self.doc.clone().unwrap_or_default()),
        ) {
            t.snap_targets = targets;
            // S24.18 : réglages d'accrochage du projet et repères du niveau.
            t.snap_settings = Some(d.project.snap.clone());
            t.guides = level_guides(&d.project, level);
        }
        // Un désordre se pose au point cliqué, jamais ramené sur l'axe d'un mur (S24.19/REQ-07) ;
        // les bouts d'une cote d'un fond de plan suivent l'image, pas le dessin.
        t.suspended =
            self.snap_suspended || t.command == renovation::DEFECT || t.command == UNDERLAY_SCALE;
    }

    /// Hôte de la catégorie `host` sous le pixel `px` : identifiant et position le long de son
    /// axe, en mm depuis son départ (S24.1/REQ-04).
    fn host_hit(&mut self, px: [f64; 2], world: [f64; 2], host: &str) -> Option<gesture::HostHit> {
        if host == "face" {
            return self.face_hit(px, world);
        }
        if host == "room" {
            let id = self.room_at(world)?;
            return Some(gesture::HostHit {
                id,
                offset: 0.0,
                face: None,
            });
        }
        let id = self.pick(px)?;
        let doc = self.doc.clone()?;
        let ws = self.ws();
        let d = ws.doc(&doc).ok()?;
        let o = plancraft_commands::describe::find_object(&d.project, id)?;
        // Une cloison porte une porte, une prise ou une coupe comme tout autre mur.
        let category = match o.category {
            "partition" => "wall",
            c => c,
        };
        if category != host {
            return None;
        }
        let w = d
            .project
            .levels
            .iter()
            .flat_map(|l| l.walls.iter())
            .find(|w| w.id == id)?;
        let (dx, dy) = (w.end[0] - w.start[0], w.end[1] - w.start[1]);
        let len = dx.hypot(dy);
        if len < 1e-9 {
            return None;
        }
        let t = ((world[0] - w.start[0]) * dx + (world[1] - w.start[1]) * dy) / len;
        Some(gesture::HostHit {
            id,
            offset: t.clamp(0.0, len),
            face: Some(gesture::wall_face(w, &d.project.wall_types, world)),
        })
    }

    /// Pièce fermée du niveau affiché sous un point du plan, même sous un meuble ou un toit (S15.15).
    pub(crate) fn room_at(&self, world: [f64; 2]) -> Option<ProjectId> {
        let level = self.active_level()?;
        self.project_of_doc(|p| {
            let rooms = p
                .levels
                .iter()
                .filter(|l| l.id == level)
                .flat_map(|l| &l.rooms);
            let mut closed = rooms.filter(|r| r.state == plancraft_model::RoomState::Closed);
            let hit = closed.find(|r| plancraft_geom::ceiling::contains(&r.polygon, world));
            hit.map(|r| r.id)
        })?
    }

    /// Face visée en vue plan par le pinceau ou la pipette (S24.14) : côté gauche ou droit d'un
    /// mur selon le côté du tracé où tombe le clic, sol de la pièce sous le clic, dessus d'un
    /// plancher sans pièce, sinon l'objet entier ; rien hors de tout objet et de toute pièce
    /// (REQ-04). En 3D, la face vient de `view.3d.pick` ([`Self::face_click_3d`]).
    fn face_hit(&mut self, px: [f64; 2], world: [f64; 2]) -> Option<gesture::HostHit> {
        let picked = self.pick(px);
        let level = self.active_level();
        let doc = self.doc.clone()?;
        let ws = self.ws();
        let p = &ws.doc(&doc).ok()?.project;
        let hit = |id, face| gesture::HostHit {
            id,
            offset: 0.0,
            face,
        };
        let mut slab = None;
        if let Some(id) = picked {
            if let Some(w) = p
                .levels
                .iter()
                .flat_map(|l| l.walls.iter())
                .find(|w| w.id == id)
            {
                return Some(hit(id, Some(gesture::wall_face(w, &p.wall_types, world))));
            }
            let o = plancraft_commands::describe::find_object(p, id)?;
            match o.category {
                "room" => {}
                "slab" => slab = Some(hit(id, Some("top"))),
                _ => return Some(hit(id, None)),
            }
        }
        let hidden = visibility::hidden(&ws, &doc, PLAN_VIEW);
        let l = p.levels.iter().find(|l| Some(l.id) == level)?;
        l.rooms
            .iter()
            .filter(|r| !hidden.trades.contains(&Trade::Rooms) && !hidden.objects.contains(&r.id))
            .find(|r| plancraft_geom::ceiling::contains(&r.polygon, world))
            .map(|r| hit(r.id, Some("floor")))
            .or(slab)
    }

    /// Clic dans la vue 3D avec un outil d'hôte `face` (S24.14) : la face rendue par
    /// `view.3d.pick` passe au geste comme en plan. `false` : pas un outil de face.
    pub(crate) fn face_click_3d(&mut self, picked: &Value) -> Result<bool, UiError> {
        if !matches!(&self.tool, Tool::Gesture(t) if t.host == Some("face")) {
            return Ok(false);
        }
        let id = |v: &Value| v.as_str().and_then(|s| s.parse::<ProjectId>().ok());
        let hit = id(&picked["face"]["object_id"]).map(|id| gesture::HostHit {
            id,
            offset: 0.0,
            face: picked["face"]["face"]
                .as_str()
                .and_then(plancraft_render::material::face_name),
        });
        let object = hit.as_ref().map(|h| h.id);
        self.gesture_input(gesture::Input::Click([0.0, 0.0], hit), object)?;
        Ok(true)
    }

    /// Commande de pose d'ouverture de l'outil actif, s'il en est une (S24.4).
    fn opening_command(&self) -> Option<&'static str> {
        match &self.tool {
            Tool::Gesture(t) if openings::is_opening(t.command) => Some(t.command),
            _ => None,
        }
    }

    /// Aperçu de l'ouverture proposée (S24.4/REQ-02, REQ-05).
    pub fn opening_preview(&self) -> Option<&openings::Preview> {
        self.opening_preview.as_ref()
    }

    /// Recalcule l'aperçu de l'ouverture pour le curseur au pixel `px` (point `world`) : mur
    /// visé, entrée de la commande, appel à blanc ; `None` hors d'un mur.
    fn update_opening_preview(&mut self, px: Option<[f64; 2]>, world: [f64; 2]) {
        let Some(command) = self.opening_command() else {
            self.opening_preview = None;
            return;
        };
        let wall = match px {
            Some(px) => self.host_hit(px, world, "wall").map(|h| h.id),
            // Touche : même mur que l'aperçu en cours.
            None => self.opening_preview.as_ref().map(|p| p.target.wall_id),
        };
        let (Some(wall), Some(doc)) = (wall, self.doc.clone()) else {
            self.opening_preview = None;
            return;
        };
        let target = {
            let ws = self.ws();
            ws.doc(&doc).ok().and_then(|d| {
                let t = openings::Target::of(&d.project, wall, world)?;
                let along = (t.t / t.length()).clamp(0.0, 1.0);
                Some((t, openings::room_side(&d.project, wall, along)))
            })
        };
        let Some((target, inside)) = target else {
            self.opening_preview = None;
            return;
        };
        let Tool::Gesture(t) = &self.tool else {
            return;
        };
        let typed = (!t.typed().is_empty())
            .then(|| plancraft_render::tools::parse_length(t.typed(), t.unit))
            .flatten();
        let mut params = t.params.clone();
        params.extend(target.fills(command, &t.params, typed));
        // Sans choix de l'utilisateur, l'ouvrant va du côté de la pièce.
        if let (true, Some(side)) = (openings::has_leaf(command), inside) {
            params.entry("opens_to").or_insert_with(|| json!(side));
        }
        let call = ApplyTool {
            id: t.id,
            command,
            params,
        };
        let input = match self.apply_input(&call, None, Some(wall)) {
            Ok(v) => v,
            Err(_) => {
                self.opening_preview = None;
                return;
            }
        };
        let error = {
            let ws = self.ws();
            plancraft_commands::opening_handles::try_place(&ws, command, &input).err()
        };
        let drawing = openings::drawing(command, &target, &input, error.is_some());
        self.opening_preview = Some(openings::Preview {
            target,
            drawing,
            input,
            error,
        });
    }

    /// Traits de l'aperçu d'ouverture (mm) et leur couleur, textes de cote à 12 px pour une
    /// vue de `px_per_mm` pixels par mm (S24.4/REQ-02).
    pub fn opening_strokes(&self, px_per_mm: f64) -> Option<(Strokes, [u8; 4])> {
        let p = self.opening_preview.as_ref()?;
        let unit = self.length_unit();
        let [a, b] = p.drawing.distances();
        let labels = [
            plancraft_commands::view::format_length(a, unit, &self.lang),
            plancraft_commands::view::format_length(b, unit, &self.lang),
        ];
        let h = 12.0 / px_per_mm.max(1e-9);
        Some((
            p.drawing.strokes(&labels, h),
            plancraft_render::opening_preview::rgba(p.drawing.error),
        ))
    }

    /// Pose l'ouverture de l'aperçu (S24.4/REQ-03) : refus traduit sans appel si elle ne tient
    /// pas (REQ-05) ; l'outil reste actif pour la suivante (REQ-12).
    fn place_opening(&mut self) -> Result<(), UiError> {
        let Some(command) = self.opening_command() else {
            return Ok(());
        };
        let Some(preview) = self.opening_preview.clone() else {
            return Err(self.ui_error("gesture_host_missing", "gesture-host-missing", json!({})));
        };
        if let Some(e) = &preview.error {
            return Err(self.error(e));
        }
        let tool = self.tool.name();
        self.pose(tool, command, preview.input.clone())?;
        if let Tool::Gesture(t) = &mut self.tool {
            t.done();
        }
        self.update_opening_preview(None, preview.target.cursor);
        self.publish_gesture();
        Ok(())
    }

    /// Touche pendant la pose d'une ouverture : F, G, distance tapée puis Entrée (REQ-04,
    /// REQ-06, REQ-07). `true` si la touche a servi.
    fn opening_key(&mut self, key: &str) -> Result<bool, UiError> {
        let Some(command) = self.opening_command() else {
            return Ok(false);
        };
        let typed = matches!(&self.tool, Tool::Gesture(t) if !t.typed().is_empty());
        if key == "Enter" && typed {
            let r = self.place_opening();
            if let Tool::Gesture(t) = &mut self.tool {
                t.done();
            }
            r?;
            return Ok(true);
        }
        let shown = self
            .opening_preview
            .as_ref()
            .and_then(|p| p.input.get("opens_to").cloned());
        let used = match &mut self.tool {
            Tool::Gesture(t) => match key {
                "f" | "F" if openings::has_leaf(command) => {
                    // F retourne le sens affiché, même proposé d'après la pièce.
                    if let Some(side) = shown {
                        t.params.entry("opens_to").or_insert(side);
                    }
                    openings::key(command, &mut t.params, key)
                }
                "Backspace" if typed => {
                    t.handle(gesture::Input::Backspace);
                    true
                }
                k if openings::key(command, &mut t.params, k) => true,
                k => match (k.chars().next(), k.chars().count()) {
                    (Some(c), 1) if !c.is_control() => {
                        t.handle(gesture::Input::Char(c));
                        true
                    }
                    _ => false,
                },
            },
            _ => false,
        };
        if used {
            if let Some(cursor) = self.opening_preview.as_ref().map(|p| p.target.cursor) {
                self.update_opening_preview(None, cursor);
            }
        }
        Ok(used)
    }

    /// Passe un évènement à l'outil du geste ; exécute la commande quand le geste aboutit
    /// (une seule opération, REQ-15) ; le geste reste en cours si elle échoue (REQ-16).
    fn gesture_input(
        &mut self,
        input: gesture::Input,
        hit: Option<ProjectId>,
    ) -> Result<(), UiError> {
        let Tool::Gesture(t) = &mut self.tool else {
            return Ok(());
        };
        let step = t.handle(input);
        let (id, command, mut params) = (t.id, t.command, t.params.clone());
        let result = match step {
            gesture::Step::Pending => Ok(()),
            gesture::Step::Cancelled => Ok(()),
            gesture::Step::Refused(key) => {
                Err(self.ui_error(&key.replace('-', "_"), key, json!({})))
            }
            gesture::Step::Call(fills) => {
                params.extend(fills);
                // S24.9 : sanitaire dos au mur et tourné ; réseau en 3D (pente, raccords).
                if let Tool::Gesture(t) = &self.tool {
                    let (rotation, extra) = (t.rotation_deg, t.extra.clone());
                    self.plumb_input(command, &mut params, rotation, &extra);
                }
                // S24.8/REQ-02 : appareil mural cliqué près d'un mur, accroché à ce mur.
                if command == elec_ui::PLACE && !params.contains_key("wall_id") {
                    if let Some(wall) = self.elec_attach(&params) {
                        params.insert("wall_id".into(), json!(wall));
                    }
                }
                // S24.19/REQ-07 : désordre rattaché au mur cliqué.
                if command == renovation::DEFECT && !params.contains_key("wall_id") {
                    if let Some(wall) = hit.filter(|w| self.beside_wall(*w, &params)) {
                        params.insert("wall_id".into(), json!(wall));
                    }
                }
                if !self.on_roof(command, &mut params) {
                    self.publish_gesture();
                    return Err(self.ui_error("no_roof_here", "roof-tool-no-roof", json!({})));
                }
                match (command == "material.apply")
                    .then(|| self.brush_refusal(&params))
                    .flatten()
                {
                    Some(key) => Err(self.ui_error(&key.replace('-', "_"), key, json!({}))),
                    None => self.run_gesture_call(id, command, params, hit),
                }
            }
        };
        self.publish_gesture();
        result
    }

    /// Appel unique de la commande d'un geste abouti (REQ-15), puis le geste repart de zéro.
    fn run_gesture_call(
        &mut self,
        id: &'static str,
        command: &'static str,
        params: serde_json::Map<String, Value>,
        hit: Option<ProjectId>,
    ) -> Result<(), UiError> {
        let call = ApplyTool {
            id,
            command,
            params,
        };
        let out = self
            .apply_input(&call, None, hit)
            .and_then(|input| self.pose(id, command, input));
        if let Ok(v) = &out {
            let v = v.clone();
            // S24.14/REQ-05 : la pipette passe au pinceau avec le matériau lu, que le panneau
            // Matériaux montre comme matériau courant.
            if let ("material.pick", Some(m)) = (command, v["material_id"].as_str()) {
                self.execute(
                    "tool.set",
                    json!({ "tool": "brush", "params": { "material_id": m } }),
                )?;
                self.sync_tool();
                return Ok(());
            }
            if command == "material.pick" {
                if let Tool::Gesture(t) = &mut self.tool {
                    t.done();
                }
                let key = "material-pick-none";
                return Err(self.ui_error("material_pick_none", key, json!({})));
            }
            self.open_created(command, &v);
            self.stair_check = None;
            if let Tool::Gesture(t) = &mut self.tool {
                t.done();
            }
            // Fond mis à l'échelle : l'outil a fini, la vue montre le plan à sa vraie taille.
            if command == UNDERLAY_SCALE {
                self.select_tool();
                self.fit_plan();
                return Ok(());
            }
            if selection::is_edit_tool(id) {
                // Symétrie ou réseau du menu contextuel (S24.17) : un seul appel.
                self.select_tool();
                let doc = self.doc_or_err()?;
                return self.select_created(&doc, &v);
            }
            // Désordre posé : choisi, pour préciser type, gravité et commentaire (S24.19).
            if command == renovation::DEFECT {
                let doc = self.doc_or_err()?;
                self.execute(
                    "selection.set",
                    json!({ "doc": doc, "object_ids": [v["defect_id"]] }),
                )?;
            }
            // Nouveaux objets : nouvelles cibles d'accrochage.
            if let Ok(Some(fresh)) = self.gesture_tool(id) {
                if let Tool::Gesture(t) = &mut self.tool {
                    t.snap_targets = fresh.snap_targets;
                    t.snap_settings = fresh.snap_settings;
                    t.guides = fresh.guides;
                }
            }
        }
        out.map(|_| ())
    }

    /// Touche Maj enfoncée ou relâchée, donnée par la coquille (S24.5).
    pub fn set_shift(&mut self, on: bool) {
        self.shift = on;
    }

    /// Maj+clic avec un outil à contour du métier Structure (S24.5/REQ-02, REQ-03) : le contour
    /// de la pièce fermée sous le point devient le polygone de l'outil, en une opération ; hors
    /// d'une pièce, `structure-no-room` sans appel. `false` : pas un outil à contour.
    fn outline_click(&mut self, world: [f64; 2]) -> Result<bool, UiError> {
        let (id, command, fills, gesture) = match &self.tool {
            Tool::Gesture(t)
                if structure::OUTLINE_COMMANDS.contains(&t.command)
                    || t.command == structure::EDGE_COMMAND =>
            {
                (t.id, t.command, t.fills.clone(), t.gesture)
            }
            _ => return Ok(false),
        };
        let doc = self.doc_or_err()?;
        let Some(level) = self.active_level() else {
            return Ok(false);
        };
        if command == structure::EDGE_COMMAND {
            // REQ-13 : le bord de trémie sous le clic devient le tracé.
            let k = self.view().map(|v| v.px_per_mm()).unwrap_or(1.0);
            let edge = self
                .ws()
                .doc(&doc)
                .ok()
                .and_then(|d| structure::opening_edge(&d.project, level, world, SNAP_PX / k));
            let Some(edge) = edge else {
                return Err(self.ui_error(
                    "structure_no_opening_edge",
                    "structure-no-opening-edge",
                    json!({}),
                ));
            };
            let points: Vec<Vec<f64>> = edge.iter().map(|p| p.to_vec()).collect();
            return self.outline_call(id, command, &fills, gesture, &points);
        }
        let out = {
            let mut ws = self.ws();
            self.registry.execute(
                "structure.room_outline",
                json!({ "doc": doc, "level_id": level, "point": world }),
                &mut ws,
            )
        };
        let ring: Vec<[f64; 2]> = match out {
            Ok(o) => serde_json::from_value(o.output["polygon"].clone()).unwrap_or_default(),
            Err(e) if e.code == "structure_no_room" => {
                return Err(self.ui_error("structure_no_room", "structure-no-room", json!({})));
            }
            Err(e) => return Err(self.error(&e)),
        };
        let points: Vec<Vec<f64>> = structure::counter_clockwise(ring)
            .iter()
            .map(|p| p.to_vec())
            .collect();
        self.outline_call(id, command, &fills, gesture, &points)
    }

    /// Pose de l'outil sur un contour repris, en une opération.
    fn outline_call(
        &mut self,
        id: &'static str,
        command: &'static str,
        fills: &[String],
        gesture: plancraft_commands::tools::Gesture,
        points: &[Vec<f64>],
    ) -> Result<bool, UiError> {
        let mut params = match &self.tool {
            Tool::Gesture(t) => t.params.clone(),
            _ => serde_json::Map::new(),
        };
        params.extend(gesture::fill(fills, gesture, points, None));
        self.run_gesture_call(id, command, params, None)?;
        self.publish_gesture();
        Ok(true)
    }

    /// Contrôle de l'escalier en aperçu (S24.5/REQ-08) : sortie de `stair.create` (hauteur de
    /// marche, giron…) et `checks` de `stair.check`, calculés sans rien poser.
    pub fn stair_check(&self) -> Option<&Value> {
        self.stair_check.as_ref()
    }

    /// Texte de la barre de commande pour l'escalier en aperçu : marche, giron, confort.
    pub fn stair_summary(&self) -> Option<String> {
        let c = self.stair_check.as_ref()?;
        let unit = self.length_unit();
        let len = |v: Option<f64>| {
            v.map(|v| plancraft_commands::view::format_length(v, unit, &self.lang))
                .unwrap_or_else(|| "–".into())
        };
        let mut args = serde_json::Map::new();
        args.insert("riser".to_owned(), len(c["riser_height"].as_f64()).into());
        args.insert("going".to_owned(), len(c["going"].as_f64()).into());
        args.insert(
            "blondel".to_owned(),
            len(structure::value(c, "blondel")).into(),
        );
        Some(i18n::translate(&self.lang, "structure-stair-check", &args))
    }

    /// Recalcule le contrôle de l'escalier en aperçu : premier point posé, curseur comme
    /// direction de montée (REQ-08).
    fn update_stair_check(&mut self) {
        let (id, command, params, fills, points) = match &self.tool {
            Tool::Gesture(t) if t.command == "stair.create" && t.points().len() == 1 => {
                let pts: Vec<Vec<f64>> = t.preview().iter().map(|p| p.to_vec()).collect();
                (t.id, t.command, t.params.clone(), t.fills.clone(), pts)
            }
            _ => {
                self.stair_check = None;
                return;
            }
        };
        if points.len() < 2 || points[0] == points[1] {
            self.stair_check = None;
            return;
        }
        let mut params = params;
        params.extend(gesture::fill(
            &fills,
            plancraft_commands::tools::Gesture::Segment,
            &points,
            None,
        ));
        let call = ApplyTool {
            id,
            command,
            params,
        };
        self.stair_check = self.apply_input(&call, None, None).ok().and_then(|input| {
            let ws = self.ws();
            plancraft_commands::structure_ui::stair_preview(&ws, &input).ok()
        });
    }

    /// Vue où se posent cotes et annotations (S24.10/REQ-13) : plan par défaut, coupe ou
    /// élévation quand l'interface affiche leur onglet.
    fn set_annotation_view(&mut self, view_id: &str, scale: f64) {
        self.annotation_view = view_id.to_owned();
        if let Tool::Annotate(t) = &mut self.tool {
            t.set_view(view_id, scale);
        }
    }

    /// Pointeur d'un outil d'annotation sur la vue plan : accroche visée au survol, pose au clic.
    fn annotate_plan(&mut self, px: [f64; 2], world: [f64; 2], click: bool) -> Result<(), UiError> {
        let scale = self.view().map(|v| f64::from(v.scale)).unwrap_or(1.0);
        if click {
            self.set_annotation_view(PLAN_VIEW, scale);
            let pick = self.annotation_pick(px, world)?;
            return self.annotate_input(annotate::Input::Click(pick));
        }
        // Survol : l'accroche seule (l'objet sous le curseur ne sert qu'au clic).
        let doc = self.doc_or_err()?;
        let k = self.view().map(|v| v.px_per_mm()).unwrap_or(1.0);
        let dimension = matches!(&self.tool, Tool::Annotate(t) if t.kind.is_dimension());
        let hover = if dimension {
            let found = self.execute(
                "dimension.anchor_at",
                json!({ "doc": doc, "view_id": PLAN_VIEW, "point": world,
                        "tolerance_mm": ANCHOR_PX / k, "screen_filters": true }),
            )?;
            let at = serde_json::from_value(found["point"].clone()).unwrap_or(world);
            let id: Option<ProjectId> =
                serde_json::from_value(found["anchor"]["object_id"].clone()).ok();
            let mark = match found["anchor"]["ref"].as_str() {
                None => AnchorMark::Free,
                Some("center") if id.is_some_and(|id| self.wall_line(id).is_some()) => {
                    AnchorMark::Middle
                }
                Some("center") => AnchorMark::Center,
                Some(_) => AnchorMark::End,
            };
            (mark, at)
        } else {
            (AnchorMark::Free, world)
        };
        if let Tool::Annotate(t) = &mut self.tool {
            t.hover = Some(hover);
        }
        Ok(())
    }

    /// Accroche visée à marquer dans la vue plan (REQ-02) : outils de cote seulement.
    pub fn aimed(&self) -> Option<(AnchorMark, [f64; 2])> {
        match &self.tool {
            Tool::Annotate(t) if t.kind.is_dimension() => t.hover,
            _ => None,
        }
    }

    /// Outil d'annotation ou double-clic sur une coupe ou une élévation affichée (REQ-13) :
    /// `local`, pixel dans la moitié ; point `[u, z]` du dessin d'après le cadrage du rendu.
    fn drawing_point(
        &self,
        pane: &views::PaneRect,
        local: [f64; 2],
    ) -> Result<Option<(plancraft_commands::view::PlanView, [f64; 2])>, UiError> {
        let (doc, Some(id)) = (self.doc_or_err()?, pane.tab.id.as_deref()) else {
            return Ok(None);
        };
        let size = [pane.width.clamp(1, 4096), self.area[1].clamp(1, 4096)];
        let found = {
            let ws = self.ws();
            ws.doc(&doc)
                .and_then(|d| plancraft_render::command::drawing_view(&d.project, id, size))
        };
        let v = found.map_err(|e| self.error(&e))?;
        Ok(v.map(|v| {
            let at = v.to_world(local);
            (v, at)
        }))
    }

    pub(crate) fn annotate_elsewhere(
        &mut self,
        pane: &views::PaneRect,
        px: [f64; 2],
        click: bool,
    ) -> Result<(), UiError> {
        if let Tool::Annotate(t) = &mut self.tool {
            t.hover = None;
        }
        if !click {
            return Ok(());
        }
        let local = [px[0] - f64::from(pane.x), px[1]];
        let Some((v, at)) = self.drawing_point(pane, local)? else {
            return Ok(());
        };
        let id = pane.tab.id.clone().unwrap_or_default();
        // Une coupe n'a ni cotes ni repères de niveau (contrat de S07.2) : le dire.
        let texts = matches!(&self.tool, Tool::Annotate(t)
            if matches!(t.kind, annotate::Kind::Text | annotate::Kind::Leader));
        if pane.tab.kind == plancraft_commands::ui_views::ViewKind::Section && !texts {
            return Err(self.ui_error(
                "dimension_view_unsupported",
                "dimension-view-unsupported",
                json!({}),
            ));
        }
        self.set_annotation_view(&id, f64::from(v.scale));
        self.annotate_input(annotate::Input::Click(annotate::Pick::free(at)))?;
        if let Tool::Annotate(t) = &mut self.tool {
            t.asking_px = t.asking().map(|_| px);
        }
        Ok(())
    }

    /// Double-clic (REQ-12) : ouvre en édition la cote, le texte ou le repère à flèche visé, dans
    /// le plan, une coupe ou une élévation. `false` : rien à éditer ici.
    pub fn double_click(&mut self, px: [f64; 2]) -> Result<bool, UiError> {
        use plancraft_commands::ui_views::ViewKind;
        if !matches!(self.tool, Tool::Select) || self.doc.is_none() {
            return Ok(false);
        }
        let doc = self.doc_or_err()?;
        let pane = self
            .pane_at(px)
            .filter(|p| !cfg!(target_arch = "wasm32") && p.tab.kind != ViewKind::Plan);
        let (view_id, scale, k, at) = match &pane {
            None => {
                let (Some(v), Some(at)) = (self.view(), self.to_world(px)) else {
                    return Ok(false);
                };
                (PLAN_VIEW.to_owned(), v.scale, v.px_per_mm(), at)
            }
            Some(p) if matches!(p.tab.kind, ViewKind::Section | ViewKind::Elevation) => {
                let local = [px[0] - f64::from(p.x), px[1]];
                let Some((v, at)) = self.drawing_point(p, local)? else {
                    return Ok(false);
                };
                let id = p.tab.id.clone().unwrap_or_default();
                (id, v.scale, v.px_per_mm(), at)
            }
            Some(_) => return Ok(false),
        };
        let found = {
            let ws = self.ws();
            // Cotes et textes masqués : rien à éditer (S24.21/REQ-05).
            let hidden = visibility::hidden(&ws, &doc, &view_id);
            if hidden.trades.contains(&Trade::Dimensions) {
                return Ok(false);
            }
            let target = plancraft_commands::dimension::target(&ws, &doc, &view_id).ok();
            let key = target.map(|t| t.id()).or_else(|| view_id.parse().ok());
            ws.doc(&doc).ok().zip(key).and_then(|(d, key)| {
                let shown = hidden.visible_project(&d.project);
                annotate::editable_at(&shown, key, target, scale, at, EDIT_PX / k)
            })
        };
        self.editing = found.map(|(target, text)| annotate::Editing { target, text, px });
        Ok(self.editing.is_some())
    }

    /// Ligne tracée du mur `id`.
    fn wall_line(&self, id: ProjectId) -> Option<([f64; 2], [f64; 2])> {
        let doc = self.doc.as_ref()?;
        let ws = self.ws();
        let d = ws.doc(doc).ok()?;
        d.project
            .levels
            .iter()
            .flat_map(|l| l.walls.iter())
            .find(|w| w.id == id)
            .map(|w| (w.start, w.end))
    }

    /// Ce qui est sous le pixel `px` pour un outil d'annotation : accroche de
    /// `dimension.anchor_at` dans la tolérance de 10 px écran (REQ-02 à REQ-04), objet touché et
    /// ligne du mur touché.
    fn annotation_pick(
        &mut self,
        px: [f64; 2],
        world: [f64; 2],
    ) -> Result<annotate::Pick, UiError> {
        let doc = self.doc_or_err()?;
        let k = self.view().map(|v| v.px_per_mm()).unwrap_or(1.0);
        let found = self.execute(
            "dimension.anchor_at",
            json!({ "doc": doc, "view_id": PLAN_VIEW, "point": world,
                    "tolerance_mm": ANCHOR_PX / k, "screen_filters": true }),
        )?;
        let point = serde_json::from_value(found["point"].clone()).unwrap_or(world);
        let anchor = found["anchor"].as_object().and_then(|a| {
            let id: ProjectId = serde_json::from_value(a.get("object_id")?.clone()).ok()?;
            Some((id, a.get("ref")?.as_str()?.to_owned()))
        });
        let object = self.pick(px);
        let wall = object.and_then(|id| self.wall_line(id));
        Ok(annotate::Pick {
            point,
            anchor,
            object,
            wall,
        })
    }

    /// Passe un évènement à l'outil d'annotation ; exécute la commande quand la pose aboutit
    /// (une opération) ; texte demandé : le champ en place est montré par l'interface.
    fn annotate_input(&mut self, input: annotate::Input) -> Result<(), UiError> {
        let Tool::Annotate(t) = &mut self.tool else {
            return Ok(());
        };
        let command = t.command();
        match t.handle(input) {
            annotate::Step::Pending | annotate::Step::Cancelled | annotate::Step::AskText(_) => {
                Ok(())
            }
            annotate::Step::Refused(key) => {
                Err(self.ui_error(&key.replace('-', "_"), key, json!({})))
            }
            annotate::Step::Call(mut m) => {
                m.insert("doc".into(), json!(self.doc_or_err()?));
                let tool = self.tool.name();
                self.pose(tool, command, Value::Object(m)).map(|_| ())
            }
        }
    }

    /// Champ de texte en place ouvert par l'outil d'annotation, en mm du projet.
    pub fn annotation_text_at(&self) -> Option<[f64; 2]> {
        match &self.tool {
            Tool::Annotate(t) => t.asking(),
            _ => None,
        }
    }

    /// Champ de texte à montrer : pose d'un texte, ou édition après un double-clic.
    pub fn inline_text(&self) -> Option<annotate::InlineText> {
        if let Some(e) = &self.editing {
            return Some(annotate::InlineText {
                at: e.px,
                text: e.text.clone(),
            });
        }
        let Tool::Annotate(t) = &self.tool else {
            return None;
        };
        let at = t.asking_px.or_else(|| self.to_screen(t.asking()?))?;
        Some(annotate::InlineText {
            at,
            text: String::new(),
        })
    }

    /// Champ de texte abandonné (Échap) : rien n'est posé ni changé.
    pub fn cancel_text(&mut self) -> Result<(), UiError> {
        if self.editing.take().is_some() {
            return Ok(());
        }
        self.annotate_input(annotate::Input::Escape)
    }

    /// Texte validé dans le champ en place (Entrée) ; vide : pose abandonnée (REQ-14).
    pub fn annotation_text(&mut self, text: &str) -> Result<(), UiError> {
        if let Some(e) = self.editing.take() {
            // Texte inchangé : pas d'opération vide dans l'historique.
            if e.text == text {
                return Ok(());
            }
            let (annotate::Edited::Dimension(id) | annotate::Edited::Annotation(id)) = e.target;
            return self.edit_annotation(id, text);
        }
        self.annotate_input(annotate::Input::Text(text.to_owned()))
    }

    /// Édition en place d'une cote ou d'un texte (double-clic, REQ-12) : une opération.
    pub fn edit_annotation(&mut self, object_id: ProjectId, text: &str) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        let target = {
            let ws = self.ws();
            let d = ws.doc(&doc).map_err(|e| self.error(&e))?;
            let p = &d.project;
            if p.dimensions
                .values()
                .any(|vd| vd.manual.iter().any(|m| m.id == object_id))
            {
                annotate::Edited::Dimension(object_id)
            } else {
                annotate::Edited::Annotation(object_id)
            }
        };
        let Some((command, mut m)) = annotate::edit(target, text) else {
            return Ok(());
        };
        m.insert("doc".into(), json!(doc));
        self.execute(command, Value::Object(m)).map(|_| ())
    }

    /// Tab (REQ-06) : orientation suivante, reprise par la pastille de la barre de commande.
    fn next_orientation(&mut self) -> Result<(), UiError> {
        self.annotate_input(annotate::Input::Tab)?;
        let Tool::Annotate(t) = &self.tool else {
            return Ok(());
        };
        if t.kind != annotate::Kind::Linear {
            return Ok(());
        }
        let name = t.orientation.name();
        self.set_tool_param("orientation", json!(name))
    }

    /// Recopie les points du geste dans l'outil actif partagé (`tool.get`, S24.1).
    fn publish_gesture(&mut self) {
        let Tool::Gesture(t) = &self.tool else {
            return;
        };
        let (points, typed, id) = (t.points().to_vec(), t.typed().to_owned(), t.id);
        let shared = {
            let mut ws = self.ws();
            if let Some(at) = ws.active_tool.as_mut().filter(|a| a.tool == id) {
                at.points = points;
                at.typed = typed;
            }
            ws.active_tool.clone()
        };
        self.shared_seen = shared;
    }

    /// Revient à l'outil de sélection, partagé comme outil actif.
    fn select_tool(&mut self) {
        self.forget_previews();
        self.tool = Tool::Select;
        self.share_tool(Some(active_tool::SELECT));
    }

    /// Retient l'outil `name` comme outil actif partagé (S14.10), avec ses paramètres en cours
    /// s'il l'est déjà ; `None` : outil propre à l'interface (pose d'un objet).
    fn share_tool(&mut self, name: Option<&str>) {
        self.keep_material();
        let shared = {
            let mut ws = self.ws();
            let mut shared = name.and_then(|n| {
                ws.active_tool
                    .as_ref()
                    .filter(|t| t.tool == n)
                    .cloned()
                    .or_else(|| active_tool::build(&self.registry, n, None).ok())
            });
            // Outil Pinceau choisi (palette, touche B) : il quitte le retrait (S24.14).
            if let Some(at) = shared.as_mut().filter(|at| at.tool == BRUSH) {
                if at.params.get("material_id").is_some_and(Value::is_null) {
                    at.params.remove("material_id");
                }
            }
            if let (Some(at), Some(m)) = (shared.as_mut(), self.known_material(&ws)) {
                fill_brush(at, m);
            }
            ws.active_tool = shared.clone();
            shared
        };
        self.shared_seen = shared;
        let shared = self.shared_seen.as_ref().filter(|t| t.tool == BRUSH);
        if let (Some(at), Tool::Gesture(t)) = (shared, &mut self.tool) {
            t.params = at.params.clone();
        }
    }

    /// Retient le matériau du Pinceau actif (S24.14).
    fn keep_material(&mut self) {
        let m = self
            .ws()
            .active_tool
            .as_ref()
            .filter(|t| t.tool == BRUSH)
            .and_then(|t| t.params.get("material_id")?.as_str().map(str::to_owned));
        if m.is_some() {
            self.last_material = m;
        }
    }

    /// Dernier matériau du Pinceau, s'il existe dans le projet affiché.
    fn known_material(&self, ws: &Workspace) -> Option<String> {
        let p = &ws.doc(self.doc.as_ref()?).ok()?.project;
        self.last_material
            .clone()
            .filter(|m| plancraft_commands::material::exists(p, m))
    }

    /// Refus d'un coup de pinceau qui n'aurait pas d'effet attendu (S24.14) : aucun matériau
    /// choisi (`null`, lui, retire), ou retrait d'une face sans matériau propre.
    fn brush_refusal(&self, params: &serde_json::Map<String, Value>) -> Option<&'static str> {
        use plancraft_commands::material::{effective, holder, Source};
        match params.get("material_id") {
            None => return Some("material-brush-no-material"),
            Some(Value::Null) => {}
            Some(_) => return None,
        }
        let target = &params.get("target")?;
        let id = target["id"].as_str()?.parse::<ProjectId>().ok()?;
        let ws = self.ws();
        let p = &ws.doc(self.doc.as_ref()?).ok()?.project;
        let face = target["face"].as_str();
        match (effective(p, holder(p, id)?, face).1, face) {
            (Source::Face, _) | (Source::Object, None) => None,
            (Source::Construction, _) => Some("material-brush-nothing"),
            _ => Some("material-brush-inherited"),
        }
    }

    /// Paramètres partagés de l'outil `name` : ceux en cours s'il est l'outil actif, sinon ses
    /// valeurs propres.
    fn shared_params(&self, name: &str) -> serde_json::Map<String, Value> {
        let current = self
            .ws()
            .active_tool
            .as_ref()
            .filter(|t| t.tool == name)
            .map(|t| t.params.clone());
        current
            .or_else(|| {
                active_tool::build(&self.registry, name, None)
                    .ok()
                    .map(|t| t.params)
            })
            .unwrap_or_default()
    }

    /// Suit l'outil actif choisi par `tool.set` hors de l'interface : assistant connecté ou
    /// ligne de commande (S14.10/REQ-07). Un outil que l'application ne conduit pas encore à la
    /// souris est montré par la barre de commande, la vue reste en sélection.
    pub fn sync_tool(&mut self) {
        self.sketch_sync();
        let shared = self.ws().active_tool.clone();
        if shared == self.shared_seen {
            // Outil déjà en main quand le plan de toiture s'affiche : lâché (S24.23/REQ-06).
            if self.off_roof(self.tool.name()) && self.roof_plan() {
                let _ = self.set_tool(active_tool::SELECT);
            }
            return;
        }
        self.shared_seen = shared.clone();
        let Some(mut at) = shared else {
            return;
        };
        self.keep_material();
        let known = self.known_material(&self.ws());
        if let Some(m) = known {
            fill_brush(&mut at, m);
        }
        if at.tool != self.tool.name() {
            if self.set_tool(&at.tool).is_err() {
                self.tool = Tool::Select;
            }
        } else if self.off_roof(&at.tool) {
            let _ = self.leave_roof_plan();
        }
        match &mut self.tool {
            Tool::Wall(t) => t.params = at.params.clone(),
            Tool::Apply(t) => t.params = at.params.clone(),
            Tool::Gesture(t) => t.params = at.params.clone(),
            Tool::Annotate(t) => t.set_params(at.params.clone()),
            Tool::Sketch(t) => t.params = at.params.clone(),
            Tool::Select | Tool::Place(_) | Tool::Link(_) => {}
        }
        // `set_tool` a pu retenir l'outil sans ses paramètres : l'état reçu fait foi.
        self.ws().active_tool = Some(at.clone());
        self.shared_seen = Some(at);
    }

    /// Unité d'affichage des longueurs du projet affiché (millimètres sans projet).
    fn length_unit(&self) -> plancraft_model::LengthUnit {
        self.doc
            .as_ref()
            .and_then(|doc| {
                self.ws()
                    .doc(doc)
                    .ok()
                    .map(|d| d.project.display_units.length)
            })
            .unwrap_or(plancraft_model::LengthUnit::Millimeter)
    }

    fn ui_error(&self, code: &str, key: &str, params: Value) -> UiError {
        UiError {
            code: code.to_owned(),
            message: i18n::translate(
                &self.lang,
                key,
                params.as_object().unwrap_or(&Default::default()),
            ),
            path: None,
        }
    }

    /// Barre de commande (S14.10) : outil actif, pastilles de paramètre tirées du schéma de sa
    /// commande, nom de la commande ; `select` quand aucun outil n'est actif.
    pub fn command_bar(&self) -> Option<commandbar::CommandBar> {
        let at = self.ws().active_tool.clone().unwrap_or(ActiveTool {
            tool: self.tool.name().to_owned(),
            command: None,
            ..Default::default()
        });
        let declared = palette::tool(&self.registry, &at.tool);
        let unit = self.length_unit();
        let (fields, hidden) = match at.command.as_deref() {
            Some(c) => match self.registry.input_schema(c) {
                Ok(schema) => commandbar::fields(schema, &at.params, self.mode()),
                Err(_) => (Vec::new(), 0),
            },
            None => (Vec::new(), 0),
        };
        let mut fields = fields;
        // Au clavier, un mur choisi remplace le clic : son côté se règle alors dans la barre.
        let by_selection = self.selected_wall().is_some();
        fields.retain(|f| {
            !commandbar::settled(&at.tool).contains(&f.name.as_str())
                || (by_selection && f.name == "side" && at.tool != "facade")
        });
        fields.extend(self.plumb_fields());
        let lengths: Vec<String> = fields
            .iter()
            .filter(|f| commandbar::is_length(f))
            .map(|f| f.name.clone())
            .collect();
        let display = fields
            .iter()
            .filter(|f| lengths.contains(&f.name))
            .filter_map(|f| {
                let mm = f.value.as_f64()?;
                Some((
                    f.name.clone(),
                    plancraft_commands::view::format_length(mm, unit, &self.lang),
                ))
            })
            .collect();
        let apply = match &self.tool {
            Tool::Apply(t) => Some(!self.needs_point(t.command)),
            Tool::Gesture(_) if by_selection => Some(true),
            Tool::Sketch(t) if t.proposed() => Some(true),
            _ => None,
        };
        let (drawing, typed) = match &self.tool {
            Tool::Wall(t) => (!t.points().is_empty(), t.typed().to_owned()),
            Tool::Gesture(t) => (!t.points().is_empty(), t.typed().to_owned()),
            Tool::Link(t) => (!t.is_empty(), String::new()),
            Tool::Sketch(t) => (t.proposed(), String::new()),
            // Pas de longueur à taper pendant la pose d'une cote ou d'un texte.
            Tool::Annotate(_) => (false, String::new()),
            Tool::Select | Tool::Place(_) | Tool::Apply(_) => (false, String::new()),
        };
        let hint = match &self.tool {
            // S24.5 : un outil à contour rappelle Maj+clic avant le premier point.
            Tool::Gesture(t)
                if t.points().is_empty() && structure::OUTLINE_COMMANDS.contains(&t.command) =>
            {
                Some("structure-hint-shift".to_owned())
            }
            Tool::Gesture(t) if t.points().is_empty() && t.command == structure::EDGE_COMMAND => {
                Some("structure-hint-shift-edge".to_owned())
            }
            Tool::Gesture(t) if selection::is_edit_tool(t.id) => Some(format!(
                "{}-{}",
                t.id.replacen("edit-", "edit-hint-", 1),
                t.points().len()
            )),
            // S24.4 : la barre rappelle les touches F et G des menuiseries.
            Tool::Gesture(t) if openings::is_opening(t.command) => Some(
                if openings::has_leaf(t.command) {
                    "opening-hint-keys"
                } else {
                    "opening-hint-place"
                }
                .to_owned(),
            ),
            Tool::Gesture(t) => Some(t.hint().to_owned()),
            Tool::Link(_) => Some("gesture-hint-elec-link".to_owned()),
            Tool::Annotate(t) => Some(t.hint().to_owned()),
            Tool::Sketch(_) => self.sketch_hint().map(str::to_owned),
            Tool::Apply(t) => self.apply_hint(t.command).map(str::to_owned),
            _ => None,
        };
        let defaults = self.wall_defaults(at.command.as_deref());
        let placeholders = fields
            .iter()
            .filter(|f| f.value.is_null())
            .filter_map(|f| {
                let default = defaults.iter().find(|(n, _)| *n == f.name).map(|(_, v)| *v);
                let text = commandbar::placeholder(f, default, unit, &self.lang)?;
                Some((f.name.clone(), text))
            })
            .collect();
        let help = fields
            .iter()
            .filter(|f| lengths.contains(&f.name))
            .map(|f| {
                let text = commandbar::length_help(&f.description, unit, &self.lang);
                (f.name.clone(), text)
            })
            .collect();
        let posed = self.pose_note.as_ref().filter(|(tool, _)| *tool == at.tool);
        let doubled = self.sketch_note();
        let warned = posed.is_some() || doubled.is_some();
        let note = self.stair_summary().or(posed.map(|(_, text)| text.clone()));
        let note = note.or(doubled);
        let warning = warned || self.stair_check.as_ref().is_some_and(structure::warns);
        Some(commandbar::CommandBar {
            icon: declared.map(|(_, t)| t.icon.clone()),
            trade: declared.map(|(_, t)| t.trade.clone()),
            tool: at.tool,
            command: at.command,
            fields,
            lengths,
            display,
            placeholders,
            help,
            hidden,
            drawing,
            typed,
            finish: self.tool_finishes(),
            length: self.sketch_drawing().map(|(_, text)| text),
            angles: self.sketch_angles(),
            apply,
            hint,
            note,
            warning,
        })
    }

    /// Épaisseur et hauteur (mm) qu'un mur ou une cloison prend si le champ reste vide : préférence
    /// du projet et hauteur d'étage du niveau affiché, comme `wall.create`.
    fn wall_defaults(&self, command: Option<&str>) -> Vec<(&'static str, f64)> {
        if !matches!(command, Some("wall.create" | "partition.create")) {
            return Vec::new();
        }
        let active = self.active_level();
        self.project_of_doc(|p| {
            let level = p.levels.iter().find(|l| Some(l.id) == active);
            let height = level.map(|l| ("height", l.storey_height));
            std::iter::once(("thickness", p.preferences.wall_thickness))
                .chain(height)
                .collect()
        })
        .unwrap_or_default()
    }

    /// Saisie refusée d'un réglage : son nom et ce qui est attendu, en une phrase courte.
    pub(crate) fn refused(
        &self,
        command: &str,
        f: &inspector::Field,
        value: &Value,
        length: bool,
    ) -> Option<UiError> {
        commandbar::refusal(command, f, value, length, self.length_unit(), &self.lang)
            .map(|(key, params)| self.ui_error("invalid_input", key, params))
    }

    /// Change un paramètre de l'outil actif depuis sa pastille (S14.10/REQ-03, REQ-04) : la
    /// valeur saisie est convertie (longueur dans l'unité du projet), puis validée contre le
    /// schéma de la commande par `tool.set`. Refusée, l'ancienne valeur reste et l'erreur est
    /// traduite ; `null` rend la valeur de l'outil.
    pub fn set_tool_param(&mut self, name: &str, value: Value) -> Result<(), UiError> {
        self.sync_tool();
        if self.set_plumb_param(name, &value)? {
            return Ok(());
        }
        let Some(at) = self.ws().active_tool.clone() else {
            return Err(self.ui_error("tool_not_found", "commandbar-no-tool", json!({})));
        };
        let field = self
            .command_bar()
            .and_then(|b| b.fields.into_iter().find(|f| f.name == name));
        let mut params = at.params.clone();
        let value = commandbar::convert(field.as_ref(), value, self.length_unit());
        let typed = value.clone();
        let nested = commandbar::split(name).filter(|_| field.is_some());
        match value {
            value if nested.is_some() => {
                let defaults = palette::tool(&self.registry, &at.tool)
                    .map(|(_, t)| t.defaults.clone())
                    .unwrap_or_default();
                commandbar::set_nested(
                    &mut params,
                    &defaults,
                    nested.expect("champ composé"),
                    value,
                );
            }
            Some(v) => {
                params.insert(name.to_owned(), v);
            }
            None => {
                params.remove(name);
            }
        }
        let command = palette::tool(&self.registry, &at.tool).map_or("", |(name, _)| name);
        let out = self
            .execute("tool.set", json!({ "tool": at.tool, "params": params }))
            .map_err(|e| match (&field, &typed) {
                (Some(f), Some(v)) if e.code == "invalid_input" => self
                    .refused(command, f, v, commandbar::is_length(f))
                    .unwrap_or(e),
                _ => e,
            })?;
        let params = out["params"].as_object().cloned().unwrap_or_default();
        match &mut self.tool {
            Tool::Wall(t) => t.params = params,
            Tool::Apply(t) => t.params = params,
            Tool::Gesture(t) => t.params = params,
            Tool::Annotate(t) => t.set_params(params),
            Tool::Sketch(t) => t.params = params,
            Tool::Select | Tool::Place(_) | Tool::Link(_) => {}
        }
        let seen = self.ws().active_tool.clone();
        self.shared_seen = seen;
        self.keep_material();
        self.refresh_roof_preview();
        if matches!(&self.tool, Tool::Sketch(t) if t.proposed()) {
            self.sketch_recognize()?;
        }
        Ok(())
    }

    /// La commande attend un point cliqué (`center` ou `point` obligatoire).
    fn needs_point(&self, command: &str) -> bool {
        self.registry
            .input_schema(command)
            .ok()
            .and_then(|s| s["required"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .any(|r| r == "center" || r == "point")
    }

    /// L'outil agit sur la sélection : un clic la remplace, Maj+clic y ajoute un objet.
    pub(crate) fn applies_to_selection(&self) -> bool {
        matches!(&self.tool, Tool::Apply(t)
            if t.command != renovation::DEMOLISH && !self.needs_point(t.command))
    }

    /// Indication d'un outil qui agit sur la sélection : un objet à cliquer, ou plusieurs.
    fn apply_hint(&self, command: &str) -> Option<&'static str> {
        let schema = self.registry.input_schema(command).ok()?;
        let required = schema["required"].as_array()?;
        let asks = |suffix: &str| {
            required
                .iter()
                .filter_map(Value::as_str)
                .any(|n| n.ends_with(suffix) && !matches!(n, "level_id" | "view_id"))
        };
        if command == renovation::DEMOLISH {
            return None;
        }
        if asks("_ids") {
            return Some("gesture-hint-apply-many");
        }
        asks("_id").then_some("gesture-hint-apply")
    }

    /// Mur choisi avant un outil qui lit d'ordinaire le mur et son côté dans le clic : au clavier,
    /// Appliquer le prend.
    fn selected_wall(&self) -> Option<ProjectId> {
        let Tool::Gesture(t) = &self.tool else {
            return None;
        };
        if !t.reads_side() {
            return None;
        }
        let ws = self.ws();
        let d = ws.doc(self.doc.as_deref()?).ok()?;
        d.selection.iter().copied().find(|id| {
            let walls = d.project.levels.iter().flat_map(|l| &l.walls);
            walls.into_iter().any(|w| w.id == *id)
        })
    }

    /// Exécute l'outil actif sans point (touche Entrée ou bouton Appliquer de la barre), ou finit
    /// le tracé commencé (bouton Terminer).
    pub fn apply_tool(&mut self) -> Result<(), UiError> {
        self.sync_tool();
        if self.tool_finishes() {
            return self.finish_tool();
        }
        if matches!(self.tool, Tool::Sketch(_)) {
            return self.sketch_accept();
        }
        if let (Tool::Gesture(t), Some(wall)) = (&self.tool, self.selected_wall()) {
            let (id, command, mut params) = (t.id, t.command, t.params.clone());
            params.insert("wall_id".into(), json!(wall));
            return self.run_gesture_call(id, command, params, Some(wall));
        }
        let Tool::Apply(t) = &self.tool else {
            return Err(self.ui_error("tool_not_found", "commandbar-no-tool", json!({})));
        };
        let t = t.clone();
        if t.command == renovation::DEMOLISH {
            let ids: Vec<ProjectId> = self
                .selection()
                .map(|s| s.selection.iter().map(|o| o.id).collect())
                .unwrap_or_default();
            return self.demolish(&ids);
        }
        self.run_apply(&t, None, None)
    }

    /// Outil Démolir (S24.19/REQ-01 à REQ-03) : `phase.demolish` sur les éléments existants
    /// de `ids`, en une opération ; un élément neuf visé seul est refusé sans rien changer.
    pub fn demolish(&mut self, ids: &[ProjectId]) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        if ids.is_empty() {
            return Err(self.ui_error(
                "selection_required",
                "renovation-demolish-nothing",
                json!({}),
            ));
        }
        let targets = self
            .project_of_doc(|p| {
                let ids = renovation::phased(p, ids);
                renovation::demolishable(p, &ids)
            })
            .unwrap_or_else(|| Ok(Vec::new()));
        match targets {
            // Pièce, cote ou repère visé : rien à démolir.
            Ok(ids) if ids.is_empty() => Err(self.ui_error(
                "selection_required",
                "renovation-demolish-nothing",
                json!({}),
            )),
            Ok(ids) => self
                .execute(
                    renovation::DEMOLISH,
                    json!({ "doc": doc, "object_ids": ids }),
                )
                .map(|_| ()),
            Err(renovation::Refused::Demolished) => Err(self.ui_error(
                "phase_not_applicable",
                "renovation-demolish-done",
                json!({}),
            )),
            Err(renovation::Refused::New(id)) => Err(self.ui_error(
                "phase_not_applicable",
                "renovation-demolish-new",
                json!({ "object_id": id.to_string() }),
            )),
        }
    }

    /// Le mur `wall` est-il en face du point où l'outil Désordre pose son repère ?
    fn beside_wall(&self, wall: ProjectId, params: &serde_json::Map<String, Value>) -> bool {
        let at = params
            .get("position")
            .and_then(|v| serde_json::from_value::<[f64; 2]>(v.clone()).ok());
        let (Some(at), Some(level)) = (at, self.active_level()) else {
            return false;
        };
        self.project_of_doc(|p| plancraft_commands::defect::beside(p, level, wall, at))
            .unwrap_or(false)
    }

    /// Élément existant sous le pixel, montré dans le style « à démolir » avant le clic.
    fn aim_demolition(&mut self, px: [f64; 2]) {
        let Some(id) = self.pick(px) else {
            self.demolition = None;
            return;
        };
        let rgba = self
            .project_of_doc(|p| renovation::aimed_color(p, id))
            .flatten();
        self.demolition = rgba
            .zip(self.frame.as_ref())
            .map(|(rgba, f)| selection::Overlaid {
                strokes: f.outlines(&[id]),
                width: 4.0,
                rgba,
            });
    }

    /// Curseur hachuré, tant que l'outil Démolir est actif, dans la couleur « à démolir » du code
    /// graphique.
    pub fn demolish_cursor(&self, px_per_mm: f64) -> Option<selection::Overlaid> {
        if !matches!(&self.tool, Tool::Apply(t) if t.command == renovation::DEMOLISH) {
            return None;
        }
        let rgba = self.project_of_doc(|p| {
            plancraft_commands::phase::code(p)[&plancraft_model::PhaseState::Demolished].rgba()
        })?;
        Some(selection::Overlaid {
            strokes: renovation::hatched_cursor(self.cursor?, px_per_mm),
            width: 1.5,
            rgba,
        })
    }

    /// Tracé de l'élément que l'outil Démolir prendrait au prochain clic.
    pub fn aimed_demolition(&self) -> Option<&selection::Overlaid> {
        self.demolition.as_ref()
    }

    /// Menu contextuel Marquer comme existant ou comme neuf (S24.19/REQ-06) : `phase.set` sur
    /// la sélection.
    pub fn mark_phase(&mut self, created: &str) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        if renovation::parse_phase(created).is_none() {
            return Err(self.ui_error("invalid_input", "renovation-phase-invalid", json!({})));
        }
        let ids: Vec<ProjectId> = self
            .selection()
            .map(|s| s.selection.iter().map(|o| o.id).collect())
            .unwrap_or_default();
        let ids = self
            .project_of_doc(|p| renovation::phased(p, &ids))
            .unwrap_or_default();
        if ids.is_empty() {
            return Err(self.ui_error("selection_required", "renovation-mark-nothing", json!({})));
        }
        self.execute(
            "phase.set",
            json!({ "doc": doc, "object_ids": ids, "created": created }),
        )
        .map(|_| ())
    }

    /// Entrée de la commande de l'outil : paramètres, puis contexte tiré du schéma.
    fn apply_input(
        &mut self,
        t: &ApplyTool,
        at: Option<[f64; 2]>,
        hit: Option<ProjectId>,
    ) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        let schema = self
            .registry
            .input_schema(t.command)
            .map_err(|e| self.error(&e))?
            .clone();
        let required: Vec<String> = schema["required"]
            .as_array()
            .map(|r| {
                r.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let selection = self.selection().map(|s| s.selection).unwrap_or_default();
        let hit_category = hit.and_then(|id| {
            let ws = self.ws();
            let d = ws.doc(&doc).ok()?;
            plancraft_commands::describe::find_object(&d.project, id).map(|o| o.category)
        });
        let mut input = t.params.clone();
        input.insert("doc".into(), json!(doc));
        // Vue des annotations (S24.10/REQ-13) : plan, coupe ou élévation affichée.
        if required.iter().any(|r| r == "view_id") && !input.contains_key("view_id") {
            input.insert("view_id".into(), json!(self.annotation_view));
        }
        if schema["properties"].get("level_id").is_some() && !input.contains_key("level_id") {
            if let Some(level) = self.active_level() {
                input.insert("level_id".into(), json!(level));
            }
        }
        energy_ui::on_level(t.command, &mut input, self.active_level());
        for name in &required {
            if input.contains_key(name) {
                continue;
            }
            let value = if let Some(cat) = name.strip_suffix("_ids") {
                let ids: Vec<ProjectId> = selection
                    .iter()
                    .filter(|o| o.category == cat)
                    .map(|o| o.id)
                    .collect();
                (!ids.is_empty()).then(|| json!(ids))
            } else if let Some(cat) = name.strip_suffix("_id") {
                // L'objet cliqué déjà rempli par le geste (`to_wall_id`) ne sert pas deux fois.
                let taken = |id: &ProjectId| input.values().any(|v| *v == json!(id));
                hit.filter(|id| hit_category == Some(cat) && !taken(id))
                    .or_else(|| {
                        selection
                            .iter()
                            .find(|o| o.category == cat && !taken(&o.id))
                            .map(|o| o.id)
                    })
                    .map(|id| json!(id))
            } else if name == "center" || name == "point" {
                at.map(|p| json!(p))
            } else {
                None
            };
            match value {
                Some(v) => {
                    input.insert(name.clone(), v);
                }
                None if name == "center" || name == "point" => {
                    return Err(self.ui_error(
                        "point_required",
                        "commandbar-needs-point",
                        json!({}),
                    ));
                }
                None => {
                    let id = name.strip_suffix("_ids").or(name.strip_suffix("_id"));
                    return Err(match id {
                        Some(cat) => self.ui_error(
                            "selection_required",
                            "commandbar-needs-object",
                            json!({ "object": commandbar::object_name(cat, &self.lang) }),
                        ),
                        None => {
                            let about = schema["properties"][name]["description"].as_str();
                            let field = commandbar::field_name(
                                t.command,
                                name,
                                about.unwrap_or(name),
                                &self.lang,
                            );
                            self.ui_error(
                                "invalid_input",
                                "commandbar-needs-field",
                                json!({ "field": field }),
                            )
                        }
                    });
                }
            }
        }
        Ok(Value::Object(input))
    }

    /// Exécute l'outil ; sans point à poser, l'objet créé est sélectionné et l'outil rendu.
    fn run_apply(
        &mut self,
        t: &ApplyTool,
        at: Option<[f64; 2]>,
        hit: Option<ProjectId>,
    ) -> Result<(), UiError> {
        let input = self.apply_input(t, at, hit)?;
        let out = self.pose(t.id, t.command, input)?;
        if at.is_none() {
            let created = out.as_object().and_then(|o| {
                o.iter()
                    .find(|(k, v)| k.ends_with("_id") && v.is_string())
                    .map(|(_, v)| v.clone())
            });
            if let (Some(id), Ok(doc)) = (created, self.doc_or_err()) {
                let _ = self.execute(
                    "selection.set",
                    json!({ "doc": doc, "object_ids": [id], "mode": "replace" }),
                );
            }
            self.select_tool();
        }
        Ok(())
    }

    /// Longueur tapée dans la barre pendant un tracé (S14.10/REQ-05) : lue dans l'unité du
    /// projet, appliquée au segment en cours dans la direction du curseur.
    pub fn type_length(&mut self, text: &str) -> Result<(), UiError> {
        if matches!(self.tool, Tool::Sketch(_)) {
            return self.sketch_length(text);
        }
        if let Tool::Gesture(t) = &self.tool {
            if t.points().is_empty() && t.takes_value() {
                // S24.8/REQ-04 : valeur retenue pour le prochain clic, sans le provoquer.
                if plancraft_render::tools::parse_length(text, t.unit).is_none() {
                    return Err(self.ui_error(
                        "invalid_length",
                        "commandbar-invalid-length",
                        json!({ "text": text }),
                    ));
                }
                for _ in 0..t.typed().chars().count() {
                    self.gesture_input(gesture::Input::Backspace, None)?;
                }
                for c in text.chars() {
                    self.gesture_input(gesture::Input::Char(c), None)?;
                }
                return Ok(());
            }
            if t.points().is_empty() {
                return Err(self.ui_error("no_segment", "commandbar-no-segment", json!({})));
            }
            if plancraft_render::tools::parse_length(text, t.unit).is_none() {
                return Err(self.ui_error(
                    "invalid_length",
                    "commandbar-invalid-length",
                    json!({ "text": text }),
                ));
            }
            for _ in 0..t.typed().chars().count() {
                self.gesture_input(gesture::Input::Backspace, None)?;
            }
            for c in text.chars() {
                self.gesture_input(gesture::Input::Char(c), None)?;
            }
            return self.gesture_input(gesture::Input::Enter, None);
        }
        let Tool::Wall(t) = &self.tool else {
            return Err(self.ui_error("no_segment", "commandbar-no-segment", json!({})));
        };
        if t.points().is_empty() {
            return Err(self.ui_error("no_segment", "commandbar-no-segment", json!({})));
        }
        if plancraft_render::tools::parse_length(text, t.unit).is_none() {
            return Err(self.ui_error(
                "invalid_length",
                "commandbar-invalid-length",
                json!({ "text": text }),
            ));
        }
        for _ in 0..t.typed().chars().count() {
            self.tool_event(ToolEvent::Backspace)?;
        }
        for c in text.chars() {
            self.tool_event(ToolEvent::Char(c))?;
        }
        self.tool_event(ToolEvent::Enter)
    }

    /// Accrochage et fermeture à quelques pixels de l'échelle courante.
    fn tune(&self, t: &mut WallTool) {
        let k = self.view().map(|v| v.px_per_mm()).unwrap_or(1.0);
        t.snap_tolerance = SNAP_PX / k;
        t.close_tolerance = SNAP_PX / k;
        let targets = self.snap_targets(t.level_id);
        let ws = self.ws();
        if let Ok(d) = ws.doc(&t.doc) {
            t.snap_targets = targets;
            // S24.18 : réglages d'accrochage du projet et repères du niveau.
            t.snap_settings = Some(d.project.snap.clone());
            t.guides = level_guides(&d.project, t.level_id);
        }
        t.suspended = self.snap_suspended;
    }

    fn restart_tool(&mut self) {
        if matches!(self.tool, Tool::Wall(_) | Tool::Sketch(_)) {
            let _ = self.set_tool(self.tool.name());
        }
    }

    /// Saisit la poignée `handle` au pixel `px` (S24.1/REQ-19) : le pointeur la glisse, un
    /// clic ou Entrée la relâche, Échap l'abandonne.
    pub fn begin_handle(&mut self, handle: handles::Handle, px: [f64; 2]) -> Result<(), UiError> {
        if handle.kind == handles::HandleKind::Toggle {
            // Bascule (S24.4/REQ-10) : un clic, un appel.
            let (command, input) =
                handles::Drag::begin(handle, [0.0, 0.0], self.length_unit()).release();
            return self.execute(&command, input).map(|_| ());
        }
        let world = self
            .to_world(px)
            .ok_or_else(|| self.ui_error("no_view", "app-no-project", json!({})))?;
        self.drag = Some(handles::Drag::begin(handle, world, self.length_unit()));
        Ok(())
    }

    /// Poignées de la sélection : celles de l'ouverture choisie seule (S24.4/REQ-08), sinon
    /// celles de l'ensemble (S24.17 : déplacer, tourner, étirer un mur). Aucune si un des objets
    /// est à un autre niveau que celui du plan : elles déplaceraient ce qui ne se voit pas.
    pub fn selection_handles(&self) -> Vec<handles::Handle> {
        if self.selected_elsewhere() {
            return Vec::new();
        }
        let group = self.edit_handles();
        if !group.is_empty() {
            return group;
        }
        let ids = self.selected_ids();
        let (Some(doc), [id]) = (self.doc.clone(), ids.as_slice()) else {
            return Vec::new();
        };
        let input = json!({ "doc": doc, "opening_id": id });
        let out = self
            .registry
            .execute("opening.handles", input, &mut self.ws());
        out.ok()
            .and_then(|o| {
                serde_json::from_value::<Vec<handles::Handle>>(o.output["handles"].clone()).ok()
            })
            .unwrap_or_default()
    }

    /// Un objet choisi est à un autre niveau que celui du plan (S24.22, arbre par pièce). Le plan
    /// de toiture montre les toits de tous les niveaux (S24.23).
    fn selected_elsewhere(&self) -> bool {
        let (ids, shown) = (self.selected_ids(), self.active_level());
        let roofs = self.roof_plan();
        !ids.is_empty()
            && self
                .project_of_doc(|p| {
                    let roof = |id| p.levels.iter().any(|l| l.roofs.iter().any(|r| r.id == id));
                    visibility::objects(p).iter().any(|(id, level, _)| {
                        ids.contains(id)
                            && level.is_some()
                            && *level != shown
                            && !(roofs && roof(*id))
                    })
                })
                .unwrap_or(false)
    }

    /// Bascule la grille (`grid`) ou l'accrochage d'angle, par `snap.set` (annulable).
    fn toggle_snap(&mut self, grid: bool) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        let current = self.execute("snap.get", json!({ "doc": doc }))?;
        let input = if grid {
            let on = !current["grid_visible"].as_bool().unwrap_or(false);
            json!({ "doc": doc, "grid_visible": on, "modes": { "grid": on } })
        } else {
            let on = !current["modes"]["angle"].as_bool().unwrap_or(true);
            json!({ "doc": doc, "modes": { "angle": on } })
        };
        self.execute("snap.set", input)?;
        let settings = {
            let ws = self.ws();
            ws.doc(&doc).ok().map(|d| d.project.snap.clone())
        };
        match &mut self.tool {
            Tool::Gesture(t) => t.snap_settings = settings,
            Tool::Wall(t) => t.snap_settings = settings,
            _ => {}
        }
        Ok(())
    }

    /// Alt enfoncé (`true`) ou relâché : suspend les accrochages du geste (S24.18/REQ-07).
    pub fn set_snap_suspended(&mut self, on: bool) {
        self.snap_suspended = on;
        match &mut self.tool {
            Tool::Gesture(t) => t.suspended = on,
            Tool::Wall(t) => t.suspended = on,
            _ => {}
        }
    }

    /// Mode d'accroche du curseur du geste en cours (S24.18/REQ-04).
    pub fn snapped(&self) -> Option<(plancraft_render::snap::SnapKind, [f64; 2])> {
        match &self.tool {
            Tool::Gesture(t) => t.snapped().map(|k| (k, t.cursor())),
            Tool::Wall(t) => t.snapped(),
            _ => None,
        }
    }

    /// Poignée en cours de glissement.
    pub fn dragging(&self) -> Option<&handles::Drag> {
        self.drag.as_ref()
    }

    /// Relâche la poignée : un seul appel de sa commande, avec la valeur du champ déclaré.
    pub fn end_handle(&mut self) -> Result<Value, UiError> {
        let Some(drag) = self.drag.take() else {
            return Err(self.ui_error("no_handle", "app-no-project", json!({})));
        };
        self.ghost.clear();
        if drag.is_idle() {
            // Poignée relâchée sans rien changer (S24.17) : pas d'opération.
            return Ok(Value::Null);
        }
        let (command, input) = drag.release();
        let out = self.execute(&command, input)?;
        // Valeur hors des bornes (S15.5/REQ-11) : la borne est gardée, l'erreur est signalée.
        match drag.range_error() {
            Some(code) => Err(self.error(&CommandError::new(code))),
            None => Ok(out),
        }
    }

    /// Pointeur dans la vue : sélection par clic, ou point de l'outil en cours (REQ-04).
    pub fn pointer(&mut self, event: Pointer) -> Result<(), UiError> {
        self.hide_keyboard_cursor();
        self.pointer_at(event)
    }

    /// Évènement de pointage, de la souris ou du repère clavier (S14.14).
    pub(crate) fn pointer_at(&mut self, event: Pointer) -> Result<(), UiError> {
        // Outil choisi par `tool.set` (panneau Matériaux, assistant) : il conduit ce clic.
        self.sync_tool();
        let px = match event {
            Pointer::Move(p) | Pointer::Click(p) => p,
        };
        // Moitié qui ne montre pas le plan (S24.3).
        if self.drag.is_none() && self.pointer_elsewhere(px, matches!(event, Pointer::Click(_)))? {
            return Ok(());
        }
        let Some(world) = self.to_world(px) else {
            return Ok(());
        };
        self.cursor = Some(world);
        if matches!(event, Pointer::Click(_)) {
            // Clic hors du champ : l'édition en place est abandonnée.
            self.editing = None;
        }
        if matches!(event, Pointer::Move(_)) && self.drag_marquee(px, world) {
            return Ok(());
        }
        let world = self.drag_point(world);
        if let Some(drag) = &mut self.drag {
            return match event {
                Pointer::Move(_) => {
                    drag.move_to(world);
                    Ok(())
                }
                Pointer::Click(_) => {
                    drag.move_to(world);
                    self.end_handle().map(|_| ())
                }
            };
        }
        let keyboard = self.keyboard_cursor.is_some();
        match &mut self.tool {
            Tool::Wall(t) => t.free_angle = keyboard,
            Tool::Gesture(t) => t.free_angle = keyboard,
            _ => {}
        }
        if self.shift && matches!(event, Pointer::Click(_)) && self.outline_click(world)? {
            return Ok(());
        }
        if matches!(event, Pointer::Click(_)) && self.opening_command().is_some() {
            self.update_opening_preview(Some(px), world);
            return self.place_opening();
        }
        if matches!(event, Pointer::Click(_)) && self.roof_command().is_some() {
            self.track_roof(world);
            return self.place_on_roof();
        }
        match (&mut self.tool, event) {
            (Tool::Select, Pointer::Click(_)) => {
                let hit = self.pick_unlocked(px);
                let doc = self.doc_or_err()?;
                // Texte ou repère d'annotation : rien à sélectionner, le double-clic l'édite
                // (S24.10/REQ-12).
                let hit = hit.filter(|id| {
                    let ws = self.ws();
                    ws.doc(&doc).is_ok_and(|d| {
                        plancraft_commands::describe::find_object(&d.project, *id).is_some()
                    })
                });
                let ids: Vec<ProjectId> = hit.into_iter().collect();
                self.execute(
                    "selection.set",
                    json!({ "doc": doc, "object_ids": ids, "mode": "replace" }),
                )?;
            }
            (Tool::Apply(t), Pointer::Move(_)) if t.command == renovation::DEMOLISH => {
                self.aim_demolition(px);
            }
            (Tool::Select | Tool::Apply(_), Pointer::Move(_)) => {}
            (Tool::Apply(t), Pointer::Click(_)) if t.command == renovation::DEMOLISH => {
                // Démolir : un clic sur un élément le démolit (S24.19/REQ-01).
                self.demolition = None;
                match self.pick(px) {
                    Some(id) => self.demolish(&[id])?,
                    None => {
                        let doc = self.doc_or_err()?;
                        self.execute("selection.set", json!({ "doc": doc, "object_ids": [] }))?;
                    }
                }
            }
            (Tool::Apply(t), Pointer::Click(_)) => {
                let t = t.clone();
                if self.needs_point(t.command) {
                    let hit = self.pick(px);
                    self.run_apply(&t, Some(world), hit)?;
                } else {
                    // Sans point à poser, un clic sélectionne ce sur quoi l'outil agira.
                    let hit = self.pick(px);
                    let doc = self.doc_or_err()?;
                    let ids: Vec<ProjectId> = hit.into_iter().collect();
                    self.execute(
                        "selection.set",
                        json!({ "doc": doc, "object_ids": ids, "mode": "replace" }),
                    )?;
                }
            }
            (Tool::Wall(_), _) => {
                let ev = match event {
                    Pointer::Move(_) => ToolEvent::Move(world),
                    Pointer::Click(_) => ToolEvent::Click(world),
                };
                self.tool_event(ev)?;
            }
            (Tool::Gesture(_), Pointer::Move(_)) => {
                let world = self.plumb_snap(world);
                self.gesture_input(gesture::Input::Move(world), None)?;
                self.update_stair_check();
                if self.opening_command().is_some() {
                    self.update_opening_preview(Some(px), world);
                }
                if self.roof_command().is_some() {
                    self.track_roof(world);
                }
            }
            (Tool::Gesture(t), Pointer::Click(_))
                if t.command == "stair.create" && !t.params.contains_key("to_level_id") =>
            {
                // S24.5/REQ-14 : pas de niveau au-dessus, pas d'escalier.
                return Err(self.ui_error(
                    "structure_no_upper_level",
                    "structure-no-upper-level",
                    json!({}),
                ));
            }
            (Tool::Gesture(t), Pointer::Click(_)) => {
                let host = t.host;
                let world = self.plumb_snap(world);
                let hit = self.pick(px);
                let host_hit = match host {
                    Some(h) => self.host_hit(px, world, h),
                    None => None,
                };
                self.gesture_input(gesture::Input::Click(world, host_hit), hit)?;
            }
            (Tool::Link(_), Pointer::Move(_)) => {}
            (Tool::Sketch(_), Pointer::Move(_)) => self.sketch_move(world),
            // Un trait se tire : un clic sans geste (repère clavier) ne trace rien.
            (Tool::Sketch(_), Pointer::Click(_)) => {}
            (Tool::Link(_), Pointer::Click(_)) => {
                if let Some(id) = self.pick(px) {
                    let doc = self.doc_or_err()?;
                    let device = self
                        .ws()
                        .doc(&doc)
                        .is_ok_and(|d| elec_ui::is_device(&d.project, id));
                    if device {
                        if let Tool::Link(t) = &mut self.tool {
                            t.click(id);
                        }
                    }
                }
            }
            (Tool::Annotate(_), _) => {
                self.annotate_plan(px, world, matches!(event, Pointer::Click(_)))?;
            }
            (Tool::Place(t), Pointer::Move(_)) => t.cursor = Some(world),
            (Tool::Place(t), Pointer::Click(_)) => {
                let t = t.clone();
                self.place(&t, world)?;
            }
        }
        Ok(())
    }

    /// Pose l'objet de l'outil au point `world`, le sélectionne et revient à la sélection.
    fn place(&mut self, t: &PlaceTool, world: [f64; 2]) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        let level = self.active_level().ok_or_else(|| UiError {
            code: "level_not_found".into(),
            message: i18n::translate(&self.lang, "app-no-level", &Default::default()),
            path: None,
        })?;
        if let Some(block_id) = t.block_id {
            let out = self.pose(
                &format!("block:{block_id}"),
                "block.place",
                json!({ "doc": doc, "block_id": block_id, "level_id": level, "point": world,
                        "rotation_deg": t.rotation_deg }),
            )?;
            self.execute(
                "selection.set",
                json!({ "doc": doc, "object_ids": out["object_ids"], "mode": "replace" }),
            )?;
            self.select_tool();
            return Ok(());
        }
        let mut input = json!({
            "doc": doc,
            "level_id": level,
            "item_id": t.item_id,
            "point": world,
            "rotation_deg": t.rotation_deg,
        });
        self.apply_defaults("library.place", &mut input);
        let out = self.pose(&format!("place:{}", t.item_id), "library.place", input)?;
        self.execute(
            "selection.set",
            json!({ "doc": doc, "object_ids": [out["object_id"]], "mode": "replace" }),
        )?;
        self.select_tool();
        Ok(())
    }

    /// Objets de bibliothèque sélectionnés (les autres objets sélectionnés sont ignorés).
    fn selected_objects(&self) -> Vec<ProjectId> {
        let Some(doc) = &self.doc else {
            return Vec::new();
        };
        let ws = self.ws();
        let Ok(d) = ws.doc(doc) else {
            return Vec::new();
        };
        d.selection
            .iter()
            .copied()
            .filter(|id| {
                d.project
                    .levels
                    .iter()
                    .any(|l| l.objects.iter().any(|o| o.id == *id))
            })
            .collect()
    }

    /// Manipulation au clavier des objets sélectionnés (S14.4/REQ-07) : `r` les tourne d'un quart de tour, les flèches les déplacent de
    /// [`NUDGE_MM`]. Rend faux si la touche ne les concerne pas.
    fn object_key(&mut self, key: &str) -> Result<bool, UiError> {
        let ids = self.selected_objects();
        if ids.is_empty() {
            return Ok(false);
        }
        let doc = self.doc_or_err()?;
        let (dx, dy) = match key {
            "r" | "R" => {
                let angle = if key == "r" {
                    ROTATE_STEP_DEG
                } else {
                    -ROTATE_STEP_DEG
                };
                self.execute(
                    "object.rotate",
                    json!({ "doc": doc, "object_ids": ids, "angle_deg": angle }),
                )?;
                return Ok(true);
            }
            "ArrowLeft" => (-NUDGE_MM, 0.0),
            "ArrowRight" => (NUDGE_MM, 0.0),
            "ArrowUp" => (0.0, NUDGE_MM),
            "ArrowDown" => (0.0, -NUDGE_MM),
            _ => return Ok(false),
        };
        self.execute(
            "object.move",
            json!({ "doc": doc, "object_ids": ids, "dx": dx, "dy": dy }),
        )?;
        Ok(true)
    }

    /// Catalogue de la bibliothèque dans la langue de l'interface (panneau Bibliothèque) :
    /// objets de la catégorie `category`, ou ceux qui répondent à `query` s'il n'est pas vide.
    /// Vignette en volume d'un objet de la bibliothèque (S14.21) : PNG base64 de `size_px`
    /// pixels, par `library.thumbnail` (lecture, gardée en cache par le cœur).
    pub fn thumbnail(&mut self, item_id: &str, size_px: u32) -> Result<Value, UiError> {
        self.execute(
            "library.thumbnail",
            json!({ "item_id": item_id, "size_px": size_px }),
        )
    }

    pub fn library(
        &mut self,
        query: Option<&str>,
        category: Option<&str>,
    ) -> Result<Value, UiError> {
        let lang = self.lang.clone();
        match query.map(str::trim).filter(|q| !q.is_empty()) {
            Some(q) => {
                let mut out =
                    self.execute("library.search", json!({ "query": q, "language": lang }))?;
                let all = self.execute("library.list", json!({ "language": lang }))?;
                out["categories"] = all["categories"].clone();
                Ok(out)
            }
            None => {
                let mut input = json!({ "language": lang });
                if let Some(c) = category {
                    input["category"] = json!(c);
                }
                self.execute("library.list", input)
            }
        }
    }

    /// Blocs de la bibliothèque de l'utilisateur (S14.5) : panneau Bibliothèque > Mes blocs.
    pub fn blocks(&mut self) -> Result<Value, UiError> {
        self.execute("block.list", json!({}))
    }

    /// Enregistre la sélection comme bloc (S14.5) ; point d'insertion : centre des éléments.
    pub fn save_block(&mut self, name: &str) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        let sel = self.selection()?;
        let points: Vec<[f64; 2]> = {
            let ws = self.ws();
            let p = &ws.doc(&doc).map_err(|e| self.error(&e))?.project;
            sel.object_ids
                .iter()
                .filter_map(|id| {
                    p.levels.iter().find_map(|l| {
                        l.objects
                            .iter()
                            .find(|o| o.id == *id)
                            .map(|o| o.point)
                            .or_else(|| {
                                l.electrical_devices
                                    .iter()
                                    .find(|e| e.id == *id)
                                    .map(|e| e.point)
                            })
                            .or_else(|| l.cabinets.iter().find(|c| c.id == *id).map(|c| c.point))
                    })
                })
                .collect()
        };
        let n = points.len().max(1) as f64;
        let center = points
            .iter()
            .fold([0.0, 0.0], |a, p| [a[0] + p[0] / n, a[1] + p[1] / n]);
        self.execute(
            "block.save",
            json!({ "doc": doc, "object_ids": sel.object_ids, "name": name,
                    "insertion_point": center }),
        )
    }

    /// Touche pour l'outil en cours : `Enter`, `Escape`, `Backspace` ou un caractère (longueur
    /// tapée). Échap avec l'outil Sélection vide la sélection.
    pub fn key(&mut self, key: &str) -> Result<(), UiError> {
        // F9 : grille (affichée et accrochée) ; F10 : angles contraints (S24.18).
        if matches!(key, "F9" | "F10") {
            return self.toggle_snap(key == "F9");
        }
        if self.editing.is_some() {
            if key == "Escape" {
                self.editing = None;
            }
            return Ok(());
        }
        // Raccourci à plusieurs touches (S25.3) : seul un outil peut l'avoir pris.
        if keyboard::is_combo(key) {
            return self.tool_shortcut(key).map(|_| ());
        }
        if self.sheet_key(key) || self.walk_key(key)? {
            return Ok(());
        }
        if self.keyboard_key(key)? {
            return Ok(());
        }
        // Maj ne change que le pas du repère clavier (S14.14).
        let key = key.strip_prefix(keyboard::FINE).unwrap_or(key);
        if let Some(drag) = &mut self.drag {
            match key {
                "Enter" => return self.end_handle().map(|_| ()),
                "Escape" => {
                    self.drag = None;
                    self.ghost.clear();
                }
                "Backspace" => drag.key(None),
                k => {
                    if let (Some(c), 1) = (k.chars().next(), k.chars().count()) {
                        drag.key(Some(c));
                    }
                }
            }
            return Ok(());
        }
        if self.tool_shortcut(key)? {
            return Ok(());
        }
        if let Tool::Place(t) = &mut self.tool {
            match key {
                "Escape" => self.select_tool(),
                "r" => t.rotation_deg = (t.rotation_deg + ROTATE_STEP_DEG) % 360.0,
                "R" => t.rotation_deg = (t.rotation_deg + 360.0 - ROTATE_STEP_DEG) % 360.0,
                _ => {}
            }
            return Ok(());
        }
        if let Tool::Apply(_) = &self.tool {
            return match key {
                "Enter" => self.apply_tool(),
                "Escape" => {
                    self.select_tool();
                    Ok(())
                }
                _ => Ok(()),
            };
        }
        if let Tool::Link(t) = &mut self.tool {
            match key {
                "Enter" => return self.link_finish(),
                "Escape" if t.is_empty() => self.select_tool(),
                "Escape" => *t = elec_ui::LinkTool::default(),
                "Backspace" => t.back(),
                _ => {}
            }
            return Ok(());
        }
        if key == "Enter" && self.selected_wall().is_some() {
            return self.apply_tool();
        }
        if let Tool::Gesture(t) = &mut self.tool {
            // S24.9/REQ-03 : R tourne le sanitaire posé.
            if t.command == plumb_ui::FIXTURE && matches!(key, "r" | "R") {
                let step = if key == "r" {
                    plumb_ui::ROTATE_STEP_DEG
                } else {
                    360.0 - plumb_ui::ROTATE_STEP_DEG
                };
                t.rotation_deg = (t.rotation_deg + step) % 360.0;
                return Ok(());
            }
        }
        if matches!(self.tool, Tool::Sketch(_)) {
            return self.sketch_key(key);
        }
        if let Tool::Annotate(t) = &self.tool {
            if key == "Escape" && t.points().is_empty() && t.asking().is_none() {
                self.select_tool();
                return Ok(());
            }
            return match key {
                "Tab" => self.next_orientation(),
                "Escape" => self.annotate_input(annotate::Input::Escape),
                _ => Ok(()),
            };
        }
        if self.opening_key(key)? {
            return Ok(());
        }
        if let Tool::Gesture(t) = &self.tool {
            if key == "Escape" && t.points().is_empty() && t.typed().is_empty() {
                self.select_tool();
                return Ok(());
            }
            let input = match key {
                "Enter" => gesture::Input::Enter,
                "Escape" => gesture::Input::Escape,
                "Backspace" => gesture::Input::Backspace,
                k => match (k.chars().next(), k.chars().count()) {
                    (Some(c), 1) => gesture::Input::Char(c),
                    _ => return Ok(()),
                },
            };
            return self.gesture_input(input, None);
        }
        if key == "Escape" && self.marquee.is_some() {
            self.cancel_press();
            return Ok(());
        }
        if matches!(self.tool, Tool::Select)
            && (self.selection_key(key)? || self.object_key(key)?)
        {
            return Ok(());
        }
        let ev = match key {
            "Enter" => ToolEvent::Enter,
            "Escape" => ToolEvent::Escape,
            "Backspace" => ToolEvent::Backspace,
            k => match (k.chars().next(), k.chars().count()) {
                (Some(c), 1) => ToolEvent::Char(c),
                _ => return Ok(()),
            },
        };
        match &self.tool {
            Tool::Select if ev == ToolEvent::Escape => {
                let doc = self.doc_or_err()?;
                self.execute("selection.set", json!({ "doc": doc, "object_ids": [] }))?;
                Ok(())
            }
            Tool::Select
            | Tool::Place(_)
            | Tool::Apply(_)
            | Tool::Gesture(_)
            | Tool::Annotate(_)
            | Tool::Sketch(_)
            | Tool::Link(_) => Ok(()),
            Tool::Wall(_) => self.tool_event(ev),
        }
    }

    fn tool_event(&mut self, ev: ToolEvent) -> Result<(), UiError> {
        let Tool::Wall(t) = &mut self.tool else {
            return Ok(());
        };
        let call = t.handle(ev);
        if let Some(mut call) = call {
            self.apply_defaults(call.command, &mut call.input);
            let tool = self.tool.name();
            self.pose(tool, call.command, call.input)?;
            // Nouveaux murs : nouvelles cibles d'accrochage.
            if let Tool::Wall(mut t) = std::mem::replace(&mut self.tool, Tool::Select) {
                self.tune(&mut t);
                self.tool = Tool::Wall(t);
            }
        }
        Ok(())
    }

    fn renderer(&mut self) -> Result<&mut PlanRenderer, UiError> {
        #[cfg(target_arch = "wasm32")]
        if self.renderer.is_none() {
            return Err(UiError {
                code: "render_unavailable".into(),
                message: i18n::translate(
                    &self.lang,
                    "error-render-unavailable",
                    &Default::default(),
                ),
                path: None,
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.renderer.is_none() {
            let r = PlanRenderer::new(self.adapter).map_err(|e| UiError {
                code: "render_unavailable".into(),
                message: e.to_string(),
                path: None,
            })?;
            self.renderer = Some(r);
        }
        Ok(self.renderer.as_mut().expect("rendu créé"))
    }

    /// Toiture sous le point (S15.5/REQ-01) quand le clic ne touche qu'une pièce ou rien : la
    /// toiture couvre les pièces vues de dessus, murs et objets gardent la priorité. Une lucarne ou
    /// une fenêtre de toit sous le point passe avant sa toiture (S15.10/REQ-08).
    fn roof_or(&mut self, world: [f64; 2], hit: Option<ProjectId>) -> Option<ProjectId> {
        let Some(doc) = self.doc.clone() else {
            return hit;
        };
        let covered = |ws: &Workspace, id: ProjectId| {
            ws.doc(&doc).is_ok_and(|d| {
                d.project.levels.iter().any(|l| {
                    l.rooms.iter().any(|r| r.id == id) || l.roofs.iter().any(|r| r.id == id)
                })
            })
        };
        if hit.is_some_and(|id| !covered(&self.ws(), id)) {
            return hit;
        }
        self.roof_hit(world)
            .map(|h| h.opening.unwrap_or(h.roof))
            .or(hit)
    }

    /// Objet sous le pixel, pour un outil : une cote posée renvoie au premier objet qu'elle
    /// mesure, sinon un trait d'attache empêcherait de viser le mur qu'il touche.
    fn pick(&mut self, px: [f64; 2]) -> Option<ProjectId> {
        let hit = self.pick_drawn(px)?;
        let measured = self.project_of_doc(|p| {
            let mut all = p.dimensions.values().flat_map(|vd| &vd.manual);
            let d = all.find(|d| d.id == hit)?;
            Some(d.anchors.iter().find_map(|a| a.object_id))
        });
        match measured.flatten() {
            Some(object) => object,
            None => Some(hit),
        }
    }

    /// Objet dessiné sous le pixel, cotes posées comprises.
    fn pick_drawn(&mut self, px: [f64; 2]) -> Option<ProjectId> {
        let frame = self.frame.take()?;
        // Pixel de la zone de dessin → pixel de la vue plan (S24.3).
        let px = [px[0] - self.plan_offset[0], px[1] - self.plan_offset[1]];
        let reach = self.touch.reach();
        let hit = interactive::pick_near(self.renderer().ok(), &frame, px, reach);
        self.frame = Some(frame);
        hit
    }

    /// Image de la zone de dessin : la vue plan (sélection et aperçu de l'outil tracés
    /// par-dessus) ou les onglets affichés côte à côte (S24.3) ; `None` sans projet.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn frame(&mut self) -> Result<Option<&Image>, UiError> {
        let panes = self.panes();
        if panes.len() <= 1
            && panes
                .first()
                .is_none_or(|p| p.tab.kind == plancraft_commands::ui_views::ViewKind::Plan)
        {
            self.composed = None;
            self.plan_image()?;
            let (fan, scale) = (self.fan(), self.touch.scale());
            if let Some(f) = self.frame.as_mut().filter(|_| self.doc.is_some()) {
                touch::draw_fan(&mut f.image, &fan, scale);
                return Ok(Some(&f.image));
            }
            return Ok(None);
        }
        // Onglets (S24.3) : chaque moitié rendue à sa taille, réunies dans une image.
        let [w, h] = self.area;
        let mut out = Image {
            width: w,
            height: h,
            rgba: vec![255; (w * h * 4) as usize],
        };
        for p in panes {
            if p.tab.kind == plancraft_commands::ui_views::ViewKind::Plan {
                if let Some(img) = self.plan_image()? {
                    let img = img.clone();
                    views::blit(&mut out, &img, p.x, p.width);
                }
            } else {
                let mut img = self.render_tab(&p.tab, p.width, h)?;
                // Feuille (S24.11) : sélection, déplacement en cours, fenêtres qui rognent.
                for (r, color) in self.sheet_overlay(&p) {
                    views::stroke_rect(&mut img, r, color);
                }
                views::blit(&mut out, &img, p.x, p.width);
            }
            // Séparateur des deux moitiés.
            if p.x > 0 {
                for y in 0..h {
                    let i = ((y * w + p.x) * 4) as usize;
                    out.rgba[i..i + 4].copy_from_slice(&[160, 160, 160, 255]);
                }
            }
        }
        touch::draw_fan(&mut out, &self.fan(), self.touch.scale());
        self.composed = Some(out);
        Ok(self.composed.as_ref())
    }

    /// Image de la vue plan seule, sélection et aperçu de l'outil tracés par-dessus.
    #[cfg(not(target_arch = "wasm32"))]
    fn plan_image(&mut self) -> Result<Option<&Image>, UiError> {
        self.sync_tool();
        let Some(doc) = self.doc.clone() else {
            return Ok(None);
        };
        let viewport = self.viewport;
        let mut selection = self.selected_ids();
        selection.extend(self.hover.iter().copied());
        if let Tool::Link(t) = &self.tool {
            selection.extend(t.picked());
        }
        let preview = match &self.tool {
            Tool::Wall(t) => t.preview(),
            Tool::Place(t) => t.preview(),
            Tool::Gesture(t) => t.preview(),
            Tool::Annotate(t) => t.preview(),
            Tool::Sketch(t) => t.stroke().to_vec(),
            Tool::Select | Tool::Apply(_) | Tool::Link(_) => Vec::new(),
        };
        let links = self.link_arcs();
        let suggestion = self.elec_suggestion();
        let preview = if preview.is_empty() {
            self.fixture_preview()
        } else {
            preview
        };
        // S24.5/REQ-09 : escalier hors règle, aperçu en avertissement (pose possible).
        let preview_color = if self.stair_check.as_ref().is_some_and(structure::warns) {
            structure::warn_rgba()
        } else {
            self.preview_color()
        };
        let plumb = self.plumb_view().unwrap_or_default();
        let ws = self.workspace.clone();
        let ws = ws.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(e) = self.renderer() {
            // Aucun adaptateur graphique : pas d'image, mais les clics trouvent encore les objets.
            self.frame = interactive::plan_scene(&ws, &doc, PLAN_VIEW, viewport).ok();
            return Err(e);
        }
        let renderer = self.renderer()?;
        let mut frame =
            interactive::plan_frame(renderer, &ws, &doc, PLAN_VIEW, viewport).map_err(|e| {
                UiError {
                    code: e.code.clone(),
                    message: e.code.clone(),
                    path: (!e.path.is_empty()).then(|| e.path.clone()),
                }
            })?;
        // Aides au dessin (S24.18) : grille, repères du niveau, symbole d'accroche.
        let (snap, guides) = ws
            .doc(&doc)
            .map(|d| {
                let level = frame.level;
                let guides: Vec<plancraft_render::snap::GuideLine> = d
                    .project
                    .levels
                    .iter()
                    .filter(|l| Some(l.id) == level)
                    .flat_map(|l| &l.guides)
                    .map(|g| plancraft_render::snap::GuideLine {
                        from: g.from,
                        direction: g.direction,
                    })
                    .collect();
                (d.project.snap.clone(), guides)
            })
            .unwrap_or_default();
        drop(ws);
        if snap.grid_visible {
            frame.draw_grid(snap.grid_mm);
        }
        frame.draw_guides(&guides);
        frame.draw_strokes(&links, 2.0, elec_ui::link_rgba());
        for issue in &plumb.issues {
            let width = if issue.error { 5.0 } else { 3.0 };
            frame.draw_strokes(
                std::slice::from_ref(&issue.points),
                width,
                plumb_ui::issue_rgba(),
            );
        }
        for c in &plumb.connected {
            frame.draw_dot(*c, 5.0, plumb_ui::mark_rgba());
        }
        frame.draw_selection(&selection);
        for line in self.roof_overlay_lines(&frame) {
            interactive::draw_polyline(&mut frame.image, &line, 2.0, interactive::selection_rgba());
        }
        if preview.len() >= 2 {
            frame.draw_preview_with(&preview, preview_color);
        }
        let proposed = self.proposal_drawing(&frame);
        for line in &proposed.lines {
            frame.draw_dashed(line, interactive::proposal_rgba());
        }
        for line in &proposed.conflicts {
            let px: Vec<[f64; 2]> = line.iter().map(|p| frame.to_screen(*p)).collect();
            interactive::draw_polyline(&mut frame.image, &px, 4.0, interactive::conflict_rgba());
        }
        for (at, text) in &proposed.labels {
            frame.draw_label(text, *at, interactive::proposal_rgba());
        }
        if let Some((strokes, rgba)) = self.opening_strokes(frame.view.px_per_mm()) {
            frame.draw_strokes(&strokes, 2.0, rgba);
        }
        if let Some((strokes, rgba)) = self.roof_strokes() {
            frame.draw_strokes(&strokes, 2.0, rgba);
        }
        for o in self.selection_overlay(frame.view.px_per_mm()) {
            frame.draw_strokes(&o.strokes, o.width, o.rgba);
        }
        if let Some((kind, p)) = self.snapped() {
            frame.draw_snap_marker(kind, p);
        }
        if let Some(s) = suggestion {
            frame.draw_dashed(&s, interactive::preview_rgba());
        }
        if let Some((mark, p)) = self.aimed() {
            frame.draw_anchor_mark(mark, p);
        }
        self.frame = Some(frame);
        Ok(self.frame.as_ref().map(|f| &f.image))
    }

    /// Rendu du navigateur (S14.2) : la vue se dessine dans le canevas `canvas`.
    #[cfg(target_arch = "wasm32")]
    pub fn attach_canvas(&mut self, renderer: PlanRenderer, canvas: plancraft_render::gpu::Canvas) {
        self.renderer = Some(renderer);
        self.canvas = Some(canvas);
    }

    /// Interface graphique du navigateur retenue (`webgpu`, `webgl2`), si le canevas est prêt.
    #[cfg(target_arch = "wasm32")]
    pub fn backend(&self) -> Option<&'static str> {
        self.renderer.as_ref().map(|r| r.gpu().backend())
    }

    /// Dessine la vue plan dans le canevas (S14.2/REQ-05) et rend ce qui se trace par-dessus
    /// (sélection, aperçu de l'outil), en pixels ; `None` sans projet.
    #[cfg(target_arch = "wasm32")]
    pub fn present(&mut self) -> Result<Option<Overlay>, UiError> {
        let Some(doc) = self.doc.clone() else {
            return Ok(None);
        };
        let viewport = self.viewport;
        let mut selection = self.selected_ids();
        selection.extend(self.hover.iter().copied());
        if let Tool::Link(t) = &self.tool {
            selection.extend(t.picked());
        }
        let preview = match &self.tool {
            Tool::Wall(t) => t.preview(),
            Tool::Place(t) => t.preview(),
            Tool::Gesture(t) => t.preview(),
            Tool::Annotate(t) => t.preview(),
            Tool::Sketch(t) => t.stroke().to_vec(),
            Tool::Select | Tool::Apply(_) | Tool::Link(_) => Vec::new(),
        };
        let links = self.link_arcs();
        let suggestion = self.elec_suggestion();
        let preview = if preview.is_empty() {
            self.fixture_preview()
        } else {
            preview
        };
        // S24.5/REQ-09 : escalier hors règle, aperçu en avertissement (pose possible).
        let preview_color = if self.stair_check.as_ref().is_some_and(structure::warns) {
            structure::warn_rgba()
        } else {
            self.preview_color()
        };
        let plumb = self.plumb_view().unwrap_or_default();
        let mut canvas = self.canvas.take().ok_or_else(|| UiError {
            code: "render_unavailable".into(),
            message: i18n::translate(&self.lang, "error-render-unavailable", &Default::default()),
            path: None,
        })?;
        let ws = self.workspace.clone();
        let ws = ws.lock().unwrap_or_else(|e| e.into_inner());
        let result = self.renderer().and_then(|renderer| {
            interactive::present_plan(renderer, &mut canvas, &ws, &doc, PLAN_VIEW, viewport)
                .map_err(|e| UiError {
                    code: e.code.clone(),
                    message: e.code.clone(),
                    path: (!e.path.is_empty()).then(|| e.path.clone()),
                })
        });
        drop(ws);
        self.canvas = Some(canvas);
        let frame = result?;
        let opening = self
            .opening_strokes(frame.view.px_per_mm())
            .or_else(|| self.roof_strokes())
            .unwrap_or_else(|| (Vec::new(), [0; 4]));
        let marks = self.selection_overlay(frame.view.px_per_mm());
        // Accroche visée par un outil de cote : traits en pixels de l'écran.
        let aimed = self
            .aimed()
            .map(|(m, p)| m.lines(frame.to_screen(p)))
            .unwrap_or_default()
            .into_iter()
            .map(|points| Mark {
                points,
                width: 1.5,
                rgba: plancraft_render::grid::anchor_rgba(),
            });
        let screen = |pts: &[[f64; 2]]| pts.iter().map(|p| frame.to_screen(*p)).collect();
        let mut outlines: Vec<Vec<[f64; 2]>> = frame
            .outlines(&selection)
            .iter()
            .map(|l| screen(l))
            .collect();
        outlines.extend(self.roof_overlay_lines(&frame));
        let proposed = self.proposal_drawing(&frame);
        let overlay = Overlay {
            proposal: ProposalOverlay {
                lines: proposed.lines.iter().map(|l| screen(l)).collect(),
                labels: proposed
                    .labels
                    .iter()
                    .map(|(at, text)| {
                        let [x, y] = frame.to_screen(*at);
                        (text.clone(), [x, y - interactive::LABEL_GAP_PX])
                    })
                    .collect(),
                conflicts: proposed.conflicts.iter().map(|l| screen(l)).collect(),
                dash: interactive::PROPOSAL_DASH,
                rgba: interactive::proposal_rgba(),
                conflict_rgba: interactive::conflict_rgba(),
            },
            selection: outlines,
            preview: if preview.len() >= 2 {
                screen(&preview)
            } else {
                Vec::new()
            },
            selection_rgba: interactive::selection_rgba(),
            preview_rgba: preview_color,
            issues: plumb
                .issues
                .iter()
                .map(|i| OverlayIssue {
                    points: screen(&i.points),
                    label: i.label.clone(),
                    error: i.error,
                })
                .collect(),
            issues_rgba: plumb_ui::issue_rgba(),
            connected: screen(&plumb.connected),
            connected_rgba: plumb_ui::mark_rgba(),
            links: links.iter().map(|l| screen(l)).collect(),
            links_rgba: elec_ui::link_rgba(),
            suggestion: suggestion.map(|s| screen(&s)).unwrap_or_default(),
            opening: opening.0.iter().map(|l| screen(l)).collect(),
            opening_rgba: opening.1,
            fan: self.fan(),
            marks: marks
                .iter()
                .flat_map(|o| {
                    o.strokes.iter().map(|l| Mark {
                        points: screen(l),
                        width: o.width,
                        rgba: o.rgba,
                    })
                })
                .chain(aimed)
                .collect(),
        };
        self.frame = Some(frame);
        Ok(Some(overlay))
    }

    /// Toiture seule sélectionnée et son niveau.
    fn selected_roof(&self) -> Option<(ProjectId, ProjectId)> {
        let sel = self.selected_ids();
        let [id] = sel.as_slice() else {
            return None;
        };
        let doc = self.doc.as_ref()?;
        let ws = self.ws();
        let p = &ws.doc(doc).ok()?.project;
        p.levels
            .iter()
            .find(|l| l.roofs.iter().any(|r| r.id == *id))
            .map(|l| (*id, l.id))
    }

    /// Poignées de la toiture sélectionnée (S15.5/REQ-05), au contrat du moteur de poignées :
    /// à passer à [`Desktop::begin_handle`].
    pub fn roof_handles(&mut self) -> Vec<handles::Handle> {
        if self.selected_elsewhere() {
            return Vec::new();
        }
        let (Some((roof, _)), Some(doc)) = (self.selected_roof(), self.doc.clone()) else {
            return Vec::new();
        };
        self.execute("roof.handles", json!({ "doc": doc, "roof_id": roof }))
            .ok()
            .and_then(|o| serde_json::from_value(o["handles"].clone()).ok())
            .unwrap_or_default()
    }

    /// Surimpression de la toiture sélectionnée, en pixels : contour d'égout, flèches et pentes
    /// (S15.5/REQ-03, REQ-04), puis les poignées : losange pour la pente, carré pour un débord,
    /// cercle pour le faîtage.
    fn roof_overlay_lines(&mut self, frame: &PlanFrame) -> Vec<Vec<[f64; 2]>> {
        if self.selected_elsewhere() {
            return Vec::new();
        }
        let Some((roof, level)) = self.selected_roof() else {
            return self.selected_openings(frame);
        };
        let mut out: Vec<Vec<[f64; 2]>> = {
            let ws = self.ws();
            let Some(p) = self
                .doc
                .as_ref()
                .and_then(|d| ws.doc(d).ok())
                .map(|d| &d.project)
            else {
                return Vec::new();
            };
            let Some(l) = p.levels.iter().find(|l| l.id == level) else {
                return Vec::new();
            };
            plancraft_render::model::roof_overlay(p, l, roof, Default::default())
                .into_iter()
                .filter(|it| it.stroke)
                .map(|it| {
                    it.shape
                        .points()
                        .iter()
                        .map(|q| frame.to_screen(*q))
                        .collect()
                })
                .collect()
        };
        let r = HANDLE_PX;
        for h in self.roof_handles() {
            let c = frame.to_screen(h.point);
            let shape: Vec<[f64; 2]> = match (h.kind, h.unit) {
                (handles::HandleKind::Rotate, _) => (0..=16)
                    .map(|k| {
                        let a = k as f64 / 16.0 * std::f64::consts::TAU;
                        [c[0] + r * a.cos(), c[1] + r * a.sin()]
                    })
                    .collect(),
                (_, handles::HandleUnit::Angle) => vec![
                    [c[0], c[1] - r],
                    [c[0] + r, c[1]],
                    [c[0], c[1] + r],
                    [c[0] - r, c[1]],
                    [c[0], c[1] - r],
                ],
                _ => vec![
                    [c[0] - r, c[1] - r],
                    [c[0] + r, c[1] - r],
                    [c[0] + r, c[1] + r],
                    [c[0] - r, c[1] + r],
                    [c[0] - r, c[1] - r],
                ],
            };
            out.push(shape);
        }
        out
    }

    fn selected_ids(&self) -> Vec<ProjectId> {
        let Some(doc) = &self.doc else {
            return Vec::new();
        };
        self.ws()
            .doc(doc)
            .map(|d| d.selection.clone())
            .unwrap_or_default()
    }

    /// Sélection partagée (REQ-07).
    /// « Remplacer partout » pour la sélection (S14.6) : modèle source, occurrences et cibles
    /// de la même catégorie ; rien si la sélection n'est ni un objet ni une ouverture.
    pub fn replace_options(&mut self) -> Result<Option<replace::Options>, UiError> {
        let doc = self.doc_or_err()?;
        let ids = self.selection()?.object_ids;
        let ws = self.ws();
        let p = &ws.doc(&doc).map_err(|e| self.error(&e))?.project;
        Ok(replace::options(p, &ids, &self.lang))
    }

    /// Remplace le modèle de la sélection par `target` (`object.replace_all`), dans la portée
    /// `scope` : `project`, `level` (niveau affiché) ou `selection`.
    pub fn replace_all(&mut self, target: &str, scope: &str) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        let source = self
            .replace_options()?
            .ok_or_else(|| UiError {
                code: "nothing_selected".into(),
                message: i18n::translate(&self.lang, "replace_all-nothing", &Default::default()),
                path: None,
            })?
            .source
            .model_id;
        let mut input = json!({ "doc": doc, "source_model_id": source, "target_model_id": target });
        match scope {
            "level" => input["scope"] = json!({ "level_id": self.active_level() }),
            "selection" => input["scope"] = json!({ "object_ids": self.selection()?.object_ids }),
            _ => {}
        }
        self.execute("object.replace_all", input)
    }

    /// Nombre d'objets choisis et empreinte de la sélection, sans mesurer les objets : lus à
    /// chaque état envoyé à l'interface. Tant que l'empreinte ne change pas, `selection.get`
    /// rend la même réponse.
    pub fn selection_state(&self) -> (usize, String) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let ws = self.ws();
        let Some(d) = self.doc.as_deref().and_then(|doc| ws.doc(doc).ok()) else {
            return (0, String::new());
        };
        let mut h = DefaultHasher::new();
        (d.selection.as_slice(), d.save_state.revision).hash(&mut h);
        let count = plancraft_commands::selection::current(&d.project, &d.selection).len();
        (count, format!("{:x}", h.finish()))
    }

    pub fn selection(&mut self) -> Result<SelectionOutput, UiError> {
        let doc = self.doc_or_err()?;
        let out = {
            let mut ws = self.ws();
            self.registry
                .execute("selection.get", json!({ "doc": doc }), &mut ws)
                .map_err(|e| self.error(&e))?
        };
        serde_json::from_value(out.output).map_err(|e| UiError {
            code: "invalid_output".into(),
            message: e.to_string(),
            path: None,
        })
    }

    /// Formulaire de l'inspecteur pour le premier objet sélectionné (REQ-05).
    pub fn inspector(&mut self) -> Result<Option<Form>, UiError> {
        let doc = self.doc_or_err()?;
        let sel = self.selection()?;
        let Some(first) = sel.selection.first() else {
            return Ok(None);
        };
        let Some(command) = &first.update_command else {
            return Ok(None);
        };
        let (schema, object) = {
            let mut ws = self.ws();
            let describe = self
                .registry
                .execute("command.describe", json!({ "name": command }), &mut ws)
                .map_err(|e| self.error(&e))?;
            let object = self
                .registry
                .execute(
                    "object.get",
                    json!({ "doc": doc, "object_id": first.id }),
                    &mut ws,
                )
                .map_err(|e| self.error(&e))?;
            (
                describe.output["input_schema"].clone(),
                object.output["object"].clone(),
            )
        };
        let mode = self.mode();
        let profile = plancraft_commands::mode::profile(mode);
        let defaults = profile.defaults.get(command.as_str());
        let mut fields = inspector::fields(&schema, &object["properties"]);
        if command == energy_ui::UPDATE {
            fields = energy_ui::equipment_fields(&schema, fields, &object["properties"]);
        }
        // Angle ou rayon : pas d'orientation à choisir, `dimension.update` la refuse.
        if command == "dimension.update" && object["properties"]["kind"] != "linear" {
            fields.retain(|f| f.name != "orientation");
        }
        if let Ok(d) = self.ws().doc(&doc) {
            inspector::name_levels(&mut fields, &d.project.levels, &object["level_id"]);
            inspector::name_floor_types(&mut fields, &d.project.floor_types, &self.lang);
        }
        if command == "dormer.update" {
            inspector::note_dormer_height(&mut fields, &object["properties"]);
        }
        fields.retain(|f| {
            plancraft_commands::roof_opening::applies(command, &f.name, &object["properties"])
                && inspector::settable(command, &f.name, &object["properties"])
        });
        let (fields, hidden): (Vec<_>, Vec<_>) = fields.into_iter().partition(|f| {
            plancraft_commands::mode::shows(
                mode,
                plancraft_commands::mode::property_mark(command, &f.name),
            )
        });
        // Repère (REQ-09) : une propriété masquée a une valeur autre que celle du profil.
        let advanced_hint = hidden
            .iter()
            .any(|f| !f.value.is_null() && defaults.and_then(|d| d.get(&f.name)) != Some(&f.value));
        let phase = self.object_state(first.id);
        Ok(Some(Form {
            phase,
            object_id: first.id.to_string(),
            category: first.category.clone(),
            command: command.clone(),
            id_field: inspector::id_field(&schema).unwrap_or_default(),
            fields,
            sections: self.energy_sections(&doc, first.id, mode),
            advanced_hint,
        }))
    }

    /// Modifie une propriété de l'objet inspecté par sa commande `*.update` (REQ-06).
    pub fn set_property(&mut self, field: &str, value: Value) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        let form = self.inspector()?.ok_or_else(|| UiError {
            code: "object_not_found".into(),
            message: i18n::translate(&self.lang, "inspector-empty", &Default::default()),
            path: None,
        })?;
        let (command, input) = inspector::property_input(&doc, &form, field, value.clone());
        // Une section montre et saisit ses longueurs en mm : son refus aussi.
        let length = |f: &inspector::Field| !field.contains('/') && commandbar::is_length(f);
        self.execute(&command, input).map_err(|e| {
            // Valeur que le schéma refuse : le nom du réglage et sa borne, pas « /width_mm ».
            let f = inspector::field_of(&form, field);
            f.filter(|_| e.code == "invalid_input")
                .and_then(|f| self.refused(&command, f, &value, length(f)))
                .unwrap_or(e)
        })
    }

    /// Légende des phases du projet affiché et phase de la vue plan (S14.12/REQ-01, REQ-03).
    pub fn phases(&self) -> Option<phase::Phases> {
        let doc = self.doc.as_ref()?;
        let ws = self.ws();
        let p = &ws.doc(doc).ok()?.project;
        let view = plancraft_commands::view::view(&ws, doc, PLAN_VIEW)
            .ok()
            .and_then(|v| v.phase);
        Some(phase::legend(p, view))
    }

    fn created_state(&self) -> Option<&'static str> {
        let doc = self.doc.as_ref()?;
        let ws = self.ws();
        Some(phase::created_state(&ws.doc(doc).ok()?.project).as_str())
    }

    /// État de phase d'un objet du projet affiché (inspecteur, S14.12/REQ-06).
    fn object_state(&self, id: ProjectId) -> Option<&'static str> {
        let doc = self.doc.as_ref()?;
        let ws = self.ws();
        plancraft_commands::phase::state_of(&ws.doc(doc).ok()?.project, id).map(|s| s.as_str())
    }

    /// Phase montrée par la vue plan (S14.12/REQ-04) : `existing`, `demolition`, `project`,
    /// `overlay`, ou `None` pour tout montrer sans code de phase ; par `phase.view`.
    pub fn set_view_phase(&mut self, phase: Option<&str>) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        self.execute(
            "phase.view",
            json!({ "doc": doc, "view_id": PLAN_VIEW, "phase": phase }),
        )
    }

    /// Lignes `from..to` du journal (liste virtualisée, REQ-13).
    pub fn log_rows(&self, from: usize, to: usize) -> Vec<LogEntry> {
        self.log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .rows(from, to)
    }

    pub fn log_len(&self) -> usize {
        self.log.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Opérations de l'historique du document affiché, annulées comprises (S14.11).
    pub fn history_len(&self) -> usize {
        let Some(doc) = &self.doc else {
            return 0;
        };
        self.ws().doc(doc).map(|d| d.history.len()).unwrap_or(0)
    }

    /// Opérations appliquées (les suivantes sont annulées).
    pub fn history_applied(&self) -> usize {
        let Some(doc) = &self.doc else {
            return 0;
        };
        self.ws().doc(doc).map(|d| d.history.applied()).unwrap_or(0)
    }

    fn history_ops(&self) -> Vec<plancraft_commands::history::Op> {
        let Some(doc) = &self.doc else {
            return Vec::new();
        };
        let ws = self.ws();
        ws.doc(doc)
            .and_then(|d| d.history.ops(ws.env()))
            .unwrap_or_default()
    }

    /// Résumé traduit d'une action faite, pour le journal : « Mur créé » (S24.25/REQ-08), à
    /// défaut le début du résumé de sa commande.
    fn command_summary(&self, command: &str) -> String {
        let done = match command {
            home::CREATE_GROUP => "journal-created".to_owned(),
            _ => journal::done_key(command),
        };
        if i18n::has_key(&self.lang, &done) {
            return i18n::translate(&self.lang, &done, &Default::default());
        }
        match self.summaries.get(command) {
            Some(key) => {
                journal::short_summary(&i18n::translate(&self.lang, key, &Default::default()))
            }
            None => command.to_owned(),
        }
    }

    /// Lignes `from..to` du journal, la plus récente en tête (REQ-01, REQ-07 : seules les
    /// lignes visibles sont demandées).
    pub fn journal_rows(&self, from: usize, to: usize) -> Vec<JournalRow> {
        let ops = self.history_ops();
        let n = ops.len();
        (from.min(n)..to.min(n))
            .map(|i| journal::row(&ops[n - 1 - i], |c| self.command_summary(c)))
            .collect()
    }

    /// Revient à l'opération `op_id` : annule toutes les plus récentes (REQ-04, « Revenir ici »).
    pub fn undo_to(&mut self, op_id: &str) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        self.hover.clear();
        self.execute("history.undo", json!({ "doc": doc, "to": op_id }))
    }

    /// Survol d'une opération du journal : ses objets sont surlignés dans la vue (REQ-06) ;
    /// `None` retire le surlignage. Rend les objets surlignés.
    pub fn hover_op(&mut self, op_id: Option<&str>) -> Vec<ProjectId> {
        self.hover = match op_id {
            Some(id) => self
                .history_ops()
                .iter()
                .find(|o| o.op_id == id)
                .map(journal::cited_ids)
                .unwrap_or_default(),
            None => Vec::new(),
        };
        self.hover.clone()
    }

    /// Surligne les objets `ids` dans la vue (survol d'un circuit du panneau Tableau,
    /// S24.8/REQ-13) ; vide : plus rien.
    pub fn hover_ids(&mut self, ids: Vec<ProjectId>) {
        self.hover = ids;
    }

    /// Objets surlignés par le survol du journal.
    pub fn hovered(&self) -> &[ProjectId] {
        &self.hover
    }

    /// Barre d'état.
    pub fn status(&self) -> Status {
        // Calculés avant la construction : le verrou pris pour le thème vit jusqu'à la fin de
        // l'expression.
        let phases = self.phases();
        #[cfg(not(target_arch = "wasm32"))]
        let autosave_warning = self.autosave_warning().or_else(|| self.path_warning());
        #[cfg(target_arch = "wasm32")]
        let autosave_warning = self.path_warning();
        let tool_state = match self.tool {
            Tool::Select => None,
            Tool::Wall(_)
            | Tool::Place(_)
            | Tool::Apply(_)
            | Tool::Gesture(_)
            | Tool::Link(_)
            | Tool::Sketch(_)
            | Tool::Annotate(_) => self.created_state(),
        };
        let v = self.view();
        let (project, path) = match &self.doc {
            Some(doc) => {
                let ws = self.ws();
                match ws.doc(doc) {
                    Ok(d) => (Some(d.project.name.clone()), d.path.clone()),
                    Err(_) => (None, None),
                }
            }
            None => (None, None),
        };
        let command_bar = self.command_bar();
        Status {
            doc: self.doc.clone(),
            project,
            path,
            modified: self.modified(),
            tool: self.tool.name(),
            scale: v.as_ref().map(|v| format!("1:{}", v.scale)),
            zoom: v.as_ref().map(|v| (v.zoom * 100.0).round()),
            level_id: self.active_level(),
            cursor: self.cursor,
            drawing_length: match &self.tool {
                Tool::Wall(t) => t.current_length(),
                Tool::Gesture(t) => t.current_length(),
                Tool::Sketch(t) => t.length(),
                Tool::Select
                | Tool::Place(_)
                | Tool::Apply(_)
                | Tool::Annotate(_)
                | Tool::Link(_) => None,
            },
            inline_text: self.inline_text(),
            issue_notes: self.issue_notes(),
            assistants: self.assistants.load(Ordering::SeqCst),
            log_len: self.log_len(),
            history_len: self.history_len(),
            history_applied: self.history_applied(),
            mode: self.mode().name(),
            tools: plancraft_commands::mode::profile(self.mode()).tools,
            palette: palette::palette(&self.registry, &self.keymap, self.mode(), &self.lang),
            shortcuts: self.menu_shortcuts(),
            theme: plancraft_commands::theme::current(&self.ws()).name(),
            command_bar,
            phases,
            tool_state,
            dropping: self.dropping,
            autosave_warning,
        }
    }

    /// Survol de fichiers pendant un glisser-déposer (S25.9) : `Some(chemins)` au survol, `None`
    /// à la sortie ou au dépôt. Texte « Importer dans le projet » quand un projet est affiché
    /// et que tous les fichiers s'y importent, « Ouvrir » sinon.
    pub fn set_dropping(&mut self, paths: Option<&[String]>) {
        self.dropping = paths.map(|paths| {
            let imports = self.doc.is_some()
                && !paths.is_empty()
                && paths.iter().all(|p| {
                    self.detect(p).is_ok_and(|f| {
                        plancraft_commands::open_any::command_for(f).is_some() && f != "plancraft"
                    })
                });
            if imports {
                "drop-import"
            } else {
                "drop-open"
            }
        });
    }

    /// Change de thème par `theme.set`, sans recharger le projet (S14.7/REQ-06).
    pub fn set_theme(&mut self, theme: &str) -> Result<(), UiError> {
        self.execute("theme.set", json!({ "theme": theme }))
            .map(|_| ())
    }

    /// Thème du système (sombre ou non), lu par la coquille : résout le thème `system`.
    pub fn set_system_dark(&mut self, dark: bool) {
        self.ws().system_dark = dark;
    }

    /// Mode d'interface en cours (S14.3) : celui de la session, sinon la préférence gardée.
    pub fn mode(&self) -> plancraft_commands::mode::Mode {
        plancraft_commands::mode::current(&self.ws())
    }

    /// Change de mode par `mode.set`, sans recharger (S14.3/REQ-01). Un outil masqué par le
    /// nouveau mode laisse la place à la sélection.
    pub fn set_mode(&mut self, mode: &str) -> Result<(), UiError> {
        self.execute("mode.set", json!({ "mode": mode }))?;
        let profile = plancraft_commands::mode::profile(self.mode());
        if !profile.tools.iter().any(|t| t == self.tool.name()) {
            self.select_tool();
        }
        Ok(())
    }

    /// Valeurs du profil pour les propriétés masquées (S14.3/REQ-05) : l'interface les envoie
    /// à la place de l'utilisateur, qui ne peut pas les choisir.
    fn apply_defaults(&self, command: &str, input: &mut Value) {
        let mode = self.mode();
        let profile = plancraft_commands::mode::profile(mode);
        let (Some(defaults), Some(obj)) = (profile.defaults.get(command), input.as_object_mut())
        else {
            return;
        };
        for (k, v) in defaults {
            if !plancraft_commands::mode::shows(
                mode,
                plancraft_commands::mode::property_mark(command, k),
            ) {
                obj.insert(k.clone(), v.clone());
            }
        }
    }

    /// Textes de l'interface dans la langue de l'application (REQ-10).
    pub fn strings(&self) -> BTreeMap<String, String> {
        ui_strings(&self.lang)
    }

    /// Ouvre le pont `mcp --connect` sur le moteur `runtime` (REQ-14).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_bridge(&self, runtime: &tokio::runtime::Handle) -> Result<Bridge, UiError> {
        let log = self.log.clone();
        let generation = self.generation.clone();
        let observer = Arc::new(move |name: &str, outcome: CallOutcome| {
            let error = match outcome {
                CallOutcome::Error => Some("error".to_owned()),
                CallOutcome::InputRequired => Some("input_required".to_owned()),
                CallOutcome::Ok | CallOutcome::Task => None,
            };
            log.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(name, LogOrigin::Mcp, error);
            generation.fetch_add(1, Ordering::SeqCst);
        });
        let server = PlanCraftServer::with_shared(self.workspace.clone(), &self.lang)
            .with_observer(observer)
            .with_before(self.settle_before());
        let assistants = self.assistants.clone();
        let generation = self.generation.clone();
        let on_change = Arc::new(move |n: usize| {
            assistants.store(n, Ordering::SeqCst);
            generation.fetch_add(1, Ordering::SeqCst);
        });
        let env = self.env.clone();
        runtime
            .block_on(bridge::start(server, env.as_ref(), on_change))
            .map_err(|e| UiError {
                code: "bridge_unavailable".into(),
                message: e.to_string(),
                path: None,
            })
    }

    /// Ferme le pont et retire son fichier.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn stop_bridge(&self, bridge: Bridge) {
        bridge.close(self.env.as_ref());
    }

    /// Le document affiché a-t-il été fermé par l'assistant ?
    pub fn sync_doc(&mut self) {
        if let Some(doc) = &self.doc {
            if self.ws().doc(doc).is_err() {
                self.doc = None;
                self.frame = None;
                self.select_tool();
            }
        }
    }
}

/// Récupération visée, d'après un élément de `recovery.list`.
fn recovery_target(item: &Value) -> Value {
    json!({ "project_id": item["project_id"], "slot": item["slot"] })
}

/// Textes de l'interface de la langue `lang` : clés `app-*`, `menu-*`, `inspector-*`,
/// `dialog-unsaved-*`, `tool-*`, `status-*`, `log-*`, `panel-library-*`, repli sur le français.
pub fn ui_strings(lang: &str) -> BTreeMap<String, String> {
    let mut out = plancraft_i18n::messages(plancraft_i18n::DEFAULT_LANG).unwrap_or_default();
    if let Some(m) = plancraft_i18n::messages(lang) {
        out.extend(m);
    }
    // Les résumés du journal arrivent avec ses lignes.
    out.retain(|k, _| {
        UI_PREFIXES.iter().any(|p| k.starts_with(p)) && !k.starts_with(journal::DONE)
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fichier_par_son_nom() {
        assert_eq!(file_label("/home/exemple/Plans/Maison.pdf"), "Maison.pdf");
        assert_eq!(file_label("C:\\Users\\exemple\\Maison.pdf"), "Maison.pdf");
        assert_eq!(file_label("/tmp/Maison - revue/"), "Maison - revue");
        assert_eq!(file_label("Maison.pdf"), "Maison.pdf");
        assert_eq!(file_label("/"), "/");
    }

    #[test]
    fn chemin_garde_pour_un_reglage_refuse() {
        let shown = |code: &str| {
            let e = CommandError::new(code).param("path", "/plans/a.json");
            shown_params(&e)["path"].clone()
        };
        assert_eq!(shown("file_not_found"), "a.json");
        assert_eq!(shown("storage_failed"), "/plans/a.json");
        // Paramètre qui n'est pas un fichier.
        let e = CommandError::new("invalid_input").param("field", "a/b");
        assert_eq!(shown_params(&e), e.params);
    }
}
