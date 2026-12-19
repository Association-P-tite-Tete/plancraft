//! S14.21/REQ-06 : une vignette inchangée est resservie du cache (test seul dans son binaire :
//! le compteur de rendus est global).

use plancraft_commands::thumbnail::{render_count, thumbnail};

#[test]
fn req06_un_seul_rendu() {
    let before = render_count();
    let a = thumbnail("armchair", 128).unwrap();
    assert_eq!(render_count(), before + 1);
    let b = thumbnail("armchair", 128).unwrap();
    assert_eq!(render_count(), before + 1, "resservie du cache");
    assert_eq!(a, b);
    // Autre taille : autre vignette.
    thumbnail("armchair", 64).unwrap();
    assert_eq!(render_count(), before + 2);
}
