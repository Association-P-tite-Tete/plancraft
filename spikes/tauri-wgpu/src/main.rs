//! Spike S00.7 : une fenêtre Tauri 2, une vue wgpu native à gauche, un panneau HTML à droite.
//!
//! - Le panneau est une webview enfant (`Window::add_child`, fonctionnalité `unstable`) posée à
//!   côté de la vue, sans superposition.
//! - La vue wgpu dessine dans la fenêtre native ; le rendu tourne dans un fil dédié.
//! - Souris, molette et clavier de la vue : Tauri ne les expose pas dans ses événements de fenêtre,
//!   on les lit dans la boucle d'événements de tao via `App::wry_plugin` (API instable).
//! - Mode automatique (`SPIKE_AUTO=<secondes>`) : redimensionne la fenêtre, mesure la cadence et
//!   écrit `sortie/mesures.json`, puis quitte. Utilisé par la CI sur les trois systèmes.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
mod linux;
mod rendu;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::{Emitter, Listener, LogicalPosition, LogicalSize, Manager, WebviewBuilder, WebviewUrl};
use tauri_runtime_wry::tao::event::{
    ElementState, Event, MouseButton, MouseScrollDelta, WindowEvent as TaoEvent,
};

/// Largeur logique du panneau HTML.
pub const PANNEAU: f64 = 320.0;

/// État partagé entre la boucle d'événements, le fil de rendu et le panneau.
#[derive(Default)]
pub struct Etat {
    pub azimut: f32,
    pub elevation: f32,
    pub distance: f32,
    pub vitesse: f32,
    pub glisse: bool,
    pub dernier_curseur: Option<(f64, f64)>,
    pub evenements: u64,
    pub dernier: String,
    pub souris: u64,
    pub molette: u64,
    pub clavier: u64,
}

/// Greffon de la boucle tao : reçoit les événements bruts de la fenêtre native.
struct Saisie(Arc<Mutex<Etat>>);
struct GreffonSaisie(Arc<Mutex<Etat>>);

type T = tauri::EventLoopMessage;

impl tauri_runtime_wry::PluginBuilder<T> for Saisie {
    type Plugin = GreffonSaisie;
    fn build(self, _: tauri_runtime_wry::Context<T>) -> GreffonSaisie {
        GreffonSaisie(self.0)
    }
}

impl tauri_runtime_wry::Plugin<T> for GreffonSaisie {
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
        let Event::WindowEvent { event, .. } = event else {
            return false;
        };
        let mut e = self.0.lock().unwrap();
        match event {
            TaoEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                e.glisse = *state == ElementState::Pressed;
                e.souris += 1;
                e.evenements += 1;
                e.dernier = format!("bouton {state:?}");
            }
            TaoEvent::CursorMoved { position, .. } => {
                let p = (position.x, position.y);
                if e.glisse {
                    if let Some(a) = e.dernier_curseur {
                        e.azimut += ((p.0 - a.0) * 0.01) as f32;
                        e.elevation = (e.elevation + ((p.1 - a.1) * 0.01) as f32).clamp(-1.4, 1.4);
                    }
                    e.dernier = "orbite".into();
                }
                e.dernier_curseur = Some(p);
                e.souris += 1;
                e.evenements += 1;
            }
            TaoEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 40.0) as f32,
                    _ => 0.0,
                };
                e.distance = (e.distance * (1.0 - 0.1 * d)).clamp(0.5, 20.0);
                e.molette += 1;
                e.evenements += 1;
                e.dernier = format!("molette {d:+.1}");
            }
            TaoEvent::KeyboardInput { event: k, .. } if k.state == ElementState::Pressed => {
                if k.logical_key.to_text() == Some("r") {
                    e.azimut = 0.0;
                    e.elevation = 0.5;
                    e.distance = 3.0;
                }
                e.clavier += 1;
                e.evenements += 1;
                e.dernier = format!("touche {:?}", k.logical_key);
            }
            _ => {}
        }
        false
    }
}

fn main() {
    let etat = Arc::new(Mutex::new(Etat {
        elevation: 0.5,
        distance: 3.0,
        vitesse: 1.0,
        ..Default::default()
    }));
    let auto: Option<f64> = std::env::var("SPIKE_AUTO")
        .ok()
        .and_then(|s| s.parse().ok());

    let etat_setup = etat.clone();
    tauri::Builder::default()
        .setup(move |app| {
            app.wry_plugin(Saisie(etat_setup.clone()));
            let fenetre = tauri::window::WindowBuilder::new(app, "principale")
                .title("PlanCraft : spike Tauri + wgpu")
                .inner_size(1280.0, 800.0)
                .build()?;
            let taille = fenetre
                .inner_size()?
                .to_logical::<f64>(fenetre.scale_factor()?);
            let panneau = fenetre.add_child(
                WebviewBuilder::new("panneau", WebviewUrl::App("index.html".into())),
                LogicalPosition::new(taille.width - PANNEAU, 0.0),
                LogicalSize::new(PANNEAU, taille.height),
            )?;

            // Le panneau règle la vitesse de rotation (HTML vers Rust).
            let e = etat_setup.clone();
            app.listen("vitesse", move |ev| {
                if let Ok(v) = serde_json::from_str::<f32>(ev.payload()) {
                    e.lock().unwrap().vitesse = v;
                }
            });

            // Le panneau suit la fenêtre : toujours collé à droite, pleine hauteur.
            let (f2, p2) = (fenetre.clone(), panneau.clone());
            fenetre.on_window_event(move |ev| {
                if let tauri::WindowEvent::Resized(_)
                | tauri::WindowEvent::ScaleFactorChanged { .. } = ev
                {
                    if let (Ok(t), Ok(s)) = (f2.inner_size(), f2.scale_factor()) {
                        let t = t.to_logical::<f64>(s);
                        let _ = p2.set_position(LogicalPosition::new(t.width - PANNEAU, 0.0));
                        let _ = p2.set_size(LogicalSize::new(PANNEAU, t.height));
                    }
                }
            });

            let handle = app.handle().clone();
            if std::env::var_os("SPIKE_SANS_RENDU").is_none() {
                #[cfg(target_os = "linux")]
                let cible = {
                    let s = fenetre.scale_factor()?;
                    let t = fenetre.inner_size()?.to_logical::<f64>(s);
                    let vue = linux::VueX11::creer(
                        &fenetre,
                        (t.width - PANNEAU) as i32,
                        t.height as i32,
                    )?;
                    let cible = rendu::Cible::X11 {
                        xid: vue.xid,
                        affichage: vue.affichage,
                    };
                    // La vue enfant suit la fenêtre (fil principal).
                    let f4 = fenetre.clone();
                    fenetre.on_window_event(move |ev| {
                        if let tauri::WindowEvent::Resized(_)
                        | tauri::WindowEvent::ScaleFactorChanged { .. } = ev
                        {
                            if let (Ok(t), Ok(s)) = (f4.inner_size(), f4.scale_factor()) {
                                let t = t.to_logical::<f64>(s);
                                vue.redimensionner((t.width - PANNEAU) as i32, t.height as i32);
                            }
                        }
                    });
                    cible
                };
                #[cfg(not(target_os = "linux"))]
                let cible = rendu::Cible::Fenetre;
                rendu::lancer(
                    handle.clone(),
                    fenetre.clone(),
                    cible,
                    etat_setup.clone(),
                    auto,
                );
            }

            if let Some(duree) = auto {
                // Scénario automatique : redimensionnements rapides pendant la mesure.
                let f3 = fenetre.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs_f64(duree * 0.3));
                    for (w, h) in [
                        (900.0, 600.0),
                        (1400.0, 900.0),
                        (1000.0, 700.0),
                        (1280.0, 800.0),
                    ] {
                        let _ = f3.set_size(LogicalSize::new(w, h));
                        std::thread::sleep(Duration::from_millis(250));
                    }
                });
            }
            let _ = handle.emit_to("panneau", "pret", ());
            let _ = app.get_webview_window("principale");
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("échec de l'application");
}
