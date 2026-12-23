//! Accès au rendu pour les tests : un seul rendu à la fois par binaire de test.
//!
//! lavapipe (rendu logiciel Vulkan de la CI Linux) plante par moments (SIGSEGV) quand plusieurs
//! périphériques travaillent en parallèle dans un même processus ; les tests de rendu se
//! sérialisent donc derrière un verrou, gardé jusqu'à la destruction du rendu.

use std::ops::{Deref, DerefMut};
use std::sync::{Mutex, MutexGuard};

use plancraft_render::{Adapter, PlanRenderer};

static GPU: Mutex<()> = Mutex::new(());

/// Rendu réservé : le verrou est rendu après la destruction du rendu (ordre des champs).
pub struct Gpu {
    renderer: PlanRenderer,
    _lock: MutexGuard<'static, ()>,
}

impl Deref for Gpu {
    type Target = PlanRenderer;
    fn deref(&self) -> &PlanRenderer {
        &self.renderer
    }
}

impl DerefMut for Gpu {
    fn deref_mut(&mut self) -> &mut PlanRenderer {
        &mut self.renderer
    }
}

/// Ouvre le rendu, ou `None` quand la machine n'a aucun adaptateur (runner macOS virtualisé
/// sans Metal). En CI Linux, `PLANCRAFT_REQUIRE_GPU=1` rend l'adaptateur obligatoire.
pub fn open(adapter: Adapter) -> Option<Gpu> {
    // Un test qui échoue empoisonne le verrou sans rendre le rendu inutilisable.
    let lock = GPU.lock().unwrap_or_else(|e| e.into_inner());
    match PlanRenderer::new(adapter) {
        Ok(renderer) => Some(Gpu {
            renderer,
            _lock: lock,
        }),
        Err(e) if std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_some() => {
            panic!("adaptateur graphique obligatoire : {e:?}")
        }
        Err(e) => {
            eprintln!("rendu ignoré, aucun adaptateur : {e:?}");
            None
        }
    }
}

/// Verrou seul, pour un test qui rend par une commande du registre (son propre rendu).
#[allow(dead_code)]
pub fn lock() -> MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|e| e.into_inner())
}
