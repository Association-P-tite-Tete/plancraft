//! glTF / glb : même lecture que l'import de modèles 3D, sans fichier voisin (S26.2/REQ-02).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = plancraft_io::mesh::read_gltf(data, &mut |_| None);
});
