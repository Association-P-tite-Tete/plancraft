//! Application de bureau PlanCraft (S14.1) : fenêtre Tauri 2, vue plan wgpu native au centre,
//! panneaux HTML (Svelte) autour. Toute la logique est dans `plancraft-desktop` ; cette coquille
//! relie la fenêtre, les menus, la souris et le clavier aux commandes du registre.
//!
//! Mode d'essai : `PLANCRAFT_SMOKE=<rapport.json>` écrit, après la première image, l'état de
//! l'application et le temps de démarrage, puis quitte (CI, REQ-02, REQ-03, REQ-09).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod export;
mod input;
mod layout;
#[cfg(target_os = "linux")]
mod linux;
mod menu;
mod reveal;
mod view;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use plancraft_commands::SystemEnv;
use plancraft_desktop::log::LogEntry;
use plancraft_desktop::{Desktop, UiError};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{Emitter, LogicalPosition, LogicalSize, Manager, WebviewBuilder, WebviewUrl};

use crate::layout::Layout;

/// Évènement envoyé aux panneaux quand l'état change.
pub const REFRESH: &str = "plancraft://refresh";
/// Évènement : la webview nommée prend le focus du clavier (S14.14).
pub const FOCUS_REGION: &str = "plancraft://focus-region";
/// Évènement : fichiers déposés sur le panneau latéral (S24.19/REQ-08).
pub const SIDE_DROP: &str = "plancraft://side-drop";
/// Libellé de la fenêtre principale.
pub const MAIN: &str = "main";
/// Fenêtre Préférences (S25.2).
pub const PREFS: &str = "preferences";
/// Panneaux (webviews enfants) et leur ancre dans `index.html`.
pub const PANELS: [&str; 6] = ["toolbar", "views", "rail", "side", "commandbar", "status"];

/// Panneau de l'écran d'accueil (S25.1).
const HOME: &str = "home";

/// État partagé par la boucle d'évènements, le fil de rendu et les panneaux.
pub struct Shell {
    desktop: Mutex<Desktop>,
    /// La vue plan doit être redessinée.
    pub dirty: AtomicBool,
    pub started: Instant,
    /// Textes de l'interface dans la langue en cours (refaits au changement de langue, S22.2).
    strings: Mutex<BTreeMap<String, String>>,
    /// Langue de [`Shell::strings`].
    shown_lang: Mutex<String>,
    smoke: Option<std::path::PathBuf>,
    app: Mutex<Option<tauri::AppHandle>>,
    /// Hauteur de la barre de menus dans la fenêtre (Linux), en pixels logiques × 100.
    menu_top: std::sync::atomic::AtomicU32,
    /// Hauteur du bandeau de proposition (S14.13), en pixels logiques × 100.
    band: std::sync::atomic::AtomicU32,
    /// Un projet est affiché : sinon l'écran d'accueil prend la place de la vue (S25.1/REQ-01).
    open: AtomicBool,
    /// Agrandissement du texte du système, × 100 (S14.14/REQ-06) ; 0 tant qu'il n'est pas mesuré.
    text_scale: std::sync::atomic::AtomicU32,
    /// Replace la fenêtre enfant de la vue (Linux) quand la disposition change.
    #[cfg(target_os = "linux")]
    place_view: Mutex<Option<Box<dyn Fn() + Send>>>,
}

impl Shell {
    pub fn desktop(&self) -> MutexGuard<'_, Desktop> {
        self.desktop.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Disposition de la fenêtre principale.
    pub fn layout(&self, window: &tauri::Window) -> Option<Layout> {
        let (s, k) = (window.inner_size().ok()?, window.scale_factor().ok()?);
        let top = f64::from(self.menu_top.load(Ordering::SeqCst)) / 100.0;
        let band = f64::from(self.band.load(Ordering::SeqCst)) / 100.0;
        let text = f64::from(self.text_scale.load(Ordering::SeqCst)) / 100.0;
        Some(
            Layout::new(s.width, s.height, k)
                .with_top(top)
                .with_text(text)
                .with_band(band),
        )
    }

    /// Replace la fenêtre enfant de la vue, sur le fil principal.
    #[cfg(target_os = "linux")]
    fn place_view(&self) {
        if let Some(place) = self
            .place_view
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            place();
        }
    }

    /// Texte de l'interface.
    pub fn t(&self, key: &str) -> String {
        self.strings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    /// Texte de l'interface avec ses valeurs (nom, date…).
    pub fn fill(&self, key: &str, values: &[(&str, &str)]) -> String {
        fill(&self.t(key), values)
    }

    /// Textes de l'interface dans la langue en cours.
    pub fn strings(&self) -> BTreeMap<String, String> {
        self.strings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Reprend la langue de l'interface si elle a changé (préférence, assistant) : textes des
    /// panneaux et menus refaits, sans redémarrer (S22.2/REQ-02).
    pub fn sync_language(&self) {
        let (lang, strings) = {
            let mut d = self.desktop();
            d.sync_language();
            (d.lang().to_owned(), d.strings())
        };
        {
            let mut shown = self.shown_lang.lock().unwrap_or_else(|e| e.into_inner());
            if *shown == lang {
                return;
            }
            *shown = lang;
        }
        *self.strings.lock().unwrap_or_else(|e| e.into_inner()) = strings;
        self.rebuild_menu();
        self.refresh();
    }

    /// Menus refaits : langue ou raccourci changé (S25.3/REQ-07).
    fn rebuild_menu(&self) {
        if let Some(app) = self.app.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if let Ok(menu) = menu::build(app, self) {
                let _ = app.set_menu(menu);
            }
        }
    }

    /// Redessine la vue et prévient les panneaux. Le bandeau de proposition (S14.13) apparaît,
    /// grandit ou disparaît : la vue et les panneaux sont replacés.
    pub fn refresh(&self) {
        // Notés sous le verrou du cœur : l'ordre des écritures est celui des changements.
        let moved = {
            let d = self.desktop();
            let open = d.doc().is_some();
            let band = (d.band_height() * 100.0) as u32;
            let switched = self.open.swap(open, Ordering::SeqCst) != open;
            self.band.swap(band, Ordering::SeqCst) != band || switched
        };
        self.dirty.store(true, Ordering::SeqCst);
        if let Some(app) = self.app.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let shell = handle.state::<Arc<Shell>>();
                // Relu au moment de l'appliquer : deux rafraîchissements croisés finissent sur le
                // dernier état.
                place_home(&handle, shell.open.load(Ordering::SeqCst));
                if moved {
                    if let Some(w) = handle.get_window(MAIN) {
                        place_panels(&shell, &w);
                        #[cfg(target_os = "linux")]
                        shell.place_view();
                    }
                    shell.dirty.store(true, Ordering::SeqCst);
                }
            });
            let _ = app.emit(REFRESH, ());
        }
    }

    /// Première image présentée : temps de démarrage ; en mode d'essai, rapport (après un délai
    /// laissé aux panneaux pour s'afficher) puis sortie.
    pub fn first_frame(self: &Arc<Self>, frame: Option<[u32; 2]>, at: Instant) {
        let startup_ms = at.duration_since(self.started).as_millis();
        eprintln!("plancraft : première image après {startup_ms} ms");
        let Some(path) = self.smoke.clone() else {
            return;
        };
        let shell = self.clone();
        std::thread::spawn(move || {
            let wait = std::env::var("PLANCRAFT_SMOKE_WAIT_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(3000);
            // Scénario piloté de l'extérieur : `<rapport>.ready` annonce la première image, le
            // script crée `<rapport>.go` quand il a fini (au plus 120 s), puis le rapport s'écrit.
            let marker = |ext: &str| {
                let mut p = path.clone().into_os_string();
                p.push(ext);
                std::path::PathBuf::from(p)
            };
            let _ = std::fs::write(marker(".ready"), startup_ms.to_string());
            std::thread::sleep(Duration::from_millis(wait));
            if std::env::var_os("PLANCRAFT_SMOKE_SCENARIO").is_some() {
                let go = marker(".go");
                let limit = Instant::now() + Duration::from_secs(120);
                while !go.exists() && Instant::now() < limit {
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
            let app = shell.app.lock().unwrap_or_else(|e| e.into_inner()).clone();
            // Les autres fenêtres de l'application, ouvertes comme par leur menu.
            if let (true, Some(app)) = (cfg!(target_os = "macos"), &app) {
                for action in ["compare_variants", "export", "prefs"] {
                    let app2 = app.clone();
                    let _ = app.run_on_main_thread(move || actions::run(&app2, action));
                }
                // Une machine d'essai lente met plusieurs secondes à les ouvrir (au plus 60 s).
                let limit = Instant::now() + Duration::from_secs(60);
                while app.windows().len() < 4 && Instant::now() < limit {
                    std::thread::sleep(Duration::from_millis(200));
                }
                // Le temps que leur page s'affiche, pour la capture.
                std::thread::sleep(Duration::from_millis(5000));
            }
            let title_bars: BTreeMap<String, Option<i64>> = app
                .iter()
                .flat_map(|app| app.windows())
                .map(|(label, w)| (label, title_bar(&w)))
                .collect();
            let report = {
                let mut d = shell.desktop();
                let log: Vec<String> = d.log_rows(0, 1000).into_iter().map(|e| e.command).collect();
                let scenario = std::env::var_os("PLANCRAFT_SMOKE_SCENARIO").is_some();
                let doc = d.status().doc;
                let view3d = d.execute("view.3d.get", json!({ "doc": doc })).ok();
                let openings = d.execute("opening.list", json!({ "doc": doc })).ok();
                json!({
                    "scenario": scenario,
                    "inspector": d.inspector().ok().flatten(),
                    "startup_ms": startup_ms,
                    "frame": frame,
                    "status": d.status(),
                    "levels": d.levels().ok(),
                    "view3d": view3d,
                    "openings": openings,
                    "log": log,
                    "lang": d.lang(),
                    "panels": PANELS,
                    "os": std::env::consts::OS,
                    "title_bars": title_bars,
                })
            };
            let _ = std::fs::write(
                &path,
                serde_json::to_vec_pretty(&report).unwrap_or_default(),
            );
            // Le temps d'une capture d'écran par le script d'essai.
            std::thread::sleep(Duration::from_millis(1500));
            if let Some(app) = shell.app.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                app.exit(0);
            }
        });
    }
}

type PanelWindow<'a> = tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>;

/// macOS : le contenu de la fenêtre commence sous la barre de titre, comme sur les autres
/// systèmes. Par défaut, Tauri l'étend dessous.
pub(crate) fn below_title_bar(builder: PanelWindow<'_>) -> PanelWindow<'_> {
    #[cfg(target_os = "macos")]
    let builder = builder.title_bar_style(tauri::TitleBarStyle::Transparent);
    builder
}

/// Hauteur de la fenêtre hors de son contenu (barre de titre), en pixels physiques.
fn title_bar(window: &tauri::Window) -> Option<i64> {
    let (outer, inner) = (window.outer_size().ok()?, window.inner_size().ok()?);
    Some(i64::from(outer.height) - i64::from(inner.height))
}

/// Erreur rendue aux panneaux (message traduit).
fn err(e: UiError) -> String {
    e.message
}

#[derive(Serialize)]
struct UiState {
    lang: String,
    strings: BTreeMap<String, String>,
    status: plancraft_desktop::Status,
    levels: Option<Value>,
    inspector: Option<plancraft_desktop::inspector::Form>,
    selection_count: usize,
    /// Empreinte de la sélection : les panneaux ne la relisent que si elle change.
    selection_key: String,
    /// Variantes du projet (S13.3/REQ-05), pour le sélecteur et la comparaison.
    variants: Option<Value>,
    /// « Remplacer partout » pour la sélection (S14.6).
    replace: Option<plancraft_desktop::replace::Options>,
    /// Panneaux déclarés visibles et leur disposition (S24.2).
    panels: Value,
    layout: Value,
    /// Onglets de vues de la zone de dessin (S24.3).
    views: Value,
    /// Éditeur de la feuille ouverte (S24.11).
    sheet_edit: Value,
    /// Page demandée au panneau Aide par F1 (S25.4).
    help: plancraft_desktop::help::HelpRequest,
    /// Proposition en attente et demande à l'assistant (S14.13).
    proposal: plancraft_desktop::proposal::BandState,
}

#[tauri::command]
fn ui_state(shell: tauri::State<'_, Arc<Shell>>) -> Result<UiState, String> {
    // Langue changée par l'assistant (pont MCP) : textes et menus refaits.
    shell.sync_language();
    let mut d = shell.desktop();
    // Outil choisi par un assistant (`tool.set`) : la barre de commande le suit (S14.10).
    d.sync_tool();
    let open = d.doc().is_some();
    let (selection_count, selection_key) = d.selection_state();
    Ok(UiState {
        lang: d.lang().to_owned(),
        strings: shell.strings(),
        status: d.status(),
        levels: if open { d.levels().ok() } else { None },
        inspector: if open {
            d.inspector().ok().flatten()
        } else {
            None
        },
        selection_count,
        selection_key,
        variants: if open { d.variants().ok() } else { None },
        replace: if open {
            d.replace_options().ok().flatten()
        } else {
            None
        },
        panels: d.panels().unwrap_or_default(),
        layout: d.layout().unwrap_or_default(),
        views: d.views_state(),
        sheet_edit: d.sheet_state(),
        help: d.help_state().clone(),
        proposal: d.proposal_state(),
    })
}

/// Ouvre ou ferme le champ de demande à l'assistant (S14.13).
#[tauri::command]
fn ui_open_ask(shell: tauri::State<'_, Arc<Shell>>, open: bool) {
    shell.desktop().open_ask(open);
    shell.refresh();
}

/// Envoie une demande à l'assistant (S14.13/REQ-07) ; la réponse arrive par rafraîchissement.
#[tauri::command]
fn ui_ask(shell: tauri::State<'_, Arc<Shell>>, text: String) -> Result<(), UiError> {
    let r = shell.desktop().ask(&text);
    shell.refresh();
    r
}

/// Valide la proposition montrée (S14.13/REQ-04).
#[tauri::command]
fn ui_apply_proposal(shell: tauri::State<'_, Arc<Shell>>, id: String) -> Result<Value, UiError> {
    let r = shell.desktop().apply_proposal(&id);
    shell.refresh();
    r
}

/// Rejette la proposition montrée (S14.13/REQ-06).
#[tauri::command]
fn ui_discard_proposal(shell: tauri::State<'_, Arc<Shell>>, id: String) -> Result<Value, UiError> {
    let r = shell.desktop().discard_proposal(&id);
    shell.refresh();
    r
}

/// Importe l'objet 3D déposé avec sa licence, ou y renonce (`null`).
#[tauri::command]
fn ui_import_model(shell: tauri::State<'_, Arc<Shell>>, answers: Value) -> Result<Value, UiError> {
    let r = shell.desktop().import_model(answers);
    shell.refresh();
    r
}

/// Change un paramètre d'une commande proposée (S14.13/REQ-05).
#[tauri::command]
fn ui_revise_proposal(
    shell: tauri::State<'_, Arc<Shell>>,
    id: String,
    step: usize,
    name: String,
    value: Value,
) -> Result<(), UiError> {
    let r = shell.desktop().revise_proposal(&id, step, &name, value);
    shell.refresh();
    r
}

/// F1 dans un panneau (S25.4/REQ-02) : aide de l'outil actif, sinon du panneau `panel` qui a
/// le focus, sinon le sommaire ; le panneau Aide est ouvert sur cette page.
#[tauri::command]
fn ui_help(
    shell: tauri::State<'_, Arc<Shell>>,
    panel: Option<String>,
) -> Result<plancraft_desktop::help::HelpRequest, String> {
    let r = shell.desktop().help(panel.as_deref()).map_err(err);
    shell.refresh();
    r
}

/// Lien d'un panneau, ouvert dans le navigateur du système : seules les pages du site du projet
/// (panneau Aide, S25.4/REQ-08) et celles du catalogue des fournisseurs de l'assistant (S14.25).
#[tauri::command]
fn ui_open_url(url: String) {
    let site = format!("{}/", plancraft_commands::help::ONLINE);
    if url.starts_with(&site) || plancraft_commands::assistant::is_link(&url) {
        actions::open_external(&url);
    }
}

/// Appel générique d'un panneau (S24.2/REQ-04) : une commande du registre, sa sortie JSON ou
/// l'erreur `{code, message}` traduite (REQ-06) ; une écriture prévient les panneaux (REQ-07).
#[tauri::command]
fn ui_call(
    shell: tauri::State<'_, Arc<Shell>>,
    command: String,
    args: Option<Value>,
) -> Result<Value, UiError> {
    let (out, writes) = {
        let mut d = shell.desktop();
        (
            d.ui_call(&command, args.unwrap_or(Value::Null)),
            d.writes(&command),
        )
    };
    if command.starts_with("keymap.") && writes && out.is_ok() {
        shell.rebuild_menu();
    }
    if writes {
        shell.refresh();
    }
    out
}

/// Tâche longue d'un panneau (S24.15) : la commande tourne sur une copie du projet, hors du fil
/// de l'interface ; son état se lit par `ui_task_status`.
#[tauri::command]
fn ui_task_start(
    shell: tauri::State<'_, Arc<Shell>>,
    command: String,
    args: Option<Value>,
) -> Result<plancraft_desktop::task::TaskStatus, UiError> {
    shell
        .desktop()
        .task_start(&command, args.unwrap_or(Value::Null))
}

#[tauri::command]
fn ui_task_status(shell: tauri::State<'_, Arc<Shell>>) -> plancraft_desktop::task::TaskStatus {
    let status = shell.desktop().task_status();
    if status.applied {
        shell.refresh();
    }
    status
}

#[tauri::command]
fn ui_task_cancel(shell: tauri::State<'_, Arc<Shell>>) {
    shell.desktop().task_cancel();
}

/// Pose d'une vue ou d'une nomenclature au prochain clic sur la feuille ouverte (S24.11).
#[tauri::command]
fn ui_sheet_place(
    shell: tauri::State<'_, Arc<Shell>>,
    kind: Option<String>,
    id: Option<String>,
) -> Result<(), UiError> {
    let r = shell
        .desktop()
        .sheet_place_ui(kind.as_deref(), id.as_deref());
    shell.refresh();
    r
}

/// Montre et édite une autre variante (S13.3/REQ-05).
#[tauri::command]
fn ui_switch_variant(
    shell: tauri::State<'_, Arc<Shell>>,
    variant_id: String,
) -> Result<(), String> {
    shell.desktop().switch_variant(&variant_id).map_err(err)?;
    shell.refresh();
    Ok(())
}

/// Indicateurs et plans de 2 à 4 variantes, pour la fenêtre de comparaison (S13.3/REQ-05).
#[tauri::command]
fn ui_compare_variants(
    shell: tauri::State<'_, Arc<Shell>>,
    variant_ids: Vec<String>,
    width: u32,
    height: u32,
) -> Result<Value, String> {
    shell
        .desktop()
        .compare_variants(&variant_ids, width, height)
        .map_err(err)
}

/// Outil pris dans un panneau ; le clavier passe à la vue, où l'outil lit ses touches (F et G
/// d'une porte, distance tapée, Échap) sans clic préalable.
#[tauri::command]
fn ui_set_tool(
    app: tauri::AppHandle,
    shell: tauri::State<'_, Arc<Shell>>,
    name: String,
    by_keyboard: Option<bool>,
) -> Result<(), String> {
    shell.desktop().set_tool(&name).map_err(err)?;
    // Par le relais clavier de la vue : sous Windows et macOS, la fenêtre ne reprend pas les touches
    // au panneau cliqué.
    give_focus(&app, "views", !by_keyboard.unwrap_or_default());
    shell.refresh();
    Ok(())
}

/// Paramètre de l'outil actif changé dans la barre de commande (S14.10/REQ-03, REQ-04).
#[tauri::command]
fn ui_set_tool_param(
    shell: tauri::State<'_, Arc<Shell>>,
    name: String,
    value: Value,
) -> Result<(), String> {
    let r = shell.desktop().set_tool_param(&name, value);
    shell.refresh();
    r.map_err(err)
}

/// Longueur tapée dans la barre de commande pendant un tracé (S14.10/REQ-05).
#[tauri::command]
fn ui_type_length(shell: tauri::State<'_, Arc<Shell>>, text: String) -> Result<(), String> {
    let r = shell.desktop().type_length(&text);
    shell.refresh();
    r.map_err(err)
}

/// Texte validé dans le champ en place (S24.10/REQ-09, REQ-12) ; le clavier revient à la vue.
#[tauri::command]
fn ui_annotation_text(
    app: tauri::AppHandle,
    shell: tauri::State<'_, Arc<Shell>>,
    text: String,
) -> Result<(), String> {
    let r = shell.desktop().annotation_text(&text);
    focus_view(&app);
    shell.refresh();
    r.map_err(err)
}

/// Champ de texte en place abandonné (Échap).
#[tauri::command]
fn ui_cancel_text(
    app: tauri::AppHandle,
    shell: tauri::State<'_, Arc<Shell>>,
) -> Result<(), String> {
    let r = shell.desktop().cancel_text();
    focus_view(&app);
    shell.refresh();
    r.map_err(err)
}

/// Clavier rendu à la fenêtre (vue plan) après une saisie dans un panneau.
fn focus_view(app: &tauri::AppHandle) {
    if let Some(w) = app.get_window(MAIN) {
        let _ = w.set_focus();
    }
    input::focus_view(app);
}

/// Outil exécuté d'un geste, bouton Appliquer de la barre de commande (plan de travail,
/// crédence, toiture).
#[tauri::command]
fn ui_apply_tool(shell: tauri::State<'_, Arc<Shell>>) -> Result<(), String> {
    let r = shell.desktop().apply_tool();
    shell.refresh();
    r.map_err(err)
}

/// Bascule simple / avancé (S14.3/REQ-01), sans recharger la fenêtre.
#[tauri::command]
fn ui_set_mode(shell: tauri::State<'_, Arc<Shell>>, mode: String) -> Result<(), String> {
    shell.desktop().set_mode(&mode).map_err(err)?;
    shell.refresh();
    Ok(())
}

#[tauri::command]
fn ui_set_level(shell: tauri::State<'_, Arc<Shell>>, level_id: String) -> Result<(), String> {
    shell.desktop().choose_level(&level_id).map_err(err)?;
    shell.refresh();
    Ok(())
}

/// Phase montrée par la vue plan, depuis la légende (S14.12/REQ-04).
#[tauri::command]
fn ui_set_view_phase(
    shell: tauri::State<'_, Arc<Shell>>,
    phase: Option<String>,
) -> Result<(), String> {
    let r = shell.desktop().set_view_phase(phase.as_deref()).map(|_| ());
    shell.refresh();
    r.map_err(err)
}

/// Fichiers déposés sur le panneau latéral et qu'aucun panneau n'a pris (S24.19) : ouverts ou
/// importés, comme ailleurs dans la fenêtre (S25.9/REQ-07).
#[tauri::command]
fn ui_open_dropped(app: tauri::AppHandle, paths: Vec<std::path::PathBuf>) {
    input::open_dropped(&app, &paths);
}

#[tauri::command]
fn ui_set_property(
    shell: tauri::State<'_, Arc<Shell>>,
    field: String,
    value: Value,
) -> Result<(), String> {
    let r = shell.desktop().set_property(&field, value).map(|_| ());
    shell.refresh();
    r.map_err(err)
}

#[tauri::command]
fn ui_log_rows(shell: tauri::State<'_, Arc<Shell>>, from: usize, to: usize) -> Vec<LogEntry> {
    shell.desktop().log_rows(from, to)
}

/// Lignes du journal des opérations, la plus récente en tête (S14.11).
#[tauri::command]
fn ui_journal_rows(
    shell: tauri::State<'_, Arc<Shell>>,
    from: usize,
    to: usize,
) -> Vec<plancraft_desktop::journal::JournalRow> {
    shell.desktop().journal_rows(from, to)
}

/// « Revenir ici » : annule les opérations plus récentes que `op_id` (S14.11/REQ-04).
#[tauri::command]
fn ui_undo_to(shell: tauri::State<'_, Arc<Shell>>, op_id: String) -> Result<(), String> {
    let r = shell.desktop().undo_to(&op_id).map(|_| ());
    shell.refresh();
    r.map_err(err)
}

/// Survol d'une opération du journal : ses objets sont surlignés dans la vue (S14.11/REQ-06).
#[tauri::command]
fn ui_hover_op(shell: tauri::State<'_, Arc<Shell>>, op_id: Option<String>) {
    shell.desktop().hover_op(op_id.as_deref());
    shell.dirty.store(true, Ordering::SeqCst);
}

/// Survol d'un circuit du panneau Tableau : ses appareils sont surlignés (S24.8/REQ-13).
#[tauri::command]
fn ui_hover_ids(shell: tauri::State<'_, Arc<Shell>>, ids: Vec<plancraft_model::ProjectId>) {
    shell.desktop().hover_ids(ids);
    shell.dirty.store(true, Ordering::SeqCst);
}

/// Catalogue de la bibliothèque pour le panneau (S14.4) : une catégorie, ou une recherche.
#[tauri::command]
fn ui_library(
    shell: tauri::State<'_, Arc<Shell>>,
    query: Option<String>,
    category: Option<String>,
) -> Result<Value, String> {
    shell
        .desktop()
        .library(query.as_deref(), category.as_deref())
        .map_err(err)
}

/// Vignette en volume d'un objet (S14.21), pour le panneau Bibliothèque.
#[tauri::command]
fn ui_thumbnail(
    shell: tauri::State<'_, Arc<Shell>>,
    item_id: String,
    size: u32,
) -> Result<Value, String> {
    shell.desktop().thumbnail(&item_id, size).map_err(err)
}

/// Blocs de la bibliothèque de l'utilisateur (S14.5).
#[tauri::command]
fn ui_blocks(shell: tauri::State<'_, Arc<Shell>>) -> Result<Value, String> {
    shell.desktop().blocks().map_err(err)
}

/// Enregistre la sélection comme bloc (S14.5).
#[tauri::command]
fn ui_save_block(shell: tauri::State<'_, Arc<Shell>>, name: String) -> Result<Value, String> {
    let r = shell.desktop().save_block(&name);
    shell.refresh();
    r.map_err(err)
}

/// Remplace le modèle de la sélection partout dans la portée choisie (S14.6).
#[tauri::command]
fn ui_replace_all(
    shell: tauri::State<'_, Arc<Shell>>,
    target: String,
    scope: String,
) -> Result<Value, String> {
    let r = shell.desktop().replace_all(&target, &scope);
    shell.refresh();
    r.map_err(err)
}

/// Écran d'accueil (S25.1) : récents, gabarits, pays et valeurs par défaut de l'assistant.
#[tauri::command]
fn ui_home(shell: tauri::State<'_, Arc<Shell>>) -> Result<Value, String> {
    shell.desktop().home().map_err(err)
}

/// Crée le projet de l'assistant (REQ-09).
#[tauri::command]
fn ui_create_project(
    shell: tauri::State<'_, Arc<Shell>>,
    answers: Value,
) -> Result<String, String> {
    let r = shell.desktop().create_project(answers);
    shell.refresh();
    r.map_err(err)
}

/// Retire un récent (REQ-05).
#[tauri::command]
fn ui_forget_recent(shell: tauri::State<'_, Arc<Shell>>, path: String) -> Result<Value, String> {
    let r = shell.desktop().forget_recent(&path);
    shell.refresh();
    r.map_err(err)
}

/// Ouvre un récent (REQ-02), comme un fichier passé en argument.
#[tauri::command]
fn ui_open_recent(app: tauri::AppHandle, path: String) {
    actions::open_path(&app, &path);
}

/// Ouvre un travail mis de côté (S25.10), après la question si le projet affiché est modifié.
#[tauri::command]
fn ui_open_kept(app: tauri::AppHandle, project_id: String, archive_id: String) {
    actions::open_kept(&app, project_id, archive_id);
}

/// Fenêtre Préférences (S25.2) : schéma, groupes et valeurs.
#[tauri::command]
fn ui_prefs(shell: tauri::State<'_, Arc<Shell>>) -> Result<Value, String> {
    shell.desktop().prefs().map_err(err)
}

/// Règle une préférence ; la langue s'applique tout de suite (REQ-11).
#[tauri::command]
fn ui_set_pref(
    shell: tauri::State<'_, Arc<Shell>>,
    key: String,
    value: Value,
) -> Result<(), String> {
    let r = shell.desktop().set_pref(&key, value);
    shell.sync_language();
    shell.refresh();
    r.map_err(err)
}

/// Rétablit les valeurs par défaut d'un groupe.
#[tauri::command]
fn ui_reset_prefs(shell: tauri::State<'_, Arc<Shell>>, keys: Vec<String>) -> Result<(), String> {
    let r = shell.desktop().reset_prefs(&keys);
    shell.sync_language();
    shell.refresh();
    r.map_err(err)
}

#[tauri::command]
fn ui_export_dialog(
    shell: tauri::State<'_, Arc<Shell>>,
) -> Result<plancraft_desktop::export::ExportDialog, UiError> {
    shell.desktop().export_dialog()
}

#[tauri::command]
fn ui_export_status(
    shell: tauri::State<'_, Arc<Shell>>,
) -> plancraft_desktop::export::ExportStatus {
    shell.desktop().export_status()
}

#[tauri::command]
fn ui_export_cancel(shell: tauri::State<'_, Arc<Shell>>) {
    shell.desktop().export_cancel();
}

#[tauri::command]
async fn ui_export(
    app: tauri::AppHandle,
    request: Value,
) -> Result<Option<plancraft_desktop::export::ExportStatus>, UiError> {
    export::start(&app, request).await
}

#[tauri::command]
async fn ui_print(app: tauri::AppHandle, sheet_ids: Option<Vec<String>>) -> Result<bool, UiError> {
    export::print(&app, sheet_ids)
}

/// Montre un fichier écrit par PlanCraft depuis son ouverture dans le gestionnaire de fichiers du système, sélectionné. Hors du fil de
/// la fenêtre : le gestionnaire peut mettre du temps à répondre.
#[tauri::command]
async fn ui_reveal(shell: tauri::State<'_, Arc<Shell>>, path: String) -> Result<(), UiError> {
    let (written, missing) = {
        let d = shell.desktop();
        (d.wrote(&path), d.missing_file(&path))
    };
    if !written {
        return Err(missing);
    }
    reveal::reveal(&path).map_err(|_| missing)
}

#[tauri::command]
fn ui_close_dialog(window: tauri::Window) {
    let _ = window.close();
}

#[tauri::command]
fn ui_action(app: tauri::AppHandle, name: String) {
    actions::run(&app, &name);
}

/// Fichiers passés en argument (double-clic, « Ouvrir avec » sous Windows et Linux) : chaque
/// argument qui nomme un fichier existant, rendu absolu depuis `cwd` (S25.9/REQ-02).
fn file_arguments(args: &[String], cwd: &std::path::Path) -> Vec<String> {
    args.iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .map(|a| cwd.join(a))
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// Touche passée à la vue de dessin par le relais clavier d'un panneau (S14.14/REQ-01).
#[tauri::command]
fn ui_key(shell: tauri::State<'_, Arc<Shell>>, key: String) -> Result<(), String> {
    let r = shell.desktop().key(&key);
    shell.refresh();
    r.map_err(err)
}

/// Zones de la fenêtre dans l'ordre de F6 : rail et palette, vue (son relais clavier est dans la
/// barre des onglets), barre de commande, panneaux, barre d'état, barre du haut.
const REGIONS: [&str; 6] = ["rail", "views", "commandbar", "side", "status", "toolbar"];

/// Zone suivante après `from`, ou la précédente (`back`).
fn next_region(from: &str, back: bool) -> &'static str {
    let n = REGIONS.len();
    match REGIONS.iter().position(|r| *r == from) {
        Some(i) => REGIONS[(i + if back { n - 1 } else { 1 }) % n],
        None if back => REGIONS[n - 1],
        None => REGIONS[0],
    }
}

/// Donne le focus du clavier à la zone suivante de la fenêtre (F6, S14.14/REQ-01).
pub fn focus_region(app: &tauri::AppHandle, from: &str, back: bool) {
    focus_on(app, next_region(from, back));
}

/// Donne le focus du clavier à la zone `to` ; pour `views`, à la vue de dessin par son relais.
pub fn focus_on(app: &tauri::AppHandle, to: &str) {
    give_focus(app, to, false);
}

/// `quiet` : focus venu d'un clic de souris, que la zone ne signale pas.
fn give_focus(app: &tauri::AppHandle, to: &str, quiet: bool) {
    let Some(w) = app
        .get_window(MAIN)
        .and_then(|window| window.get_webview(to))
    else {
        return;
    };
    if let Err(e) = w.set_focus() {
        eprintln!("plancraft : focus de la zone {to} : {e}");
    }
    let _ = app.emit(FOCUS_REGION, json!({ "to": to, "quiet": quiet }));
}

#[tauri::command]
fn ui_focus_region(app: tauri::AppHandle, from: String, back: bool) {
    focus_region(&app, &from, back);
}

/// Agrandissement du texte mesuré par un panneau (S14.14/REQ-06) : `pixels` = pixels physiques
/// par pixel de style × taille du texte rapportée à la taille normale. Bandes et panneaux suivent.
#[tauri::command]
fn ui_text_scale(app: tauri::AppHandle, shell: tauri::State<'_, Arc<Shell>>, pixels: f64) {
    let Some(window) = app.get_window(MAIN) else {
        return;
    };
    let text = pixels / window.scale_factor().unwrap_or(1.0);
    if !text.is_finite() {
        return;
    }
    let value = (text.clamp(1.0, layout::TEXT_MAX) * 100.0).round() as u32;
    if shell.text_scale.swap(value, Ordering::SeqCst) != value {
        place_panels(&shell, &window);
        #[cfg(target_os = "linux")]
        shell.place_view();
        shell.dirty.store(true, Ordering::SeqCst);
    }
}

/// Écran d'accueil (S25.1/REQ-01) : montré à la place de la vue plan quand aucun projet n'est
/// ouvert.
fn place_home(app: &tauri::AppHandle, open: bool) {
    if let Some(w) = app.get_webview(HOME) {
        let _ = if open { w.hide() } else { w.show() };
    }
}

/// Place les panneaux autour de la vue.
fn place_panels(shell: &Shell, window: &tauri::Window) {
    let Some(l) = shell.layout(window) else {
        return;
    };
    for (label, r) in [
        ("toolbar", l.toolbar()),
        ("views", l.views()),
        ("rail", l.rail()),
        ("side", l.side()),
        ("commandbar", l.commandbar()),
        ("status", l.status()),
        (HOME, l.view()),
    ] {
        if let Some(w) = window.get_webview(label) {
            let _ = w.set_position(LogicalPosition::new(r[0], r[1]));
            let _ = w.set_size(LogicalSize::new(r[2], r[3]));
        }
    }
}

fn main() {
    let started = Instant::now();
    // Rapport d'incident local en cas de panne (S25.10/REQ-06) : écrit dans le stockage de
    // l'application, jamais envoyé.
    if let Some(dir) = SystemEnv::default_data_dir() {
        plancraft_commands::recovery::install_panic_hook(dir, env!("CARGO_PKG_VERSION"), None);
    }
    let env = Arc::new(SystemEnv::new());
    // Langue du système négociée parmi les langues livrées, sauf langue gardée (S22.2/REQ-01).
    let desktop = Desktop::new(env, &sys_locale::get_locale().unwrap_or_default());
    let (strings, shown_lang) = (desktop.strings(), desktop.lang().to_owned());
    let shell = Arc::new(Shell {
        desktop: Mutex::new(desktop),
        dirty: AtomicBool::new(true),
        started,
        strings: Mutex::new(strings),
        shown_lang: Mutex::new(shown_lang),
        smoke: std::env::var_os("PLANCRAFT_SMOKE").map(Into::into),
        app: Mutex::new(None),
        menu_top: Default::default(),
        band: Default::default(),
        open: Default::default(),
        text_scale: Default::default(),
        #[cfg(target_os = "linux")]
        place_view: Mutex::new(None),
    });
    // Pont `mcp --connect` (REQ-14) sur son propre moteur tokio.
    let runtime = tokio::runtime::Runtime::new().expect("moteur tokio");
    let bridge = match shell.desktop().start_bridge(runtime.handle()) {
        Ok(b) => Some(b),
        Err(e) => {
            eprintln!("pont mcp --connect indisponible : {}", e.message);
            None
        }
    };

    let setup_shell = shell.clone();
    let app = tauri::Builder::default()
        // Instance unique (S25.9/REQ-03) : un second lancement passe ses fichiers à la fenêtre
        // déjà ouverte puis s'arrête. Enregistrée en premier, comme le demande le greffon.
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            if let Some(w) = app.get_window(MAIN) {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            for path in file_arguments(&args, std::path::Path::new(&cwd)) {
                actions::open_path(app, &path);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(shell.clone())
        .invoke_handler(tauri::generate_handler![
            ui_state,
            ui_set_tool,
            ui_set_tool_param,
            ui_type_length,
            ui_apply_tool,
            ui_annotation_text,
            ui_cancel_text,
            ui_set_mode,
            ui_set_level,
            ui_set_view_phase,
            ui_open_dropped,
            ui_set_property,
            ui_log_rows,
            ui_journal_rows,
            ui_undo_to,
            ui_hover_op,
            ui_hover_ids,
            ui_library,
            ui_thumbnail,
            ui_blocks,
            ui_save_block,
            ui_switch_variant,
            ui_compare_variants,
            ui_replace_all,
            ui_home,
            ui_create_project,
            ui_forget_recent,
            ui_open_recent,
            ui_open_kept,
            ui_prefs,
            ui_set_pref,
            ui_reset_prefs,
            ui_action,
            ui_call,
            ui_task_start,
            ui_task_status,
            ui_task_cancel,
            ui_export_dialog,
            ui_export,
            ui_export_status,
            ui_export_cancel,
            ui_print,
            ui_reveal,
            ui_close_dialog,
            ui_help,
            ui_open_url,
            ui_sheet_place,
            ui_open_ask,
            ui_ask,
            ui_apply_proposal,
            ui_discard_proposal,
            ui_revise_proposal,
            ui_import_model,
            ui_key,
            ui_focus_region,
            ui_text_scale
        ])
        .setup(move |app| {
            let shell = setup_shell.clone();
            *shell.app.lock().unwrap_or_else(|e| e.into_inner()) = Some(app.handle().clone());
            // Fichier donné sans dossier : dans les documents, pas là où l'application a été lancée.
            let paths = app.path();
            if let Ok(dir) = paths.document_dir().or_else(|_| paths.home_dir()) {
                shell.desktop().set_files_dir(dir);
            }
            app.wry_plugin(input::Input::new(shell.clone(), app.handle().clone()));
            let menu = menu::build(app.handle(), &shell)?;
            app.set_menu(menu)?;
            app.on_menu_event(|app, event| actions::run(app, event.id().as_ref()));

            let window = tauri::window::WindowBuilder::new(app, MAIN)
                .title(shell.t("app-title"))
                .inner_size(1280.0, 800.0)
                .min_inner_size(720.0, 480.0);
            // macOS : par défaut, Tauri étend le contenu sous la barre de titre, qui couvrait alors
            // la barre d'outils. Avec ce style, le contenu commence sous elle.
            #[cfg(target_os = "macos")]
            let window = window.title_bar_style(tauri::TitleBarStyle::Transparent);
            let window = window.build()?;
            // Thème du système (S14.7) : résout le thème `system` de `theme.get`.
            if let Ok(theme) = window.theme() {
                shell.desktop().set_system_dark(theme == tauri::Theme::Dark);
            }
            // Linux : la barre de menus GTK est dans la fenêtre, au-dessus des panneaux.
            #[cfg(target_os = "linux")]
            {
                use gtk::prelude::*;
                let vbox = window.default_vbox()?;
                let menu = vbox
                    .children()
                    .into_iter()
                    .find(|c| c.is::<gtk::MenuBar>())
                    .map(|m| m.preferred_height().1)
                    .unwrap_or(0);
                shell
                    .menu_top
                    .store((menu.max(0) as u32) * 100, Ordering::SeqCst);
                linux::keep_arrows(&window)?;
            }
            let l = shell.layout(&window).expect("taille de la fenêtre");
            for (label, r) in [
                ("toolbar", l.toolbar()),
                ("views", l.views()),
                ("rail", l.rail()),
                ("side", l.side()),
                ("commandbar", l.commandbar()),
                ("status", l.status()),
            ] {
                let panel = window.add_child(
                    WebviewBuilder::new(
                        label,
                        WebviewUrl::App(format!("index.html#{label}").into()),
                    ),
                    LogicalPosition::new(r[0], r[1]),
                    LogicalSize::new(r[2], r[3]),
                )?;
                // Fichier déposé sur un panneau : ouvert (REQ-03).
                let app2 = app.handle().clone();
                panel.on_webview_event(move |ev| {
                    if let tauri::WebviewEvent::DragDrop(d) = ev {
                        input::dropped_on(&app2, label, d);
                    }
                });
            }

            #[cfg(target_os = "linux")]
            let target = {
                let v = l.view_in_window();
                let rect = |v: [f64; 4]| [v[0] as i32, v[1] as i32, v[2] as i32, v[3] as i32];
                let child = linux::ChildView::create(&window, rect(v))?;
                let target = view::Target::X11 {
                    xid: child.xid,
                    display: child.display,
                };
                let (w, s) = (window.clone(), Arc::downgrade(&shell));
                *shell.place_view.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(Box::new(move || {
                        let Some(s) = s.upgrade() else { return };
                        let Some(l) = s.layout(&w) else { return };
                        let mut v = l.view_in_window();
                        // Cette fenêtre enfant passe devant toutes les pages : sans projet, elle
                        // sort du cadre pour laisser voir l'écran d'accueil.
                        if !s.open.load(Ordering::SeqCst) {
                            v[0] = -v[2] - 1.0;
                        }
                        child.place(rect(v));
                    }));
                let s = shell.clone();
                window.on_window_event(move |ev| {
                    if let tauri::WindowEvent::Resized(_)
                    | tauri::WindowEvent::ScaleFactorChanged { .. } = ev
                    {
                        s.place_view();
                    }
                });
                target
            };
            #[cfg(not(target_os = "linux"))]
            let target = view::Target::Window;

            let (w, s) = (window.clone(), shell.clone());
            let app_handle = app.handle().clone();
            window.on_window_event(move |ev| match ev {
                tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. } => {
                    place_panels(&s, &w);
                    s.dirty.store(true, Ordering::SeqCst);
                }
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    // Projet modifié : Enregistrer, Ne pas enregistrer, Annuler (REQ-12).
                    api.prevent_close();
                    actions::run(&app_handle, "quit");
                }
                tauri::WindowEvent::DragDrop(ev) => input::dropped(&app_handle, ev),
                _ => {}
            });
            // Écran d'accueil par-dessus la vue (S25.1), créé après elle pour rester devant ;
            // masqué dès qu'un projet est ouvert.
            let v = l.view();
            window.add_child(
                WebviewBuilder::new(HOME, WebviewUrl::App(format!("index.html#{HOME}").into())),
                LogicalPosition::new(v[0], v[1]),
                LogicalSize::new(v[2], v[3]),
            )?;
            #[cfg(target_os = "linux")]
            shell.place_view();
            view::start(shell.clone(), window, target);

            // Marque de session posée ; après un arrêt non propre, rapport d'incident et
            // reprise des récupérations proposés (S25.10).
            let unclean = shell.desktop().begin_session();
            actions::offer_recovery(app.handle(), unclean);
            // Fichiers passés en argument (double-clic sous Windows et Linux).
            let args: Vec<String> = std::env::args().collect();
            let cwd = std::env::current_dir().unwrap_or_default();
            for path in file_arguments(&args, &cwd) {
                actions::open_path(app.handle(), &path);
            }
            // Changements faits par l'assistant : vue et panneaux suivent.
            let (s, counter) = (shell.clone(), shell.desktop().generation_counter());
            std::thread::spawn(move || {
                let mut seen = counter.load(Ordering::SeqCst);
                loop {
                    std::thread::sleep(Duration::from_millis(150));
                    let now = counter.load(Ordering::SeqCst);
                    if now != seen {
                        seen = now;
                        s.desktop().sync_doc();
                        s.refresh();
                    }
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("construction de l'application");

    let mut bridge = bridge;
    app.run(move |app, event| {
        if let tauri::RunEvent::Exit = event {
            // Fermeture normale : marque de session retirée (S25.10/REQ-02).
            shell.desktop().end_session();
            // Fichier du pont retiré : `mcp --connect` sait qu'aucune application n'est ouverte.
            if let Some(b) = bridge.take() {
                shell.desktop().stop_bridge(b);
            }
        }
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = &event {
            for url in urls {
                if let Ok(path) = url.to_file_path() {
                    actions::open_path(app, &path.to_string_lossy());
                }
            }
        }
        let _ = app;
    });
    drop(runtime);
}

/// Met `values` à la place des variables de `text`, que le catalogue écrit `{ $nom }` ou `{$nom}`.
fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let value = after.split_once('}').and_then(|(name, next)| {
            let name = name.trim().strip_prefix('$')?;
            let (_, v) = values.iter().find(|(n, _)| *n == name)?;
            Some((*v, next))
        });
        match value {
            Some((v, next)) => {
                out.push_str(v);
                rest = next;
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Aucune variable « {$… » ne reste dans un texte affiché : les appels à `t` ne lisent que des
    /// textes sans variable, ceux à `fill` donnent toutes les valeurs.
    #[test]
    fn textes_affiches_sans_variable() {
        let sources = [
            include_str!("main.rs"),
            include_str!("actions.rs"),
            include_str!("menu.rs"),
            include_str!("input.rs"),
        ];
        let keys = |call: &'static str| {
            sources
                .iter()
                .map(|s| s.split("mod tests {").next().unwrap_or_default())
                .flat_map(move |s| s.split(call).skip(1))
                .filter_map(|r| {
                    let r = r.trim_start().strip_prefix('"')?;
                    let (key, args) = r.split_once('"')?;
                    Some((key, args.split_once(';').map_or(args, |(a, _)| a)))
                })
                .collect::<Vec<_>>()
        };
        let filled = keys(".fill(");
        assert!(filled.len() >= 4, "{filled:?}");
        for lang in ["fr", "en"] {
            let texts = plancraft_commands::i18n::messages(lang).unwrap();
            for (key, _) in keys(".t(") {
                let text = texts.get(key).map_or("", String::as_str);
                assert!(!text.contains('$'), "{lang}, {key} : {text}");
            }
            for (key, args) in &filled {
                let names: Vec<(&str, &str)> = args
                    .split("(\"")
                    .skip(1)
                    .filter_map(|a| Some((a.split_once('"')?.0, "VALEUR")))
                    .collect();
                let text = super::fill(&texts[*key], &names);
                assert!(!text.contains('$'), "{lang}, {key} : {text}");
                assert!(text.contains("VALEUR"), "{lang}, {key} : {text}");
            }
        }
        assert_eq!(
            super::fill("{ $a } et {$b}, { $c }", &[("a", "{$b}"), ("b", "2")]),
            "{$b} et 2, { $c }"
        );
    }

    #[test]
    fn s14_14_f6_parcourt_toutes_les_zones() {
        let mut seen = vec![next_region("", false)];
        while seen.len() < REGIONS.len() {
            seen.push(next_region(seen[seen.len() - 1], false));
        }
        assert_eq!(seen, REGIONS);
        assert_eq!(next_region("toolbar", false), "rail");
        assert_eq!(next_region("rail", true), "toolbar");
        assert!(REGIONS.iter().all(|r| PANELS.contains(r)));
    }
}
