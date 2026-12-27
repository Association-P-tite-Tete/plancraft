//! Linux (spike S00.7, condition 3) : sous GTK, une surface Vulkan créée sur la fenêtre
//! principale la recouvrirait entièrement, panneaux compris. La vue plan est rendue dans une
//! fenêtre X11 enfant, limitée à sa zone. Cette fenêtre ne sélectionne aucun évènement de
//! saisie : X11 les remonte à la fenêtre parente, où tao les lit.

use gtk::gdk;
use gtk::glib::thread_guard::ThreadGuard;
use gtk::prelude::*;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle, XlibDisplayHandle, XlibWindowHandle};

/// Flèches de la vue : quand aucun panneau n'a le foyer, GTK s'en sert pour passer au panneau
/// suivant, qui prend alors le clavier avant que la vue ait lu la touche. Le saut est arrêté, pas
/// la touche. Tab garde son rôle, passer aux panneaux.
pub fn keep_arrows(window: &tauri::Window) -> tauri::Result<()> {
    use gtk::DirectionType::{Down, Left, Right, Up};
    window.gtk_window()?.connect_move_focus(|w, to| {
        if matches!(to, Left | Right | Up | Down) && w.focused_widget().is_none() {
            w.stop_signal_emission_by_name("move-focus");
        }
    });
    Ok(())
}

pub struct ChildView {
    window: ThreadGuard<gdk::Window>,
    pub xid: u64,
    pub display: usize,
}

impl ChildView {
    /// À appeler sur le fil principal (GTK), une fois la fenêtre Tauri créée ; position et taille
    /// en pixels logiques GDK.
    pub fn create(f: &tauri::Window, rect: [i32; 4]) -> tauri::Result<Self> {
        let parent = f.gtk_window()?.window().expect("fenêtre GDK réalisée");
        let attrs = gdk::WindowAttr {
            window_type: gdk::WindowType::Child,
            wclass: gdk::WindowWindowClass::InputOutput,
            x: Some(rect[0]),
            y: Some(rect[1]),
            width: rect[2].max(1),
            height: rect[3].max(1),
            event_mask: gdk::EventMask::empty(),
            ..Default::default()
        };
        let child = gdk::Window::new(Some(&parent), &attrs);
        child.ensure_native();
        child.show();
        let xid = child
            .downcast_ref::<gdkx11::X11Window>()
            .expect("session X11 requise (GDK_BACKEND=x11 sous Wayland)")
            .xid();
        let display = unsafe {
            child
                .display()
                .downcast_ref::<gdkx11::X11Display>()
                .expect("affichage X11")
                .xdisplay() as usize
        };
        Ok(Self {
            window: ThreadGuard::new(child),
            xid,
            display,
        })
    }

    /// Place la fenêtre enfant (pixels logiques GDK), sur le fil principal.
    pub fn place(&self, rect: [i32; 4]) {
        self.window
            .get_ref()
            .move_resize(rect[0], rect[1], rect[2].max(1), rect[3].max(1));
    }
}

/// Poignées brutes pour wgpu.
pub fn handles(xid: u64, display: usize) -> (RawDisplayHandle, RawWindowHandle) {
    let d = XlibDisplayHandle::new(std::ptr::NonNull::new(display as *mut _), 0);
    let w = XlibWindowHandle::new(xid as _);
    (RawDisplayHandle::Xlib(d), RawWindowHandle::Xlib(w))
}
