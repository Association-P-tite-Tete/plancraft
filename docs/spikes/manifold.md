# Spike S00.8 — Booléens 3D Manifold en natif et en wasm32

Ticket #209 · Story `docs/stories/S00.8.md` · Code jetable : `spikes/manifold/` (hors workspace).

## Décision

**Manifold confirmé, par la liaison `manifold3d` 0.4.2** (Apache-2.0 OR MIT, Manifold 3.5 dessous).
Pas de FFI maison à écrire. **`boolmesh` reste un repli crédible** : même résultat, même vitesse
sur le cas « par mur ». Il est gardé en réserve si la voie wasm de la liaison casse.

## Cas de test (REQ-01)

Grille de 1 000 murs de 5 m (épaisseur 0,20 m, hauteur 2,70 m), moitié selon X, moitié selon Y,
qui se croisent aux nœuds. Chaque mur porte une baie au milieu, en alternance une porte
(0,90 × 2,10 m, encoche au sol) et une fenêtre (1,20 × 1,20 m, allège 0,90 m, trou traversant).
Deux modes :

- **par mur** : chaque mur moins sa baie, séparément. C'est le mode prévu par le produit
  (géométrie 2,5D, booléen local, cache par élément).
- **ensemble** : union de tous les murs puis soustraction de toutes les baies, un seul maillage
  pour tout le niveau. C'est le pire cas.

Le maillage est vérifié fermé : statut Manifold sans erreur, solide non vide, genre attendu
(500 fenêtres traversantes = genre 500 en mode par mur) et volume exact à 10⁻⁶ m³ près. Tests :
`cargo test --release` (4 tests, dont l'égalité Manifold / boolmesh).

## Mesures

Machine de mesure : conteneur cloud, Intel Xeon 2,3 GHz, 4 cœurs logiques. Médiane sur 5 tours.
Les mêmes bancs tournent en CI (`.github/workflows/spike-manifold.yml`, résumé du job).

| Moteur, mode | Cible | Triangles | Fermé | Médiane | Max |
| --- | --- | --- | --- | --- | --- |
| Manifold, par mur | natif (parallèle) | 30 000 | oui | 102 ms | 124 ms |
| Manifold, ensemble | natif (parallèle) | 39 214 | oui | 236 ms | 238 ms |
| boolmesh, par mur | natif | 30 000 | oui | 99 ms | 105 ms |
| Manifold, par mur | wasm32, Chromium 158 | 30 000 | oui | 126 ms | 203 ms |
| Manifold, ensemble | wasm32, Chromium 158 | 39 214 | oui | 475 ms | 489 ms |

Taille du module wasm (REQ-04) : **369 Kio non compressé, 108 Kio en gzip -9**. Le module ne
contient que Manifold, Clipper2, le shim C++ et le générateur du cas de test : c'est donc à peu
près le coût de Manifold. Il n'a aucun import JavaScript.

Lecture : 1 000 booléens en ~0,1 s en natif comme en navigateur. Une modification d'un mur
(un booléen) coûte donc ~0,1 ms. Le pire cas « tout le niveau en un maillage » reste sous 0,5 s
en navigateur.

## Liaison (REQ-05)

- `manifold3d` 0.4.2 (façade de `manifold-csg`) : API sûre et complète (cube, extrusion de
  `CrossSection`, `batch_union`, `batch_difference`, statut, genre, volume, découpe par plan).
  Elle compile Manifold depuis ses sources avec CMake à la construction : il faut un compilateur
  C++ en CI, et la première construction prend environ 1 minute.
- **wasm32-unknown-unknown est marqué « provisoire »** par la liaison (fonctionnalité
  `unstable-wasm-uu`) : pas d'exceptions C++ (une exception = arrêt), pas de lecture OBJ, pas de
  parallélisme. Il faut **LLVM 21** : la construction échoue avec le LLVM 18 et le LLVM 20.1
  d'Ubuntu 24.04 (en-têtes libc++ incompatibles). La CI installe clang-21 depuis apt.llvm.org.
- Une FFI fine sur l'API C officielle n'apporte rien de plus : la liaison l'utilise déjà
  (`manifold-csg-sys` = API C de Manifold).
- `boolmesh` 0.2.3 (MPL-2.0, Rust pur, `glam`) : même résultat et même temps sur le cas par mur.
  Il n'a pas d'union par lot, et il a un seul mainteneur. Comme il est en Rust pur, il passe en
  wasm sans chaîne C++.

## Risques et suites

1. Voie wasm provisoire : épingler `manifold3d` à une version exacte et garder le job wasm en CI.
   Si une mise à jour la casse, deux voies : épingler la liaison, ou basculer le navigateur seul
   sur `boolmesh` (même API interne dans `plancraft-geom`).
2. Masquer le moteur derrière un trait de `plancraft-geom` (`Booleen3d`) pour que le repli reste
   un changement local.
3. Le parallélisme natif de Manifold (fonctionnalité `parallel`) : à mesurer dans le banc « immeuble R+8 »
   (ADR §10 bis).

## Reproduire

```sh
cd spikes/manifold
cargo test --release && cargo run --release            # natif
WASM_CXX_SHIM_LLVM_BIN_DIR=/usr/lib/llvm-21/bin \
  cargo build --release --target wasm32-unknown-unknown --lib --no-default-features --features wasm
node web/banc.mjs target/wasm32-unknown-unknown/release/spike_manifold.wasm   # Chromium (Playwright)
```

## Sources publiques

- Manifold : https://github.com/elalish/manifold, https://manifoldcad.org
- Liaison : https://crates.io/crates/manifold3d, https://github.com/zmerlynn/manifold-csg
- boolmesh : https://crates.io/crates/boolmesh, https://github.com/komietty/boolmesh
- LLVM apt : https://apt.llvm.org
