# Spike S00.7 — Fenêtre Tauri 2, vue wgpu native et panneau HTML

Ticket #208 · Story `docs/stories/S00.7.md` · Code jetable : `spikes/tauri-wgpu/` (hors workspace).

## Décision

**Tauri 2 confirmé, avec quatre conditions** (Tauri 2.13, wgpu 30, MIT OR Apache-2.0). Une vue
wgpu native de 100 352 triangles et un panneau HTML cohabitent dans une même fenêtre : la vue
suit les redimensionnements, reçoit souris, molette et clavier, et le panneau reste cliquable.
Le plan B egui/iced n'est pas nécessaire à ce stade.

Vérifié en CI sur les trois systèmes (captures ci-dessous). Conditions pour E06/E14 :

1. **Saisie brute par le greffon wry.** Les événements de fenêtre de Tauri ne transmettent ni
   souris ni clavier. La vue les lit dans la boucle d'événements via `App::wry_plugin`
   (fonctionnalité `unstable` de Tauri). À isoler derrière une petite interface, et à suivre à
   chaque montée de version de Tauri.
2. **Panneaux en webviews enfants** (`Window::add_child`, multiwebview, aussi `unstable`) placés
   à côté de la vue, jamais par-dessus : une surface GPU native passe au-dessus de la webview.
3. **Linux : vue dans une fenêtre X11 enfant.** Sous GTK, la surface Vulkan créée sur la
   fenêtre principale recouvrait toute la fenêtre, panneau compris. La vue est rendue dans une
   fenêtre GDK enfant (X11) qui ne prend pas les événements : ils remontent à la fenêtre
   principale. Sous Wayland, il faut aujourd'hui `GDK_BACKEND=x11` (XWayland) : risque à
   surveiller, une sous-surface Wayland native sera à étudier dans E14.
4. **macOS : surface créée sur le fil principal.** AppKit refuse l'accès à la NSView depuis un
   autre fil (panique dans `raw-window-metal`). La surface est créée dans `setup`, puis le rendu
   tourne sur son propre fil.

Reste à vérifier à la main par Cédric (aucune machine de CI n'a de vrai GPU ni d'écran HiDPI) :
REQ-03 (écran 100 % puis 200 %), REQ-05 (60 i/s sur GPU intégré) et la saisie sous Windows et
macOS (REQ-04, scriptée seulement sous Linux).

| Linux (Xvfb, lavapipe) | Windows (WARP) | macOS (Metal paravirtualisé) |
| --- | --- | --- |
| ![Linux](../images/spikes/tauri-wgpu-linux.png) | ![Windows](../images/spikes/tauri-wgpu-windows.png) | ![macOS](../images/spikes/tauri-wgpu-macos.png) |

Sous Windows, l'écran de la machine de CI (1 024 px) est plus étroit que la fenêtre : le panneau
est coupé par le bord de l'écran, pas par la vue.

## Résultats

| Critère | Résultat |
| --- | --- |
| REQ-01 trois systèmes | Vue et panneau visibles dans la même fenêtre sur Linux, Windows et macOS (captures ci-dessus, job `spike-tauri-wgpu.yml`, matrice trois systèmes). |
| REQ-02 redimensionnement | 5 redimensionnements scriptés sur chaque système : surface reconfigurée à chaque fois, 0 erreur de surface sur les trois, ni image déformée ni zone noire. |
| REQ-03 DPI | Le code suit `ScaleFactorChanged` et rend en pixels physiques ; non vérifiable sur Xvfb (échelle 1,0). **À vérifier à la main.** |
| REQ-04 saisie | Linux, essai scripté (xdotool) : glisser, molette et touche R reçus par la vue ; un clic dans le panneau ne l'atteint pas, et le curseur du panneau agit sur la vue par événement Tauri. |
| REQ-05 cadence | Sans vrai GPU, donc indicatif : Linux lavapipe (CPU) 45 à 55 i/s, p50 18 à 22 ms ; Windows WARP (CPU) 59 i/s, p50 15,9 ms, p99 32 ms ; macOS Metal paravirtualisé 53 i/s, p50 16,7 ms, p99 50 ms. Le rendu logiciel tient déjà près de 60 i/s : un GPU intégré devrait les tenir largement. **À mesurer à la main** (le panneau affiche la cadence en direct). |
| REQ-06 décision | Tauri confirmé avec les quatre conditions ci-dessus. |

## Points notés pour E06 et E14

- wgpu 30 : `InstanceDescriptor::new_without_display_handle_from_env()` pour une instance créée
  avant la fenêtre ; présentation explicite par `queue.present`.
- Rendu sur un fil dédié, cadence calée sur l'écran (`Fifo`) ; la reconfiguration se fait au
  premier rendu qui voit une nouvelle taille.
- Le panneau reçoit les mesures par événement Tauri (`emit_to`) toutes les 500 ms et renvoie
  ses réglages de la même façon : pas de canal partagé à inventer.
- Les icônes de bundle sont obligatoires même pour un essai (`tauri-build`).

## Reproduire

```sh
cd spikes/tauri-wgpu
cargo run --release                   # fenêtre interactive
outils/essai-linux.sh                 # essai scripté Linux (Xvfb, xdotool), écrit sortie/mesures.json
```

Sous Windows et macOS : `SPIKE_AUTO=12 cargo run --release` redimensionne la fenêtre, mesure
pendant 12 s et écrit `sortie/mesures.json`.

## Sources publiques

- Tauri 2 : https://v2.tauri.app, https://docs.rs/tauri (multiwebview, `wry_plugin`)
- wgpu : https://wgpu.rs, https://docs.rs/wgpu
- gtk-rs (gdk, gdkx11) : https://gtk-rs.org
- Mesa lavapipe (rendu logiciel de CI) : https://docs.mesa3d.org/drivers/llvmpipe.html
