//! Linux : sous GTK, la webview est dessinée par GTK dans la fenêtre X11 principale ; une
//! surface Vulkan sur cette même fenêtre la recouvre entièrement. On crée donc une fenêtre X11
//! enfant, limitée à la zone de la vue, et wgpu y dessine. La webview reste dans la fenêtre
//! parente, à côté. La fenêtre enfant ne sélectionne aucun événement de saisie : X11 les remonte
//! à la fenêtre parente, où tao les lit comme d'habitude.

use gtk::gdk;
use gtk::glib::thread_guard::ThreadGuard;
use gtk::prelude::*;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle, XlibDisplayHandle, XlibWindowHandle};

pub struct VueX11 {
    fenetre: ThreadGuard<gdk::Window>,
    pub xid: u64,
    pub affichage: usize,
}

impl VueX11 {
    /// À appeler sur le fil principal (GTK), une fois la fenêtre Tauri créée.
    pub fn creer(f: &tauri::Window, largeur: i32, hauteur: i32) -> tauri::Result<Self> {
        let parent = f.gtk_window()?.window().expect("fenêtre GDK réalisée");
        let attrs = gdk::WindowAttr {
            window_type: gdk::WindowType::Child,
            wclass: gdk::WindowWindowClass::InputOutput,
            x: Some(0),
            y: Some(0),
            width: largeur.max(1),
            height: hauteur.max(1),
            event_mask: gdk::EventMask::empty(),
            ..Default::default()
        };
        let enfant = gdk::Window::new(Some(&parent), &attrs);
        enfant.ensure_native();
        enfant.show();
        let xid = enfant
            .downcast_ref::<gdkx11::X11Window>()
            .expect("session X11 requise (GDK_BACKEND=x11 sous Wayland)")
            .xid();
        let affichage = unsafe {
            enfant
                .display()
                .downcast_ref::<gdkx11::X11Display>()
                .expect("affichage X11")
                .xdisplay() as usize
        };
        Ok(Self {
            fenetre: ThreadGuard::new(enfant),
            xid,
            affichage,
        })
    }

    /// Redimensionne la fenêtre enfant (pixels logiques GDK), sur le fil principal.
    pub fn redimensionner(&self, largeur: i32, hauteur: i32) {
        self.fenetre
            .get_ref()
            .move_resize(0, 0, largeur.max(1), hauteur.max(1));
    }
}

/// Poignées brutes pour wgpu.
pub fn poignees(xid: u64, affichage: usize) -> (RawDisplayHandle, RawWindowHandle) {
    let d = XlibDisplayHandle::new(std::ptr::NonNull::new(affichage as *mut _), 0);
    let w = XlibWindowHandle::new(xid as _);
    (RawDisplayHandle::Xlib(d), RawWindowHandle::Xlib(w))
}
