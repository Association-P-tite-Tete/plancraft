# Spike S00.7 — Fenêtre Tauri 2, vue wgpu native et panneau HTML

Ticket #208 · Story `docs/stories/S00.7.md` · Code jetable : `spikes/tauri-wgpu/` (hors workspace).

## Décision

**Tauri 2 confirmé, avec trois conditions** (Tauri 2.13, wgpu 30, MIT OR Apache-2.0). Une vue
wgpu native de 100 352 triangles et un panneau HTML cohabitent dans une même fenêtre : la vue
suit les redimensionnements, reçoit souris, molette et clavier, et le panneau reste cliquable.
Le plan B egui/iced n'est pas nécessaire à ce stade.

Conditions pour E06/E14 :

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

Reste à vérifier à la main par Cédric (aucune machine de CI n'a de vrai GPU ni d'écran) :
REQ-03 (écran 100 % puis 200 %) et REQ-05 (60 i/s sur GPU intégré), sur Windows et macOS.

![Vue wgpu et panneau HTML sous Linux](../images/spikes/tauri-wgpu-linux.png)

## Résultats

| Critère | Résultat |
| --- | --- |
| REQ-01 trois systèmes | Linux : vue et panneau visibles (capture ci-dessus). Windows et macOS : compilés et lancés en CI (job `spike-tauri-wgpu.yml`, matrice trois systèmes) ; voir l'artefact `mesures.json` de chaque système. |
| REQ-02 redimensionnement | 5 redimensionnements scriptés (960×800 → 580×600 → 1 080×900 → 680×700 → 960×800) : la surface est reconfigurée à chaque fois, 0 erreur de surface, ni image déformée ni zone noire. |
| REQ-03 DPI | Le code suit `ScaleFactorChanged` et rend en pixels physiques ; non vérifiable sur Xvfb (échelle 1,0). **À vérifier à la main.** |
| REQ-04 saisie | Essai scripté (xdotool) : glisser, molette et touche R reçus par la vue ; un clic dans le panneau ne l'atteint pas, et le curseur du panneau agit sur la vue par événement Tauri. |
| REQ-05 cadence | Linux, rendu logiciel lavapipe (CPU, sans GPU) : 46 à 49 i/s, trame p50 20 ms, p99 38 à 49 ms. Sans signification pour un GPU intégré. **À mesurer à la main** (le panneau affiche la cadence en direct). |
| REQ-06 décision | Tauri confirmé avec les trois conditions ci-dessus. |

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
