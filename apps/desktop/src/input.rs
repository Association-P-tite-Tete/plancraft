//! Saisie de la vue plan (spike S00.7, condition 1) : Tauri ne transmet ni souris ni clavier de
//! la fenêtre ; ils sont lus dans la boucle de tao par un greffon wry (API instable).
//!
//! - Clic gauche (sans glisser) : point de l'outil, ou sélection (REQ-04, REQ-07) ; avec Maj, il
//!   ajoute à la sélection ou en retire. Glisser : rectangle de sélection ou poignée (S24.17).
//! - Glisser avec le bouton du milieu ou le bouton droit : déplace la vue ; clic droit : menu
//!   contextuel de la sélection (S24.17).
//! - Ctrl+C, Ctrl+V, Ctrl+D : copier, coller au curseur, dupliquer (S24.17).
//! - Molette : zoom autour du pointeur.
//! - Clavier : longueur tapée, Entrée, Échap, Retour arrière pour l'outil en cours ; objets
//!   sélectionnés : Suppr, `r` (quart de tour) et flèches (S14.4).
//! - Ctrl+Tab, Ctrl+\\ : onglet de vue suivant, partager (S24.3) ; Ctrl+W est lu par le menu.
//! - F6, Maj+F6 : focus à la zone suivante ou précédente de la fenêtre (S14.14).
//! - Fichier déposé sur la fenêtre : ouvert (REQ-03).

use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use plancraft_desktop::touch::{Contact, ContactKind, ContactPhase};
use plancraft_desktop::Pointer;
use tauri::{AppHandle, DragDropEvent, Emitter, Manager};
use tauri_runtime_wry::tao::event::{
    ElementState, Event, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent as TaoEvent,
};
use tauri_runtime_wry::tao::keyboard::Key;
use tauri_runtime_wry::tao::window::WindowId;

use crate::layout::Layout;
use crate::Shell;

/// Déplacement (pixels) au-delà duquel un appui gauche n'est plus un clic.
const CLICK_SLOP: f64 = 4.0;
/// Délai entre les deux clics d'un double-clic.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// Facteur de zoom d'un cran de molette.
const WHEEL_STEP: f64 = 1.15;
/// Intervalle minimal entre deux rafraîchissements des panneaux pendant un mouvement.
const MOVE_REFRESH: Duration = Duration::from_millis(80);

#[derive(Default)]
struct State {
    cursor: [f64; 2],
    left_down: bool,
    pan_from: Option<[f64; 2]>,
    /// Appui du bouton droit : relâché au même endroit, il ouvre le menu contextuel (S24.17).
    right_down: Option<[f64; 2]>,
    /// Touche Maj enfoncée (S24.17).
    shift: bool,
    last_refresh: Option<Instant>,
    /// Dernier clic (instant, position), pour reconnaître un double-clic (S24.10/REQ-12).
    last_click: Option<(Instant, [f64; 2])>,
    /// Touche Ctrl (Cmd sur macOS) enfoncée : raccourcis des onglets de vues (S24.3).
    ctrl: bool,
    /// Touche Alt enfoncée : une lettre avec Alt appartient aux menus, pas aux outils.
    alt: bool,
}

impl State {
    /// Suit les touches Ctrl, Maj et Alt.
    fn track_modifiers(&mut self, event: &TaoEvent) {
        match event {
            // La fenêtre perd le focus : les touches relâchées ailleurs ne lui seront pas annoncées
            // (Alt+Tab garde le relâchement d'Alt pour le gestionnaire de fenêtres).
            TaoEvent::Focused(false) => {
                self.ctrl = false;
                self.shift = false;
                self.alt = false;
            }
            TaoEvent::ModifiersChanged(m) => {
                self.ctrl = m.control_key() || m.super_key();
                self.shift = m.shift_key();
                self.alt = m.alt_key();
            }
            TaoEvent::KeyboardInput { event: k, .. } if k.logical_key == Key::Alt => {
                self.alt = k.state == ElementState::Pressed;
            }
            _ => {}
        }
    }
}

/// Greffon de la boucle tao.
pub struct Input {
    shell: Arc<Shell>,
    app: AppHandle,
}

impl Input {
    pub fn new(shell: Arc<Shell>, app: AppHandle) -> Self {
        Self { shell, app }
    }
}

pub struct InputPlugin {
    shell: Arc<Shell>,
    app: AppHandle,
    state: Mutex<State>,
    /// Fenêtre principale : la première créée, donc la première qui donne un évènement.
    main: OnceLock<WindowId>,
}

type T = tauri::EventLoopMessage;

impl tauri_runtime_wry::PluginBuilder<T> for Input {
    type Plugin = InputPlugin;
    fn build(self, _: tauri_runtime_wry::Context<T>) -> InputPlugin {
        InputPlugin {
            shell: self.shell,
            app: self.app,
            state: Mutex::default(),
            main: OnceLock::new(),
        }
    }
}

impl InputPlugin {
    fn layout(&self) -> Option<Layout> {
        let w = self.app.get_window(crate::MAIN)?;
        self.shell.layout(&w)
    }

    fn report(&self, r: Result<(), plancraft_desktop::UiError>) {
        if let Err(e) = r {
            crate::actions::show_error(&self.app, &e);
        }
    }

    /// Menu contextuel natif de la sélection (S24.17/REQ-11), sous le pointeur. Il s'ouvre après
    /// l'évènement en cours : sa boucle modale (Windows) ne doit pas s'imbriquer dans celui-ci.
    fn context_menu(&self, view: [f64; 2]) {
        let lang = self.shell.desktop().lang().to_owned();
        let entries = match self.shell.desktop().context_menu(view) {
            Ok(entries) => entries,
            Err(e) => return self.report(Err(e)),
        };
        self.shell.refresh();
        if entries.is_empty() {
            return;
        }
        let app = self.app.clone();
        std::thread::spawn(move || {
            let (Some(w), Ok(menu)) = (
                app.get_window(crate::MAIN),
                crate::menu::context(&app, &entries, &lang),
            ) else {
                return;
            };
            if let Err(e) = w.popup_menu(&menu) {
                eprintln!("plancraft : menu contextuel : {e}");
            }
        });
    }
}

impl tauri_runtime_wry::Plugin<T> for InputPlugin {
    fn on_event(
        &mut self,
        event: &Event<tauri_runtime_wry::Message<T>>,
        _: &tauri_runtime_wry::tao::event_loop::EventLoopWindowTarget<
            tauri_runtime_wry::Message<T>,
        >,
        _: &tauri_runtime_wry::tao::event_loop::EventLoopProxy<tauri_runtime_wry::Message<T>>,
        _: &mut tauri_runtime_wry::tao::event_loop::ControlFlow,
        _: tauri_runtime_wry::EventLoopIterationContext<'_, T>,
        _: &tauri_runtime_wry::WebContextStore,
    ) -> bool {
        let Event::WindowEvent {
            window_id, event, ..
        } = event
        else {
            return false;
        };
        // Préférences, exports, comparaison : ce qui s'y tape ou s'y clique n'atteint pas le plan.
        if self.main.get_or_init(|| *window_id) != window_id && !releases_modifier(event) {
            return false;
        }
        let Some(layout) = self.layout() else {
            return false;
        };
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.track_modifiers(event);
        match event {
            TaoEvent::CursorMoved { position, .. } => {
                let p = [position.x, position.y];
                st.cursor = p;
                if let Some(from) = st.pan_from {
                    st.pan_from = Some(p);
                    let r = self.shell.desktop().pan_px(p[0] - from[0], p[1] - from[1]);
                    drop(st);
                    self.report(r);
                    self.shell.refresh();
                    return false;
                }
                if let Some(v) = layout.pointer_in_view(p) {
                    let r = self.shell.desktop().pointer(Pointer::Move(v));
                    let now = Instant::now();
                    let due = st
                        .last_refresh
                        .is_none_or(|t| now.duration_since(t) >= MOVE_REFRESH);
                    if due {
                        st.last_refresh = Some(now);
                        drop(st);
                        self.report(r);
                        self.shell.refresh();
                    }
                }
            }
            TaoEvent::MouseInput { state, button, .. } => {
                let p = st.cursor;
                match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        if let Some(v) = layout.pointer_in_view(p) {
                            st.left_down = true;
                            drop(st);
                            // Visite de la 3D : le relais clavier garde les flèches (S24.24/REQ-05).
                            // La fenêtre, elle, ne les reçoit pas toujours : GTK y déplace le
                            // focus d'un panneau à l'autre.
                            if self.shell.desktop().walking_at(v) {
                                crate::focus_on(&self.app, "views");
                            } else {
                                focus_view(&self.app);
                            }
                            let r = self.shell.desktop().press(v);
                            self.report(r);
                            self.shell.refresh();
                        }
                    }
                    (MouseButton::Left, ElementState::Released) => {
                        let (down, shift) = (std::mem::take(&mut st.left_down), st.shift);
                        let now = Instant::now();
                        let double = down
                            && st.last_click.is_some_and(|(t, q)| {
                                now.duration_since(t) <= DOUBLE_CLICK
                                    && (p[0] - q[0]).hypot(p[1] - q[1]) <= CLICK_SLOP
                            });
                        // Un troisième clic ne compte pas comme un second double-clic.
                        st.last_click = (down && !double).then_some((now, p));
                        drop(st);
                        if down {
                            let r = match layout.pointer_in_view(p) {
                                Some(v) => self.shell.desktop().release(v, shift),
                                None => {
                                    self.shell.desktop().cancel_press();
                                    Ok(())
                                }
                            };
                            self.report(r);
                            if let Some(v) = layout.pointer_in_view(p).filter(|_| double) {
                                let r = self.shell.desktop().double_click(v).map(|_| ());
                                self.report(r);
                            }
                            // Champ de texte en place : le clavier passe à la barre de commande,
                            // qui le montre.
                            if self.shell.desktop().inline_text().is_some() {
                                if let Some(w) = self.app.get_webview("commandbar") {
                                    let _ = w.set_focus();
                                }
                            }
                            self.shell.refresh();
                        }
                    }
                    (MouseButton::Middle | MouseButton::Right, ElementState::Pressed) => {
                        if layout.pointer_in_view(p).is_some() {
                            st.pan_from = Some(p);
                            st.right_down = (*button == MouseButton::Right).then_some(p);
                        }
                    }
                    (MouseButton::Middle | MouseButton::Right, ElementState::Released) => {
                        st.pan_from = None;
                        let down = st.right_down.take();
                        drop(st);
                        let still =
                            down.is_some_and(|d| (p[0] - d[0]).hypot(p[1] - d[1]) <= CLICK_SLOP);
                        if let (true, Some(v)) = (still, layout.pointer_in_view(p)) {
                            self.context_menu(v);
                        }
                    }
                    _ => {}
                }
            }
            TaoEvent::MouseWheel { delta, .. } => {
                let p = st.cursor;
                drop(st);
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                    MouseScrollDelta::PixelDelta(d) => d.y / 40.0,
                    _ => 0.0,
                };
                if let (Some(v), true) = (layout.pointer_in_view(p), steps != 0.0) {
                    let r = self.shell.desktop().zoom_at(WHEEL_STEP.powf(steps), v);
                    self.report(r);
                    self.shell.refresh();
                }
            }
            // Doigts (S14.15) : Windows seulement, les autres systèmes les donnent en souris.
            TaoEvent::Touch(t) => {
                drop(st);
                // Un geste commencé sur un panneau lui appartient.
                let Some(at) = layout.pointer_in_view([t.location.x, t.location.y]) else {
                    if matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                        let r = self.shell.desktop().contact(finger(t, [0.0, 0.0], true));
                        self.report(r);
                        self.shell.refresh();
                    }
                    return false;
                };
                let r = self.shell.desktop().contact(finger(t, at, false));
                self.report(r);
                self.shell.refresh();
            }
            // Alt maintenu : accrochages suspendus (S24.18/REQ-07).
            TaoEvent::KeyboardInput { event: k, .. } if k.logical_key == Key::Alt => {
                drop(st);
                self.shell
                    .desktop()
                    .set_snap_suspended(k.state == ElementState::Pressed);
                self.shell.refresh();
            }
            TaoEvent::Focused(false) => {
                drop(st);
                self.shell.desktop().set_snap_suspended(false);
                self.shell.refresh();
            }
            TaoEvent::KeyboardInput { event: k, .. } if k.state == ElementState::Pressed => {
                // Un panneau a le focus : la touche est la sienne (S14.14).
                if panel_has_focus(&self.app) {
                    return false;
                }
                let (ctrl, shift, alt) = (st.ctrl, st.shift, st.alt);
                drop(st);
                let edit = match &k.logical_key {
                    Key::Character(c) if ctrl && !shift => match c.to_ascii_lowercase().as_str() {
                        "c" => Some("copy"),
                        "v" => Some("paste"),
                        "d" => Some("duplicate"),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(action) = edit {
                    let r = self.shell.desktop().edit_action(action);
                    self.report(r);
                    self.shell.refresh();
                    return false;
                }
                let shortcut = match &k.logical_key {
                    Key::Tab if ctrl => Some("next"),
                    Key::Character(c) if ctrl && *c == "\\" => Some("split"),
                    _ => None,
                };
                // F1 dans la vue (S25.4/REQ-02) : aide de l'outil actif, sinon le sommaire.
                if k.logical_key == Key::F1 {
                    let r = self.shell.desktop().help(None).map(|_| ());
                    self.report(r);
                    self.shell.refresh();
                    return false;
                }
                // F6 (S14.14/REQ-01) : zone suivante de la fenêtre.
                if k.logical_key == Key::F6 {
                    crate::focus_region(&self.app, "views", shift);
                    return false;
                }
                if let Some(action) = shortcut {
                    let r = self.shell.desktop().view_shortcut(action);
                    self.report(r);
                    self.shell.refresh();
                    return false;
                }
                let combo = combo_key(&k.logical_key, ctrl, alt, shift);
                if let Some(key) = combo.or_else(|| view_key(&k.logical_key, ctrl || alt, shift)) {
                    let r = self.shell.desktop().key(&key);
                    self.report(r);
                    self.shell.refresh();
                }
            }
            TaoEvent::DroppedFile(path) => {
                drop(st);
                open_dropped(&self.app, std::slice::from_ref(path));
            }
            _ => {}
        }
        false
    }
}

/// Évènement d'une autre fenêtre à lire quand même : une touche de modification relâchée hors de la
/// fenêtre principale (Ctrl+virgule ouvre les Préférences) y resterait sinon enfoncée. Un appui fait
/// dans l'autre fenêtre ne compte pas : son relâchement peut se perdre (Alt+F4, Alt+Tab).
fn releases_modifier(event: &TaoEvent) -> bool {
    match event {
        TaoEvent::ModifiersChanged(m) => m.is_empty(),
        TaoEvent::KeyboardInput { event: k, .. } => {
            k.logical_key == Key::Alt && k.state == ElementState::Released
        }
        _ => false,
    }
}

/// Raccourci à plusieurs touches, comme `shortcutOf` dans le navigateur : Ctrl (Cmd) avec une lettre,
/// ou une touche de fonction. L'application ne le suit que si un outil l'a pris (S25.3).
fn combo_key(key: &Key, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    let shift = if shift { "Shift+" } else { "" };
    match key {
        _ if alt => None,
        Key::Character(c) if ctrl && matches!(c.as_bytes(), [b] if b.is_ascii_alphabetic()) => {
            Some(format!("CmdOrCtrl+{shift}{}", c.to_ascii_uppercase()))
        }
        Key::F2 | Key::F3 | Key::F4 | Key::F5 | Key::F7 | Key::F8 | Key::F11 | Key::F12 => {
            let ctrl = if ctrl { "CmdOrCtrl+" } else { "" };
            Some(format!("{ctrl}{shift}{key:?}"))
        }
        _ => None,
    }
}

/// Contact d'un doigt pour le cœur ; `lost` : levé hors de la vue, le geste est abandonné.
fn finger(t: &Touch, at: [f64; 2], lost: bool) -> Contact {
    Contact {
        id: t.id,
        kind: ContactKind::Finger,
        phase: match t.phase {
            _ if lost => ContactPhase::Cancel,
            TouchPhase::Started => ContactPhase::Down,
            TouchPhase::Ended => ContactPhase::Up,
            TouchPhase::Cancelled => ContactPhase::Cancel,
            _ => ContactPhase::Move,
        },
        at,
        width_mm: None,
        primary: t.phase == TouchPhase::Started && is_primary(t.id),
    }
}

/// Premier doigt posé, aucun autre ne touchant l'écran : comme `isPrimary` dans le navigateur, il
/// dit au cœur que les fins de contact encore attendues sont perdues.
#[cfg(target_os = "windows")]
fn is_primary(pointer: u64) -> bool {
    use windows::Win32::UI::Input::Pointer::{GetPointerInfo, POINTER_FLAG_PRIMARY, POINTER_INFO};
    let Ok(id) = u32::try_from(pointer) else {
        return false;
    };
    let mut info = POINTER_INFO::default();
    // SAFETY: `info` est une structure valide de la taille attendue, écrite pendant l'appel.
    let known = unsafe { GetPointerInfo(id, &mut info) }.is_ok();
    known && info.pointerFlags.0 & POINTER_FLAG_PRIMARY.0 != 0
}

#[cfg(not(target_os = "windows"))]
fn is_primary(_: u64) -> bool {
    false
}

/// Touche à passer à la vue de dessin, comme `viewKey` dans le navigateur. `menu` : Ctrl, Cmd ou
/// Alt est enfoncé, la lettre appartient alors aux menus.
fn view_key(key: &Key, menu: bool, shift: bool) -> Option<String> {
    // Repère clavier (S14.14) : pas fin avec Maj.
    let arrow = |name: &str| {
        Some(if shift {
            format!("Shift+{name}")
        } else {
            name.to_owned()
        })
    };
    let named = |name: &str| Some(name.to_owned());
    match key {
        Key::Enter => named("Enter"),
        Key::Tab => named("Tab"),
        Key::Escape => named("Escape"),
        Key::Backspace => named("Backspace"),
        Key::Delete => named("Delete"),
        Key::ArrowLeft => arrow("ArrowLeft"),
        Key::ArrowRight => arrow("ArrowRight"),
        Key::ArrowUp => arrow("ArrowUp"),
        Key::ArrowDown => arrow("ArrowDown"),
        Key::F9 => named("F9"),
        Key::F10 => named("F10"),
        Key::Character(c) if menu && c.chars().all(char::is_alphabetic) => None,
        other => other.to_text().map(str::to_owned),
    }
}

/// Un panneau a le focus du clavier. Sous Linux, GTK donne aussi chaque touche à la fenêtre : sans
/// ce contrôle, une flèche du relais clavier compterait deux fois et une lettre tapée dans un
/// champ choisirait un outil. Ailleurs, la fenêtre ne reçoit que ses propres touches.
#[cfg(target_os = "linux")]
fn panel_has_focus(app: &AppHandle) -> bool {
    use gtk::prelude::*;
    app.get_window(crate::MAIN)
        .and_then(|w| w.gtk_window().ok())
        .is_some_and(|w| w.focused_widget().is_some())
}

#[cfg(not(target_os = "linux"))]
fn panel_has_focus(_: &AppHandle) -> bool {
    false
}

/// La vue reprend le clavier aux panneaux : clic dans la vue, texte en place terminé.
#[cfg(target_os = "linux")]
pub fn focus_view(app: &AppHandle) {
    use gtk::prelude::*;
    if let Some(w) = app
        .get_window(crate::MAIN)
        .and_then(|w| w.gtk_window().ok())
    {
        w.set_focus(None::<&gtk::Widget>);
    }
}

#[cfg(not(target_os = "linux"))]
pub fn focus_view(_: &AppHandle) {}

/// Fichiers déposés dans une webview : le panneau latéral décide lui-même d'un dépôt sur ses
/// lignes (photo d'un désordre, S24.19/REQ-08), sinon il rend les fichiers à `ui_open_dropped`.
pub fn dropped_on(app: &AppHandle, label: &str, ev: &DragDropEvent) {
    let DragDropEvent::Drop { paths, position } = ev else {
        return dropped(app, ev);
    };
    if label != "side" {
        return dropped(app, ev);
    }
    let shell = app.state::<Arc<Shell>>().inner().clone();
    shell.desktop().set_dropping(None);
    shell.refresh();
    let at = app.get_window(crate::MAIN).and_then(|w| {
        let layout = shell.layout(&w)?;
        let scale = w.scale_factor().ok()?;
        let height = f64::from(w.inner_size().ok()?.height) / scale;
        let given = [position.x, position.y];
        Some(drop_in_panel(
            DROP_ORIGIN,
            given,
            layout.side(),
            height,
            scale,
        ))
    });
    let sent = at.is_some_and(|[x, y]| {
        let at = serde_json::json!({ "paths": paths, "x": x, "y": y });
        app.emit_to(label, crate::SIDE_DROP, at).is_ok()
    });
    if !sent {
        open_dropped(app, paths);
    }
}

/// Repère de la position d'un dépôt dans une webview enfant. La bibliothèque de fenêtres annonce
/// des pixels physiques partout, mais transmet ce que donne chaque système.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(dead_code)] // Un seul repère sert sur chaque système ; les trois sont testés partout.
enum DropOrigin {
    /// Linux (GTK) : pixels logiques, depuis le coin haut gauche de la webview.
    Logical,
    /// Windows : pixels physiques, depuis le coin haut gauche de la webview.
    Physical,
    /// macOS : points de la fenêtre ; `y` vaut la hauteur de la webview moins la distance au bas
    /// de la fenêtre.
    WindowPoints,
}

#[cfg(target_os = "windows")]
const DROP_ORIGIN: DropOrigin = DropOrigin::Physical;
#[cfg(target_os = "macos")]
const DROP_ORIGIN: DropOrigin = DropOrigin::WindowPoints;
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const DROP_ORIGIN: DropOrigin = DropOrigin::Logical;

/// Position `at` d'un dépôt, en pixels CSS du panneau `panel` (`[x, y, l, h]` dans la fenêtre de
/// hauteur `window_h`, en pixels logiques).
fn drop_in_panel(
    origin: DropOrigin,
    at: [f64; 2],
    panel: [f64; 4],
    window_h: f64,
    scale: f64,
) -> [f64; 2] {
    match origin {
        DropOrigin::Logical => at,
        DropOrigin::Physical => [at[0] / scale, at[1] / scale],
        DropOrigin::WindowPoints => [at[0] - panel[0], at[1] + window_h - (panel[1] + panel[3])],
    }
}

/// Fichiers déposés sur un panneau ou sur la fenêtre.
pub fn dropped(app: &AppHandle, ev: &DragDropEvent) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    // Zone de dépôt (S25.9) : texte « Ouvrir » ou « Importer dans le projet » pendant le survol.
    match ev {
        DragDropEvent::Enter { paths, .. } => {
            let paths: Vec<String> = paths
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            shell.desktop().set_dropping(Some(&paths));
            shell.refresh();
        }
        DragDropEvent::Leave => {
            shell.desktop().set_dropping(None);
            shell.refresh();
        }
        DragDropEvent::Drop { paths, .. } => {
            shell.desktop().set_dropping(None);
            open_dropped(app, paths);
        }
        _ => {}
    }
}

/// Fichiers déposés (S25.9/REQ-07) : `file.open_any` pour chacun, dans l'ordre.
pub fn open_dropped(app: &AppHandle, paths: &[std::path::PathBuf]) {
    for p in paths.iter().filter(|p| p.is_file()) {
        crate::actions::open_path(app, &p.to_string_lossy());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri_runtime_wry::tao::keyboard::ModifiersState;

    // Fenêtre de 1280 × 800, panneau latéral à droite, barre d'état de 26 dessous.
    const PANEL: [f64; 4] = [960.0, 44.0, 320.0, 730.0];

    /// S24.19/REQ-08 : le point (30, 100) du panneau, tel que chaque système le donne.
    #[test]
    fn s24_19_depot_sous_linux() {
        for scale in [1.0, 2.0] {
            let p = drop_in_panel(DropOrigin::Logical, [30.0, 100.0], PANEL, 800.0, scale);
            assert_eq!(p, [30.0, 100.0]);
        }
    }

    #[test]
    fn s24_19_depot_sous_windows() {
        let p = drop_in_panel(DropOrigin::Physical, [45.0, 150.0], PANEL, 800.0, 1.5);
        assert_eq!(p, [30.0, 100.0]);
    }

    #[test]
    fn s24_19_depot_sous_macos() {
        // Dans la fenêtre : x = 960 + 30 ; 144 sous le haut, donc 656 au-dessus du bas.
        let given = [990.0, PANEL[3] - 656.0];
        let p = drop_in_panel(DropOrigin::WindowPoints, given, PANEL, 800.0, 2.0);
        assert_eq!(p, [30.0, 100.0]);
    }

    #[test]
    fn s14_9_une_lettre_avec_ctrl_ou_alt_ne_va_pas_a_la_vue() {
        let m = Key::Character("m");
        assert_eq!(view_key(&m, false, false).as_deref(), Some("m"));
        assert_eq!(view_key(&m, true, false), None);
        // Une longueur se tape aussi avec AltGr (vu comme Ctrl et Alt sous Windows).
        assert_eq!(
            view_key(&Key::Character("4"), true, false).as_deref(),
            Some("4")
        );
        assert_eq!(
            view_key(&Key::ArrowUp, false, true).as_deref(),
            Some("Shift+ArrowUp")
        );
    }

    #[test]
    fn s25_3_raccourcis_a_plusieurs_touches() {
        let m = Key::Character("m");
        assert_eq!(
            combo_key(&m, true, false, true).as_deref(),
            Some("CmdOrCtrl+Shift+M")
        );
        assert_eq!(combo_key(&m, false, false, false), None);
        assert_eq!(combo_key(&m, true, true, false), None);
        assert_eq!(
            combo_key(&Key::F2, false, false, false).as_deref(),
            Some("F2")
        );
        assert_eq!(combo_key(&Key::F9, false, false, false), None);
    }

    /// Tout raccourci qu'un outil peut prendre est transmis à la vue (S25.3/REQ-07).
    #[test]
    fn s25_3_tout_raccourci_accepte_est_transmis() {
        let listed: Vec<String> = serde_json::from_str(include_str!(
            "../../../crates/plancraft-commands/tests/fixtures/tool_shortcuts.json"
        ))
        .unwrap();
        let functions = [
            Key::F2,
            Key::F3,
            Key::F4,
            Key::F5,
            Key::F7,
            Key::F8,
            Key::F11,
            Key::F12,
        ];
        for s in listed {
            let name = s.rsplit('+').next().unwrap();
            let lower = name.to_ascii_lowercase();
            let key = functions
                .iter()
                .find(|k| format!("{k:?}") == name)
                .cloned()
                .unwrap_or(Key::Character(&lower));
            let sent = combo_key(&key, s.contains("CmdOrCtrl+"), false, s.contains("Shift+"));
            assert_eq!(sent.as_deref(), Some(s.as_str()));
        }
    }

    #[test]
    fn s14_9_perdre_le_focus_relache_les_modificateurs() {
        let mut st = State::default();
        st.track_modifiers(&TaoEvent::ModifiersChanged(ModifiersState::all()));
        assert!(st.ctrl && st.shift && st.alt);
        st.track_modifiers(&TaoEvent::Focused(true));
        assert!(st.ctrl && st.shift && st.alt);
        st.track_modifiers(&TaoEvent::Focused(false));
        assert!(!st.ctrl && !st.shift && !st.alt);
    }

    #[test]
    fn s14_9_une_autre_fenetre_ne_fait_que_relacher_les_modificateurs() {
        let changed = |m| releases_modifier(&TaoEvent::ModifiersChanged(m));
        assert!(changed(ModifiersState::empty()));
        assert!(!changed(ModifiersState::ALT));
        assert!(!changed(ModifiersState::CONTROL));
        assert!(!releases_modifier(&TaoEvent::Focused(false)));
        assert!(!releases_modifier(&TaoEvent::CloseRequested));
    }
}
