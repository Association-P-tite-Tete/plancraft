//! Cache des résultats dérivés indexé par empreinte de contenu (S01.2/REQ-13 ; ADR 0001 §10 bis).
//!
//! Un résultat (maillage, tessellation, surface…) est rangé sous l'empreinte SHA-256 de ce qui
//! le détermine : un objet inchangé garde son empreinte et n'est pas recalculé, même après une
//! réouverture du projet ou l'annulation d'une modification.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;

use crate::sha256_hex;

/// Cache par contenu. `computed` compte les calculs effectués (contrôle des recalculs en test
/// et en banc de performance).
#[derive(Debug)]
pub struct ContentCache<V> {
    entries: BTreeMap<String, Arc<V>>,
    pub computed: u64,
}

impl<V> Default for ContentCache<V> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            computed: 0,
        }
    }
}

impl<V> ContentCache<V> {
    /// Empreinte de contenu d'une valeur sérialisable (JSON stable de S01.1).
    pub fn key_of<T: Serialize>(value: &T) -> String {
        sha256_hex(&serde_json::to_vec(value).expect("valeur sérialisable"))
    }

    /// Résultat pour `input`, calculé par `compute` seulement si son empreinte est inconnue.
    pub fn get_or_compute<T: Serialize>(
        &mut self,
        input: &T,
        compute: impl FnOnce(&T) -> V,
    ) -> Arc<V> {
        let key = Self::key_of(input);
        if let Some(v) = self.entries.get(&key) {
            return v.clone();
        }
        self.computed += 1;
        let v = Arc::new(compute(input));
        self.entries.insert(key, v.clone());
        v
    }

    /// Ne garde que les entrées dont l'empreinte est dans `live` (objets encore présents).
    pub fn retain_keys(&mut self, live: &std::collections::BTreeSet<String>) {
        self.entries.retain(|k, _| live.contains(k));
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
