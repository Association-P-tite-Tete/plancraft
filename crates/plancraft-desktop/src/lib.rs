//! Cœur de l'application de bureau PlanCraft (S14.1), sans dépendance à la fenêtre : la coquille
//! Tauri (`apps/desktop`) lui passe souris, clavier et menus, affiche ce qu'il rend.
//!
//! - Tout passe par le registre (INV-2) : ouvrir, dessiner, sélectionner, modifier dans
//!   l'inspecteur sont des commandes, notées dans le journal avec leur origine (REQ-04, REQ-06).
//! - L'espace de travail est partagé avec le pont MCP (`plancraft-cli mcp --connect`) : ce que
//!   fait l'assistant apparaît dans la vue et le journal (REQ-14).
//! - Un seul document par fenêtre.

pub mod commandbar;
pub mod gesture;
pub mod handles;
pub mod inspector;
pub mod journal;
pub mod lang;
pub mod log;
pub mod openings;
pub mod palette;
pub mod phase;
pub mod replace;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::active_tool::{self, ActiveTool};
use plancraft_commands::selection::SelectionOutput;
use plancraft_commands::{i18n, CommandError, Env, Origin, Registry, Workspace};
#[cfg(not(target_arch = "wasm32"))]
use plancraft_mcp::bridge::{self, Bridge};
#[cfg(not(target_arch = "wasm32"))]
use plancraft_mcp::{CallOutcome, PlanCraftServer};
use plancraft_model::ProjectId;
use plancraft_render::gpu::Adapter;
use plancraft_render::interactive::{self, PlanFrame};
use plancraft_render::tools::{wall_snap_targets, ToolEvent, WallTool};
#[cfg(not(target_arch = "wasm32"))]
use plancraft_render::Image;
use plancraft_render::PlanRenderer;
use serde::Serialize;
use serde_json::{json, Value};

use crate::inspector::Form;
use crate::journal::JournalRow;
use crate::log::{CommandLog, LogEntry, LogOrigin};

/// Vue plan du document affichée au centre.
pub const PLAN_VIEW: &str = "plan";

/// Préfixes des clés de l'interface (catalogues `app`, `menu`, `inspector`, `dialog`, `tool`,
/// `status`, `log`).
pub const UI_PREFIXES: &[&str] = &[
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
    "panel-library-",
    "mode-",
    "theme-",
    "prefs-",
    "commandbar-",
    "gesture-",
    "opening-hint-",
    "opening-handle-",
    "variant-",
    "replace_all-",
    "web-",
    "recovery-",
    "crash-",
    "drop-",
];

/// Commandes de navigation de la vue, non notées au journal (elles suivent chaque mouvement).
const QUIET: &[&str] = &["view.pan", "view.zoom", "view.fit"];

/// Distance d'accrochage et de fermeture de l'outil Mur, en pixels d'écran.
const SNAP_PX: f64 = 8.0;

/// Pas de déplacement d'un objet aux flèches du clavier, en mm (S14.4/REQ-07).
pub const NUDGE_MM: f64 = 10.0;
/// Pas de rotation d'un objet à la touche `r` (S14.4/REQ-07), en degrés.
pub const ROTATE_STEP_DEG: f64 = 90.0;

/// Erreur rendue à l'interface : code stable et message traduit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UiError {
    pub code: String,
    pub message: String,
    pub path: Option<String>,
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

/// Barre d'état.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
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
}

/// L'application : espace de travail, document affiché, outil, journal, rendu.
pub struct Desktop {
    registry: Arc<Registry<Workspace>>,
    workspace: Arc<Mutex<Workspace>>,
    lang: String,
    doc: Option<String>,
    log: Arc<Mutex<CommandLog>>,
    /// Incrémenté à chaque changement venu d'ailleurs que l'interface (assistant) : la coquille
    /// rafraîchit la vue et les panneaux quand il bouge.
    generation: Arc<AtomicU64>,
    assistants: Arc<AtomicUsize>,
    tool: Tool,
    viewport: [u32; 2],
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
    /// Outil actif partagé tel que l'application l'a vu en dernier (S14.10) : un autre état
    /// dans l'espace de travail vient de `tool.set` d'un assistant ou de la CLI.
    shared_seen: Option<ActiveTool>,
    /// Poignée en cours de glissement (S24.1/REQ-19).
    drag: Option<handles::Drag>,
    /// Clé du résumé de chaque commande (journal, S14.11).
    summaries: BTreeMap<String, String>,
    /// Objets de l'opération survolée dans le journal, surlignés dans la vue (S14.11/REQ-06).
    hover: Vec<ProjectId>,
    /// Aperçu coté de l'ouverture proposée par un outil du métier Ouvertures (S24.4).
    opening_preview: Option<openings::Preview>,
    /// Fichiers survolés pendant un glisser-déposer (S25.9) : clé du texte de la zone de dépôt.
    dropping: Option<&'static str>,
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
    /// Aperçu coté d'une ouverture (S24.4) : traits et couleur.
    pub opening: Vec<Vec<[f64; 2]>>,
    pub opening_rgba: [u8; 4],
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
        let lang = plancraft_commands::language::current(&workspace);
        Self {
            registry: Arc::new(registry),
            workspace: Arc::new(Mutex::new(workspace)),
            env,
            kinds,
            summaries,
            hover: Vec::new(),
            opening_preview: None,
            dropping: None,
            lang,
            doc: None,
            log: Arc::default(),
            generation: Arc::default(),
            assistants: Arc::default(),
            tool: Tool::Select,
            viewport: [800, 600],
            cursor: None,
            adapter,
            renderer: None,
            #[cfg(target_arch = "wasm32")]
            canvas: None,
            frame: None,
            shared_seen: None,
            drag: None,
        }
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
            message: i18n::translate(&self.lang, &e.message_key, &e.params),
            path: (!e.path.is_empty()).then(|| e.path.clone()),
        }
    }

    /// Exécute une commande du registre avec l'origine `ui` et la note au journal.
    pub fn execute(&mut self, name: &str, input: Value) -> Result<Value, UiError> {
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
        if name == "app.language.set" && result.is_ok() {
            self.sync_language();
        }
        result.map_err(|e| self.error(&e))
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
        self.show(out["doc"].as_str().unwrap_or_default())
    }

    /// Démarrage de l'application (S25.10/REQ-02) : pose la marque de session ; rend `true`
    /// si la session précédente ne s'est pas terminée normalement.
    pub fn begin_session(&mut self) -> bool {
        plancraft_commands::recovery::begin_session(&mut self.ws())
    }

    /// Fermeture normale de l'application : retire la marque de session.
    pub fn end_session(&self) {
        plancraft_commands::recovery::end_session(&self.ws());
    }

    /// Récupérations à proposer au démarrage (REQ-01, REQ-03) : plus récentes que leur fichier,
    /// ou illisibles (REQ-10).
    pub fn recoveries(&mut self) -> Result<Vec<Value>, UiError> {
        let out = self.execute("recovery.list", json!({}))?;
        Ok(out["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["newer_than_file"] == true || i["unreadable"] == true)
            .cloned()
            .collect())
    }

    /// Restaurer (REQ-04) : la récupération devient le projet affiché, modifié, lié à son
    /// fichier d'origine.
    pub fn restore_recovery(&mut self, project_id: &str) -> Result<String, UiError> {
        let out = self.execute("recovery.open", json!({ "project_id": project_id }))?;
        self.show(out["doc"].as_str().unwrap_or_default())
    }

    /// Comparer à l'enregistré (REQ-03) : écart entre la récupération et son fichier
    /// (`model.compare`), sans rien ouvrir ni retirer. `None` sans fichier d'origine.
    pub fn compare_recovery(&mut self, project_id: &str) -> Result<Option<Value>, UiError> {
        let out = self.execute("recovery.open", json!({ "project_id": project_id }))?;
        let doc = out["doc"].as_str().unwrap_or_default().to_owned();
        let path = self.ws().doc(&doc).ok().and_then(|d| d.path.clone());
        let result = match path {
            Some(p) => self
                .execute("model.compare", json!({ "doc": doc, "reference_path": p }))
                .map(Some),
            None => Ok(None),
        };
        // Document de comparaison retiré sans `project.close`, qui effacerait la récupération.
        self.ws().docs.remove(&doc);
        result
    }

    /// Abandonner (REQ-05) : la récupération va dans les archives datées.
    pub fn discard_recovery(&mut self, project_id: &str) -> Result<Value, UiError> {
        self.execute("recovery.discard", json!({ "project_id": project_id }))
    }

    /// Format reconnu d'un fichier (S25.9/REQ-06), pour savoir avant `open_any` si le projet
    /// affiché sera remplacé (`plancraft`) ou recevra un import.
    pub fn detect(&self, path: &str) -> Result<&'static str, UiError> {
        plancraft_commands::open_any::detect_path(&self.ws(), path).map_err(|e| self.error(&e))
    }

    /// Ouvre ou importe un fichier par `file.open_any` (S25.9/REQ-05, REQ-07, REQ-08) : un
    /// projet est affiché (le même s'il l'est déjà, REQ-04), un import va dans le projet
    /// affiché, ou dans un projet créé pour lui.
    pub fn open_any(&mut self, path: &str) -> Result<Value, UiError> {
        let mut input = json!({ "path": path });
        if let Some(doc) = &self.doc {
            input["doc"] = doc.clone().into();
        }
        let out = self.execute("file.open_any", input)?;
        let doc = out["doc"].as_str().unwrap_or_default().to_owned();
        if self.doc.as_deref() != Some(doc.as_str()) {
            self.show(&doc)?;
        }
        Ok(out)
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

    /// Projet modifié depuis le dernier enregistrement (REQ-12).
    pub fn modified(&self) -> bool {
        let Some(doc) = &self.doc else {
            return false;
        };
        self.ws()
            .doc(doc)
            .map(|d| d.save_state.modified())
            .unwrap_or(false)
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
        self.execute("history.undo", json!({ "doc": doc }))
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

    /// Change le niveau affiché.
    pub fn set_level(&mut self, level_id: ProjectId) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        self.execute(
            "view.plan.set",
            json!({ "doc": doc, "view_id": PLAN_VIEW, "level_id": level_id }),
        )?;
        self.restart_tool();
        Ok(())
    }

    /// Taille de la vue centrale, en pixels physiques.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.viewport = [width.max(1), height.max(1)];
        self.sync_viewport();
    }

    /// Taille de la fenêtre reportée sur la vue plan du document (état d'affichage de la
    /// session, comme le centre et le zoom). Pas par `view.plan.set` : cette commande modifie le
    /// projet et entre dans l'historique, alors qu'une fenêtre redimensionnée ne change rien au
    /// projet.
    fn sync_viewport(&mut self) {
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
        self.view().map(|v| v.to_screen(world))
    }

    fn to_world(&self, px: [f64; 2]) -> Option<[f64; 2]> {
        self.view().map(|v| v.to_world(px))
    }

    /// Outil actif.
    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    /// Choisit l'outil : `select`, `wall` ou `place:<objet>` (objet de la bibliothèque).
    pub fn set_tool(&mut self, name: &str) -> Result<(), UiError> {
        self.opening_preview = None;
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
        Ok(())
    }

    /// Outil `name` conduit par son geste (S24.1) : geste, hôte et champs remplis déclarés au
    /// registre ; accrochage aux murs du niveau actif.
    fn gesture_tool(&self, name: &str) -> Result<Option<gesture::GestureTool>, UiError> {
        let Some((id, command, gesture, host)) = palette::gesture_tool(name) else {
            return Ok(None);
        };
        let doc = self.doc_or_err()?;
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
        t.unit = self.length_unit();
        let k = self.view().map(|v| v.px_per_mm()).unwrap_or(1.0);
        t.snap_tolerance = SNAP_PX / k;
        t.close_tolerance = SNAP_PX / k;
        if let (Some(level), Ok(d)) = (self.active_level(), self.ws().doc(&doc)) {
            t.snap_targets = wall_snap_targets(&d.project, level);
        }
        Ok(Some(t))
    }

    /// Hôte de la catégorie `host` sous le pixel `px` : identifiant et position le long de son
    /// axe, en mm depuis son départ (S24.1/REQ-04).
    fn host_hit(&mut self, px: [f64; 2], world: [f64; 2], host: &str) -> Option<gesture::HostHit> {
        let id = self.pick(px)?;
        let doc = self.doc.clone()?;
        let ws = self.ws();
        let d = ws.doc(&doc).ok()?;
        let o = plancraft_commands::describe::find_object(&d.project, id)?;
        if o.category != host {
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
        })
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
            ws.doc(&doc)
                .ok()
                .and_then(|d| openings::Target::of(&d.project, wall, world))
        };
        let Some(target) = target else {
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
        self.execute(command, preview.input.clone())?;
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
        let used = match &mut self.tool {
            Tool::Gesture(t) => match key {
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
                let call = ApplyTool {
                    id,
                    command,
                    params,
                };
                let out = self
                    .apply_input(&call, None, hit)
                    .and_then(|input| self.execute(command, input));
                if out.is_ok() {
                    if let Tool::Gesture(t) = &mut self.tool {
                        t.done();
                    }
                    // Nouveaux objets : nouvelles cibles d'accrochage.
                    if let Ok(Some(fresh)) = self.gesture_tool(id) {
                        if let Tool::Gesture(t) = &mut self.tool {
                            t.snap_targets = fresh.snap_targets;
                        }
                    }
                }
                out.map(|_| ())
            }
        };
        self.publish_gesture();
        result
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
        self.tool = Tool::Select;
        self.share_tool(Some(active_tool::SELECT));
    }

    /// Retient l'outil `name` comme outil actif partagé (S14.10), avec ses paramètres en cours
    /// s'il l'est déjà ; `None` : outil propre à l'interface (pose d'un objet).
    fn share_tool(&mut self, name: Option<&str>) {
        let shared = {
            let mut ws = self.ws();
            let shared = name.and_then(|n| {
                ws.active_tool
                    .as_ref()
                    .filter(|t| t.tool == n)
                    .cloned()
                    .or_else(|| active_tool::build(&self.registry, n, None).ok())
            });
            ws.active_tool = shared.clone();
            shared
        };
        self.shared_seen = shared;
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
        let shared = self.ws().active_tool.clone();
        if shared == self.shared_seen {
            return;
        }
        self.shared_seen = shared.clone();
        let Some(at) = shared else {
            return;
        };
        if at.tool != self.tool.name() && self.set_tool(&at.tool).is_err() {
            self.tool = Tool::Select;
        }
        match &mut self.tool {
            Tool::Wall(t) => t.params = at.params.clone(),
            Tool::Apply(t) => t.params = at.params.clone(),
            Tool::Gesture(t) => t.params = at.params.clone(),
            Tool::Select | Tool::Place(_) => {}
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
            _ => None,
        };
        let (drawing, typed) = match &self.tool {
            Tool::Wall(t) => (!t.points().is_empty(), t.typed().to_owned()),
            Tool::Gesture(t) => (!t.points().is_empty(), t.typed().to_owned()),
            Tool::Select | Tool::Place(_) | Tool::Apply(_) => (false, String::new()),
        };
        let hint = match &self.tool {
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
            _ => None,
        };
        Some(commandbar::CommandBar {
            icon: declared.map(|(_, t)| t.icon.clone()),
            trade: declared.map(|(_, t)| t.trade.clone()),
            tool: at.tool,
            command: at.command,
            fields,
            lengths,
            display,
            hidden,
            drawing,
            typed,
            apply,
            hint,
        })
    }

    /// Change un paramètre de l'outil actif depuis sa pastille (S14.10/REQ-03, REQ-04) : la
    /// valeur saisie est convertie (longueur dans l'unité du projet), puis validée contre le
    /// schéma de la commande par `tool.set`. Refusée, l'ancienne valeur reste et l'erreur est
    /// traduite ; `null` rend la valeur de l'outil.
    pub fn set_tool_param(&mut self, name: &str, value: Value) -> Result<(), UiError> {
        self.sync_tool();
        let Some(at) = self.ws().active_tool.clone() else {
            return Err(self.ui_error("tool_not_found", "commandbar-no-tool", json!({})));
        };
        let field = self
            .command_bar()
            .and_then(|b| b.fields.into_iter().find(|f| f.name == name));
        let mut params = at.params.clone();
        match commandbar::convert(field.as_ref(), value, self.length_unit()) {
            Some(v) => {
                params.insert(name.to_owned(), v);
            }
            None => {
                params.remove(name);
            }
        }
        let out = self.execute("tool.set", json!({ "tool": at.tool, "params": params }))?;
        let params = out["params"].as_object().cloned().unwrap_or_default();
        match &mut self.tool {
            Tool::Wall(t) => t.params = params,
            Tool::Apply(t) => t.params = params,
            Tool::Gesture(t) => t.params = params,
            Tool::Select | Tool::Place(_) => {}
        }
        let seen = self.ws().active_tool.clone();
        self.shared_seen = seen;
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

    /// Exécute l'outil actif sans point (touche Entrée ou bouton Appliquer de la barre).
    pub fn apply_tool(&mut self) -> Result<(), UiError> {
        self.sync_tool();
        let Tool::Apply(t) = &self.tool else {
            return Err(self.ui_error("tool_not_found", "commandbar-no-tool", json!({})));
        };
        let t = t.clone();
        self.run_apply(&t, None, None)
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
        if schema["properties"].get("level_id").is_some() && !input.contains_key("level_id") {
            if let Some(level) = self.active_level() {
                input.insert("level_id".into(), json!(level));
            }
        }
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
                hit.filter(|_| hit_category == Some(cat))
                    .or_else(|| selection.iter().find(|o| o.category == cat).map(|o| o.id))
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
                    let cat = name.trim_end_matches("_ids").trim_end_matches("_id");
                    let object = i18n::translate(
                        &self.lang,
                        &format!("inspector-category-{cat}"),
                        &Default::default(),
                    );
                    return Err(self.ui_error(
                        "selection_required",
                        "commandbar-needs-object",
                        json!({ "object": object }),
                    ));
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
        let out = self.execute(t.command, input)?;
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
        if let Tool::Gesture(t) = &self.tool {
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
        let ws = self.ws();
        if let Ok(d) = ws.doc(&t.doc) {
            t.snap_targets = wall_snap_targets(&d.project, t.level_id);
        }
    }

    fn restart_tool(&mut self) {
        if matches!(self.tool, Tool::Wall(_)) {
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

    /// Poignées de l'objet sélectionné, s'il est seul et en a (S24.4/REQ-08 : ouvertures).
    pub fn selection_handles(&self) -> Vec<handles::Handle> {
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

    /// Poignée en cours de glissement.
    pub fn dragging(&self) -> Option<&handles::Drag> {
        self.drag.as_ref()
    }

    /// Relâche la poignée : un seul appel de sa commande, avec la valeur du champ déclaré.
    pub fn end_handle(&mut self) -> Result<Value, UiError> {
        let Some(drag) = self.drag.take() else {
            return Err(self.ui_error("no_handle", "app-no-project", json!({})));
        };
        let (command, input) = drag.release();
        self.execute(&command, input)
    }

    /// Pointeur dans la vue : sélection par clic, ou point de l'outil en cours (REQ-04).
    pub fn pointer(&mut self, event: Pointer) -> Result<(), UiError> {
        let px = match event {
            Pointer::Move(p) | Pointer::Click(p) => p,
        };
        let Some(world) = self.to_world(px) else {
            return Ok(());
        };
        self.cursor = Some(world);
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
        if matches!(event, Pointer::Click(_)) && self.opening_command().is_some() {
            self.update_opening_preview(Some(px), world);
            return self.place_opening();
        }
        match (&mut self.tool, event) {
            (Tool::Select, Pointer::Click(_)) => {
                let hit = self.pick(px);
                let doc = self.doc_or_err()?;
                let ids: Vec<ProjectId> = hit.into_iter().collect();
                self.execute(
                    "selection.set",
                    json!({ "doc": doc, "object_ids": ids, "mode": "replace" }),
                )?;
            }
            (Tool::Select | Tool::Apply(_), Pointer::Move(_)) => {}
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
                self.gesture_input(gesture::Input::Move(world), None)?;
                if self.opening_command().is_some() {
                    self.update_opening_preview(Some(px), world);
                }
            }
            (Tool::Gesture(t), Pointer::Click(_)) => {
                let host = t.host;
                let hit = self.pick(px);
                let host_hit = match host {
                    Some(h) => self.host_hit(px, world, h),
                    None => None,
                };
                self.gesture_input(gesture::Input::Click(world, host_hit), hit)?;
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
            let out = self.execute(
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
        let out = self.execute("library.place", input)?;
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

    /// Manipulation au clavier des objets sélectionnés (S14.4/REQ-07) : `Delete` (ou retour
    /// arrière) les supprime, `r` les tourne d'un quart de tour, les flèches les déplacent de
    /// [`NUDGE_MM`]. Rend faux si la touche ne les concerne pas.
    fn object_key(&mut self, key: &str) -> Result<bool, UiError> {
        let ids = self.selected_objects();
        if ids.is_empty() {
            return Ok(false);
        }
        let doc = self.doc_or_err()?;
        let (dx, dy) = match key {
            "Delete" | "Backspace" => {
                self.execute("object.delete", json!({ "doc": doc, "object_ids": ids }))?;
                return Ok(true);
            }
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
        if let Some(drag) = &mut self.drag {
            match key {
                "Enter" => return self.end_handle().map(|_| ()),
                "Escape" => self.drag = None,
                "Backspace" => drag.key(None),
                k => {
                    if let (Some(c), 1) = (k.chars().next(), k.chars().count()) {
                        drag.key(Some(c));
                    }
                }
            }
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
        if matches!(self.tool, Tool::Select) && self.object_key(key)? {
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
            Tool::Select | Tool::Place(_) | Tool::Apply(_) | Tool::Gesture(_) => Ok(()),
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
            self.execute(call.command, call.input)?;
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

    fn pick(&mut self, px: [f64; 2]) -> Option<ProjectId> {
        let frame = self.frame.take()?;
        let hit = self
            .renderer()
            .ok()
            .and_then(|r| interactive::pick(r, &frame, px));
        self.frame = Some(frame);
        hit
    }

    /// Image de la vue plan, sélection et aperçu de l'outil tracés par-dessus ; `None` sans
    /// projet.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn frame(&mut self) -> Result<Option<&Image>, UiError> {
        self.sync_tool();
        let Some(doc) = self.doc.clone() else {
            return Ok(None);
        };
        let viewport = self.viewport;
        let mut selection = self.selected_ids();
        selection.extend(self.hover.iter().copied());
        let preview = match &self.tool {
            Tool::Wall(t) => t.preview(),
            Tool::Place(t) => t.preview(),
            Tool::Gesture(t) => t.preview(),
            Tool::Select | Tool::Apply(_) => Vec::new(),
        };
        let ws = self.workspace.clone();
        let ws = ws.lock().unwrap_or_else(|e| e.into_inner());
        let renderer = self.renderer()?;
        let mut frame =
            interactive::plan_frame(renderer, &ws, &doc, PLAN_VIEW, viewport).map_err(|e| {
                UiError {
                    code: e.code.clone(),
                    message: e.code.clone(),
                    path: (!e.path.is_empty()).then(|| e.path.clone()),
                }
            })?;
        drop(ws);
        frame.draw_selection(&selection);
        if preview.len() >= 2 {
            frame.draw_preview(&preview);
        }
        if let Some((strokes, rgba)) = self.opening_strokes(frame.view.px_per_mm()) {
            frame.draw_strokes(&strokes, 2.0, rgba);
        }
        if matches!(self.tool, Tool::Select) {
            let k = frame.view.px_per_mm().max(1e-9);
            let marks: Vec<Vec<[f64; 2]>> = self
                .selection_handles()
                .iter()
                .map(|h| handles::marker(h, 5.0 / k))
                .collect();
            frame.draw_strokes(&marks, 2.0, interactive::selection_rgba());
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
        let selection = self.selected_ids();
        let preview = match &self.tool {
            Tool::Wall(t) => t.preview(),
            Tool::Place(t) => t.preview(),
            Tool::Gesture(t) => t.preview(),
            Tool::Select | Tool::Apply(_) => Vec::new(),
        };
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
            .unwrap_or_else(|| (Vec::new(), [0; 4]));
        let screen = |pts: &[[f64; 2]]| pts.iter().map(|p| frame.to_screen(*p)).collect();
        let overlay = Overlay {
            selection: frame
                .outlines(&selection)
                .iter()
                .map(|l| screen(l))
                .collect(),
            preview: if preview.len() >= 2 {
                screen(&preview)
            } else {
                Vec::new()
            },
            selection_rgba: interactive::selection_rgba(),
            preview_rgba: interactive::preview_rgba(),
            opening: opening.0.iter().map(|l| screen(l)).collect(),
            opening_rgba: opening.1,
        };
        self.frame = Some(frame);
        Ok(Some(overlay))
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
        let (fields, hidden): (Vec<_>, Vec<_>) = inspector::fields(&schema, &object["properties"])
            .into_iter()
            .partition(|f| {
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
        let input = inspector::update_input(&doc, &form, field, value);
        self.execute(&form.command, input)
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

    /// Résumé traduit d'une commande, pour le journal.
    fn command_summary(&self, command: &str) -> String {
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

    /// Objets surlignés par le survol du journal.
    pub fn hovered(&self) -> &[ProjectId] {
        &self.hover
    }

    /// Barre d'état.
    pub fn status(&self) -> Status {
        // Calculés avant la construction : le verrou pris pour le thème vit jusqu'à la fin de
        // l'expression.
        let phases = self.phases();
        let tool_state = match self.tool {
            Tool::Select => None,
            Tool::Wall(_) | Tool::Place(_) | Tool::Apply(_) | Tool::Gesture(_) => {
                self.created_state()
            }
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
                Tool::Select | Tool::Place(_) | Tool::Apply(_) => None,
            },
            assistants: self.assistants.load(Ordering::SeqCst),
            log_len: self.log_len(),
            history_len: self.history_len(),
            history_applied: self.history_applied(),
            mode: self.mode().name(),
            tools: plancraft_commands::mode::profile(self.mode()).tools,
            palette: palette::palette(&self.registry, self.mode()),
            theme: plancraft_commands::theme::current(&self.ws()).name(),
            command_bar,
            phases,
            tool_state,
            dropping: self.dropping,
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
            .with_observer(observer);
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

/// Textes de l'interface de la langue `lang` : clés `app-*`, `menu-*`, `inspector-*`,
/// `dialog-unsaved-*`, `tool-*`, `status-*`, `log-*`, `panel-library-*`, repli sur le français.
pub fn ui_strings(lang: &str) -> BTreeMap<String, String> {
    let mut out = plancraft_i18n::messages(plancraft_i18n::DEFAULT_LANG).unwrap_or_default();
    if let Some(m) = plancraft_i18n::messages(lang) {
        out.extend(m);
    }
    out.retain(|k, _| UI_PREFIXES.iter().any(|p| k.starts_with(p)));
    out
}
