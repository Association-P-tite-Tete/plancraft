# Entrées de régression du fuzzing (S26.2)

Une entrée minimisée par plantage corrigé, rangée sous le nom de sa cible :
`archive/`, `project_json/`, `dxf/`, `gltf/`, `obj/`, `underlay/`, `block/`.

Chaque entrée est relue à chaque `cargo test` :

- `crates/plancraft-io/tests/fuzz_regressions.rs` : `dxf`, `gltf`, `obj`, `underlay` ;
- `crates/plancraft-commands/tests/fuzz_regressions.rs` : `archive`, `project_json`, `block`.

Le lecteur doit renvoyer `Ok` ou une erreur, sans panique, en moins de 10 s. N'ajouter une entrée
qu'une fois l'avis de sécurité publié ou le correctif fusionné (le dépôt est public).

Les entrées servent aussi de corpus de départ au fuzzing (`fuzz/seed.sh`).
