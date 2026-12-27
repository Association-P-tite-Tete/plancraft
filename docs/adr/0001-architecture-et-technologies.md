# ADR 0001 — Architecture logicielle et choix technologiques

- Statut : **accepté** le 2026-12-05 par Cédric (Tauri 2 retenu ; plan B 100 % Rust conservé)
- Date : 2026-12-04
- Remplace : la section « Bibliothèques libres envisagées » de `docs/architecture.md`
- Versions et licences relevées sur crates.io le 2026-12-04

## 1. Contexte et exigences

PlanCraft doit tourner sur bureau (Windows, macOS, Linux), dans le navigateur, puis sur tablette,
avec la **meilleure performance 3D possible sur chaque environnement**. Les exigences qui pèsent
sur l'architecture :

1. **Bibliothèques éprouvées, sans mauvaise surprise.** Un projet précédent a souffert d'un noyau
   géométrique et de bibliothèques immatures (noyau maison, dépendances lourdes ou bancales). On ne
   développe pas soi-même ce qui existe en mieux, et on n'adopte pas une bibliothèque sans critères.
2. **Formats standard** en sortie et en entrée : IFC 4, DXF, PDF vectoriel, SVG, glTF, OBJ.
3. **Multilingue et normes de plusieurs pays** : textes, unités, formats de papier et règles
   (électricité, accessibilité, surfaces) changent selon le pays.
4. **Tout passe par le registre de commandes** (interface, CLI, MCP 2026-07-28).
5. **Licence du projet MIT OR Apache-2.0** : aucune dépendance liée sous GPL/LGPL/AGPL.
6. **Clean-room** : aucune source propriétaire, aucun nom de produit concurrent dans le code ni l'UI.

## 2. Principe directeur : un métier, pas un noyau de CAO

Un logiciel de bâtiment manipule surtout des **profils 2D extrudés** (murs, dalles, cloisons,
meubles), des **ouvertures** soustraites, quelques volumes inclinés (escaliers, rampants, toiture)
et des réseaux (polylignes). Il n'a pas besoin de surfaces gauches, de congés ni de NURBS, qui sont
précisément ce qui rend les noyaux B-rep fragiles et lourds.

Décision : **géométrie « 2,5D d'abord »**. Le modèle reste paramétrique (données), la géométrie se
calcule en deux étages :

1. **2D exacte** : empreintes, jonctions de murs, découpes, surfaces de pièces, par booléens de
   polygones robustes en coordonnées entières (mm ou 1/10 mm). Déterministe, rapide, testable.
2. **3D par extrusion** des résultats 2D, puis booléens maillés **seulement** quand c'est
   nécessaire (trémies, escaliers, rampants, toiture), avec une bibliothèque de booléens robustes.

Aucun noyau B-rep n'est une dépendance du cœur. Si un jour l'échange STEP ou des formes libres
sont demandés, ce sera un **module optionnel** derrière une interface (voir §9).

Chaque bibliothèque externe est encapsulée derrière un **trait interne** (`GeomBackend`,
`PdfWriter`, `IfcWriter`…) : remplacer une bibliothèque ne touche qu'un adaptateur.

## 3. Vue d'ensemble

```
                 ui/ (TypeScript, composants, icônes SVG, i18n)
                        |  appels = commandes du registre
 apps/desktop (Tauri 2)   apps/web (wasm32)   plancraft-cli   plancraft-mcp (rmcp, 2026-07-28)
            \                  |                   |                 /
             +------------ plancraft-commands (registre, schémas, annulation) ---+
                                     |
                       plancraft-model (bâtiment, versions de schéma)
                     /         |              |                \
       plancraft-geom   plancraft-rules   plancraft-i18n    plancraft-layout
       (2D + 3D)        (packs pays)      (Fluent + ICU4X)  (feuilles, cartouche)
            |                                                    |
       plancraft-render (wgpu)                     plancraft-io-* (ifc, dxf, pdf, svg, gltf, obj)
```

Règles de dépendance : le cœur (`model`, `commands`, `geom`, `rules`, `i18n`, `layout`, `io-*`)
**compile en wasm32 sans tokio ni accès disque** ; les entrées-sorties système vivent dans les
applications (`desktop`, `cli`, `mcp`). `render` ne dépend que du modèle et de la géométrie.

## 4. Rendu 3D et 2D optimisé par environnement

**Choix : `wgpu` 30.x** (MIT OR Apache-2.0, mise à jour 2026-11-12). C'est l'implémentation WebGPU
de Firefox, Deno et Servo : très utilisée, financée, suivie. Un seul moteur de rendu, mais le
backend natif de chaque plateforme :

| Environnement | Backend wgpu | Profil de qualité par défaut |
|---|---|---|
| Windows | DirectX 12 (Vulkan en secours) | « Bureau » : MSAA 4x, ombres, occlusion ambiante, 60 i/s+ |
| macOS, iPad | Metal | « Bureau » ou « Mobile » selon le GPU détecté |
| Linux | Vulkan (GL en secours) | « Bureau » |
| Navigateur récent (Chrome, Edge, Safari 26, Firefox Windows/Mac) | WebGPU | « Web » |
| Navigateur sans WebGPU (Firefox Linux, anciens) | WebGL2 via backend GLES | « Minimal » : pas d'ombres, géométrie simplifiée |

Mécanismes de performance prévus dès la conception (pas en optimisation tardive) :
- **Détection des capacités** au démarrage (`adapter.get_info()`, limites, fonctionnalités) et choix
  automatique du profil, modifiable par l'utilisateur ; mesure du temps de trame et
  **dégradation dynamique** (résolution, ombres) si on passe sous la cible.
- **Instanciation** des objets répétés (meubles, appareillage électrique, menuiseries).
- **Lots par matériau**, frustum culling, niveaux de détail pour le mobilier importé.
- **Rendu à la demande** : on ne redessine que si la vue ou le modèle change (batterie, portables).
- Calcul de géométrie **hors du fil de rendu** (threads natifs ; Web Worker en wasm).
- **Plan 2D sur le GPU** aussi : tracés pavés par `lyon` 1.0 (MIT OR Apache-2.0), textes par
  `glyphon` 0.12 (MIT OR Apache-2.0 OR Zlib). Même pipeline pour plan, élévations, coupes.
- Le PDF et le SVG ne passent **pas** par le GPU : ils sont générés en vectoriel depuis le modèle
  (§6), pour un rendu exact à l'échelle.

Budgets à tenir (tests de performance en CI, à fixer dans S00.1) : ouverture d'une maison de
90 m² < 2 s ; 60 i/s en 3D sur GPU intégré récent ; 120 i/s en navigation plan ; paquet wasm
compressé < 15 Mo hors bibliothèque d'objets.

**Shaders et calcul GPU** : wgpu exécute nos propres shaders (WGSL, traduits par `naga` vers
HLSL, MSL, SPIR-V ou GLSL selon la plateforme), y compris les **compute shaders** (calcul généraliste
sur GPU : tri de transparence, occlusion, culling, éclairage). Le lancer de rayons matériel (ray
query) et les mesh shaders existent en **fonctions expérimentales** (DX12, Vulkan, Metal) : on les
active seulement si l'adaptateur les annonce, jamais comme prérequis.

**NPU** : aucune API graphique n'utilise le NPU, qui sert à l'inférence d'IA. Il sera exploité
pour l'IA locale (reconnaissance de plan scanné, segmentation de photo, débruitage des rendus) via
ONNX Runtime (`ort` 2.0, MIT OR Apache-2.0, encore en RC) et ses fournisseurs d'exécution :
Windows ML / DirectML et QNN, OpenVINO, VitisAI (Windows), CoreML (Apple), NNAPI (Android), avec
repli GPU puis CPU. Module optionnel `plancraft-ai-local`, après le MVP.

### Grands ensembles (immeubles, programmes de logements)
Le modèle doit tenir un immeuble de plusieurs centaines de logements sans ralentir :
- **Recalcul incrémental** : graphe de dépendances entre objets, seul ce qui change est recalculé.
- **Index spatial** `rstar` 0.14 (MIT OR Apache-2.0) pour la sélection, l'accrochage et le culling.
- **Chargement par niveau et par bâtiment** ; un niveau non affiché garde seulement sa boîte
  englobante et un maillage simplifié.
- **Logements types** : un logement répété est une instance (même géométrie, transformation
  différente), en 3D comme dans le fichier.
- **Culling sur GPU** (compute shader) et niveaux de détail automatiques.
- Banc de performance en CI sur un immeuble de test R+8, 120 logements, en plus de la maison.

Rendus photoréalistes (V1, S06.5) : hors du temps réel, module séparé à choisir plus tard ; on ne
contraint pas le moteur temps réel pour eux.

## 5. Géométrie

| Besoin | Choix | Licence, version, état | Pourquoi |
|---|---|---|---|
| Booléens et décalages de polygones 2D | **`i_overlay`** 9.2 | MIT OR Apache-2.0, maj 2026-11-27 | Pur Rust, arithmétique entière robuste, moteur des booléens de `geo`, compile en wasm |
| Algorithmes 2D (aires, triangulation, simplification) | **`geo`** 0.34 | MIT OR Apache-2.0, maj 2026-11-30 | Référence de l'écosystème georust |
| Pavage de tracés et hachures | **`lyon`** 1.0 | MIT OR Apache-2.0 | Stable (1.0), éprouvé |
| Booléens 3D maillés | **Manifold** (C++, Apache-2.0) via liaison `manifold3d` 0.4 (MIT OR Apache-2.0, maj 2026-11-13) | Bibliothèque utilisée par OpenSCAD et Blender, booléens garantis sans trou, version wasm officielle | Robustesse prouvée à grande échelle |
| Secours pur Rust | `boolmesh` 0.2 | MPL-2.0 (copyleft au fichier, compatible en dépendance non modifiée) | Même algorithme, sans C++ ; à garder en option |

Points d'attention :
- La liaison Rust de Manifold est communautaire et récente. Si elle ne suit pas, on écrit notre
  propre FFI fine sur l'API C officielle de Manifold (petite surface : construire, booléen,
  extraire le maillage). C'est le premier test à faire (§10).
- Unités internes : **millimètres**, `f64` en 3D, entiers en 2D pour les booléens. Les unités
  affichées dépendent de la locale (§7).

Écartés : `truck` (pas de publication depuis 2024-09), `opencascade` 0.3 (LGPL-2.1, C++ très lourd,
wasm de plusieurs dizaines de Mo, API ancienne), Fornjot (projet arrêté), noyau B-rep maison.

## 6. Formats d'échange et documents

| Format | Choix | Licence | Remarque |
|---|---|---|---|
| Projet `.plancraft` | ZIP (`zip` 9.9, MIT) + `project.json` (serde) dont le schéma JSON est publié (`schemars` 1.2, MIT) | MIT | Versionné, migrations testées |
| **PDF export** (A4 → A0, vectoriel) | **`krilla`** 0.8 | MIT OR Apache-2.0, maj 2026-06 | PDF 1.4 à 2.0, profils validés **PDF/A-1, A-2, A-3, A-4** (archivage) et **PDF/UA-1** (accessibilité). **Pas de PDF/X** (prépresse imprimeur) : inutile pour les traceurs de plans, à ajouter par contribution amont si un besoin réel apparaît. Remplace `printpdf` |
| PDF import (calque de décalque) | **`hayro`** 0.9 (pur Rust, même auteur que krilla) ; `pdfium-render` 0.9 (MIT OR Apache-2.0, binaire PDFium BSD) en secours sur bureau | MIT OR Apache-2.0 | hayro compile en wasm, pas de binaire à embarquer |
| SVG export et icônes | écriture directe ; lecture et rasterisation par `resvg` 0.50 | MIT OR Apache-2.0 | |
| **IFC 4** (puis 4.3) export | **écrivain maison** (format texte STEP ISO 10303-21) généré depuis le schéma IFC officiel publié par buildingSMART | — | Aucun crate Rust IFC mûr (`ifc_rs` en alpha, figé depuis 2024). L'écriture est simple ; la difficulté est le mapping, qui est notre métier |
| IFC validation | **IfcOpenShell** (LGPL-3.0) **uniquement en CI**, comme outil externe, jamais lié | LGPL hors produit | Relit chaque IFC produit par les tests |
| IFC import (V1) | lecteur maison (même analyseur STEP) ; `web-ifc` (MPL-2.0) à évaluer pour le navigateur | | |
| DXF | **`dxf`** 0.6 | MIT | Calques par catégorie |
| **DWG** | **DXF en natif** (format documenté publiquement, lu par tous les logiciels de DAO) + **IFC** (norme ISO 16739). Le DWG passe par un **convertisseur externe appelé en processus séparé** : `dwg2dxf`/`dxf2dwg` de LibreDWG (GPL-3.0, jamais lié ni intégré au binaire) ou un convertisseur gratuit déjà installé par l'utilisateur. Commande `io.dwg.convert` qui détecte l'outil présent | GPL hors produit | Lire et écrire du DWG est légal (interopérabilité) ; seule la licence de la bibliothèque pose problème. Conforme à S12.4 révisée (PR #171) |
| glTF 2.0 import/export | **`gltf`** 1.4 (MIT OR Apache-2.0) en lecture, écrivain maison simple en sortie | | Le crate n'a pas bougé depuis 2024 mais le format est figé ; à surveiller |
| OBJ | `tobj` 4.0 (MIT) | | |
| Nuages de points E57 (V2, scans) | `e57` 0.11 (MIT) | | |

## 7. Multilingue et normes par pays

- **Textes de l'interface et des documents** : Project Fluent (`fluent-bundle` 0.16, Apache-2.0 OR
  MIT ; `fluent` en JS côté UI). Fichiers `.ftl` par langue dans `locales/<lang>/`. Fluent gère
  pluriels, genres et variantes sans code.
- **Nombres, dates, tri, unités** : ICU4X (`icu` 2.4, licence Unicode-3.0, permissive, utilisée
  par Firefox et Chrome). Le modèle reste en mm ; l'affichage suit la locale (métrique, impérial,
  séparateur décimal).
- **Normes** : `plancraft-rules` définit des **packs de règles par pays** activés par projet
  (`project.locale = fr-FR`, `project.rules = ["fr/nfc15-100", "fr/carrez", …]`). Chaque règle est
  une commande de contrôle (`check.*`) avec sa source publique citée (Légifrance, AFNOR, etc., cf.
  E18). Le premier pack est la France ; Belgique, Suisse, Canada viennent ensuite sans toucher au
  cœur. Formats de papier ISO et ANSI, cartouches par pays, symboles électriques par pays (UTE/IEC).
- Le détail de l'internationalisation est traité dans son propre fil ; cet ADR fixe seulement les
  bibliothèques et l'emplacement dans l'architecture.

## 8. Applications et interface

**Recommandation : Tauri 2 + interface web, moteur Rust partagé.**

- **Bureau** : Tauri 2.13 (Apache-2.0 OR MIT, maj 2026-11-28 ; mobile iOS/Android stable en v2).
  Le cœur Rust est appelé en natif. La **vue 3D/plan est une surface wgpu native** (Vulkan, Metal,
  DX12) placée dans la fenêtre ; l'interface (panneaux, barres d'outils) est en HTML autour.
  Raison : la webview Linux (WebKitGTK) n'a toujours pas WebGPU, et une vue rendue dans la webview
  perdrait la performance native.
- **Navigateur** : le même cœur en wasm32 ; wgpu dessine dans un `<canvas>` (WebGPU, ou WebGL2).
  Même interface web, même code.
- **Tablette et téléphone** : Tauri mobile, profil de rendu « Mobile ». Après le MVP. Le montage du
  bureau ne s'y transpose pas : les webviews enfants (`Window::add_child`) sont réservées au
  bureau. S00.12 compare l'application navigateur embarquée et une vue native à côté d'une seule
  webview ; S25.11 à S25.16 couvrent la construction et la distribution.
- **Interface** : TypeScript + un cadre léger et compilé (**Svelte**, choisi le 2026-12-06 ;
  Solid écarté), icônes SVG maison, i18n Fluent. Une interface web permet le multilingue, les
  icônes, l'accessibilité et une interface **différente par environnement** (souris, tactile,
  stylet) sans réécrire le cœur.
- **Point à prouver** : l'empilement surface native + webview dans une même fenêtre est connu
  (exemple `wgpu` de `wry`, la brique de Tauri), mais la transparence a des soucis signalés sous
  Windows. On évite la superposition : la vue occupe sa zone, les panneaux sont à côté, et les
  éléments flottants dans la vue (cotes, poignées, menus contextuels) sont dessinés par wgpu.

Comparaison :

| Critère | Tauri 2 + interface web | 100 % Rust (egui ou iced) |
|---|---|---|
| Performance de la vue 3D | Identique (wgpu natif dans les deux cas) | Identique |
| Performance des panneaux | Webview : bonne, un peu plus de mémoire (≈ 50 à 100 Mo) | Excellente, plus léger |
| Même interface bureau et navigateur | Oui, le même code HTML | Oui (egui et iced compilent en wasm), rendu moins « web » |
| Interface novatrice, animations, icônes SVG, tactile | Très riche (tout l'écosystème web) | Possible mais tout est à construire |
| Multilingue, écriture droite-à-gauche, accessibilité | Mûrs (navigateur) | Partiels (AccessKit, RTL limité) |
| Nombre de langages | Deux (Rust + TypeScript) | Un seul (Rust) |
| Intégration vue 3D / panneaux | À prouver (spike §10-1) | Native, sans risque |
| Contributeurs potentiels | Très nombreux (web) | Plus rares |

**Alternative** : interface 100 % Rust immédiate (`egui` 0.38, MIT OR Apache-2.0, très active) ou
retenue (`iced` 0.14, MIT). Plus simple (un seul langage, une seule fenêtre GPU), mais interface
moins riche, i18n et accessibilité moins avancées. C'est le **plan B** si le test §10-1 échoue.
`Slint` est écarté : GPL-3.0 ou licence propriétaire, incompatible avec notre licence.

## 9. IA, CLI et MCP

- Serveur MCP : **`rmcp`** 3.12 (Apache-2.0, SDK officiel, maj 2026-12-02), qui implémente la
  spécification stable **2026-07-28**. Attention relevée : selon certaines versions, la version de
  protocole annoncée par défaut est encore 2025-11-25. On **fixe explicitement** 2026-07-28 et un
  test de conformité refuse toute autre version, `initialize`, session, HTTP+SSE, Roots, Sampling
  et Logging.
- Les schémas JSON des commandes (`schemars`) alimentent à la fois MCP, la CLI (`clap`) et la
  documentation `docs/commands.md` (génération, pas de double saisie).
- Opérations longues (rendu HD, PDF A0, IFC) : extension Tasks ; le cœur expose des opérations
  annulables avec progression, indépendantes de tokio.

## 10. Preuves à faire avant de coder les stories (spikes, 1 à 2 jours chacun)

1. **Fenêtre Tauri + surface wgpu + panneaux HTML** sur Windows, macOS, Linux : redimensionnement,
   DPI, saisie souris/clavier dans la vue. Échec → plan B egui/iced.
   → **Fait (S00.7)** : Tauri confirmé sous conditions, vue + panneau vérifiés sur les trois
   systèmes en CI (saisie par greffon wry, panneaux en webviews enfants à côté de la vue,
   fenêtre X11 enfant sous Linux, surface créée sur le fil principal). DPI et 60 i/s sur GPU
   intégré à vérifier à la main. Voir `docs/spikes/tauri-wgpu.md`.
2. **Manifold en Rust natif et wasm32** : 1 000 murs avec ouvertures, mesure du temps et de la
   taille wasm. Échec → `boolmesh`.
   → **Fait (S00.8)** : Manifold confirmé via `manifold3d` 0.4.2 ; 1 000 murs en ~0,1 s en natif
   et en navigateur, module wasm 108 Kio gzip (LLVM 21 requis). Voir `docs/spikes/manifold.md`.
3. **PDF A0 vectoriel** avec `krilla` : plan de 90 m² hachuré et coté, temps de génération et
   rendu dans 3 lecteurs.
   → **Fait (S00.9)** : krilla confirmé ; plan A0 en ~5 ms, échelle juste à 0,00 mm, 3 lecteurs
   sans avertissement, PDF/A-2b validé par veraPDF. Hachures en traits réels. Voir `docs/spikes/krilla-a0.md`.
4. **IFC 4** minimal (mur, dalle, porte, espace) relu sans erreur par IfcOpenShell en CI.
   → **Fait (S00.10)** : écrivain maison sans dépendance confirmé ; 0 erreur IfcOpenShell,
   géométrie exacte. S12.2 estimée à 8-12 jours. Voir `docs/spikes/ifc-min.md`.
5. **MCP 2026-07-28** : `server/discover` et un outil, testés avec le banc de conformité officiel.
   → **Fait (S00.11)** : rmcp 3.12.1 confirmé, version fixée par `supported_protocol_versions` ;
   banc officiel pas encore publié pour 2026-07-28. Voir `docs/spikes/mcp-rmcp.md`.

Ces spikes deviennent des stories `S00.x` dans le backlog (à intégrer par le fil BMAD).

## 10 bis. Règles de performance tirées d'un projet précédent

Problèmes mesurés sur un projet de CAO 3D antérieur (Rust, wgpu) et la règle qui les évite ici.
Chaque règle a un test automatique.

| Problème constaté | Règle PlanCraft | Test |
|---|---|---|
| Occlusion ambiante à 32 échantillons par pixel recalculée à chaque image, y compris en rotation : +58 % de temps GPU, pointes à 49 ms, saccades sur GPU modeste | **Qualité adaptative au mouvement** : tout effet coûteux (occlusion ambiante, ombres douces, anticrénelage temporel) passe en qualité réduite pendant l'interaction et revient en qualité pleine après 0,25 s d'immobilité. Image fixe, captures et exports toujours en qualité pleine | Banc GPU : temps de trame en rotation continue, percentile 99 et pas seulement la moyenne |
| Cache du modèle jeté à chaque mise à jour du logiciel : réouverture de 0,44 s à 3,4 s | **Cache adressé par contenu** (empreinte du projet + version du format de cache) ; une mise à jour migre ou reconstruit en arrière-plan, sans bloquer l'ouverture | Test « ouvrir, mettre à jour la version, rouvrir » avec budget de temps |
| Temps de compilation élevé | Découpage en crates fines (§3), profil `perf` (release + symboles) pour les mesures, éditeur de liens rapide et cache de compilation en CI, budget de temps de build suivi | Temps de build de la CI publié à chaque PR |
| Recherches de coût quadratique à chaque image sur les gros modèles | **Aucun parcours O(n²) dans la boucle d'image** : index spatial (`rstar`), tables de correspondance par identifiant | Banc « immeuble R+8 » (§4) : temps de trame stable quand le modèle double |
| Interface qui dessine des éléments hors écran (listes, frises) | **Listes virtualisées** dans l'interface : seuls les éléments visibles sont rendus | Test de l'interface avec 10 000 éléments |

## 11. Politique des dépendances (outillée en CI)

- `cargo-deny` : liste blanche de licences (MIT, Apache-2.0, BSD-2/3, ISC, Zlib, Unicode-3.0,
  MPL-2.0 sans modification) ; GPL, LGPL et AGPL refusées dans le produit ; avis de sécurité
  (`cargo-audit`) bloquants.
- Critères d'entrée d'une bibliothèque, notés dans la PR qui l'ajoute : publication depuis moins de
  12 mois, plus d'un mainteneur ou une organisation derrière, compile en wasm32 si elle est dans le
  cœur, utilisateurs connus, licence compatible.
- Toute bibliothèque est derrière un adaptateur interne ; aucune n'apparaît dans les types publics
  du modèle.
- Revue annuelle des dépendances (maintenance, alternatives).

## 12. Décisions (validées le 2026-12-05)

1. Géométrie « métier 2,5D », sans noyau B-rep, pensée pour les grands ensembles (§2, §4, §5) : **validé**.
2. Tauri 2 + interface web + vue wgpu native, plan B egui/iced (§8) : **validé (Tauri)**.
3. DXF + IFC en natif, DWG par convertisseur externe en processus séparé (§6) : **validé**.
4. krilla pour l'export PDF, écrivain IFC maison validé par IfcOpenShell en CI (§6) : **validé**.
5. Leçons du projet précédent intégrées en §10 bis.

## Sources (consultées le 2026-12-04)
- crates.io : versions, dates et licences de chaque crate cité.
- Prise en charge WebGPU des navigateurs : https://web.dev/blog/webgpu-supported-major-browsers ;
  https://github.com/gpuweb/gpuweb/wiki/Implementation-Status
- WebKitGTK sans WebGPU : https://bugs.webkit.org/show_bug.cgi?id=257694 ;
  https://github.com/tauri-apps/tauri/issues/6381
- Exemple wgpu sous webview : https://docs.rs/crate/wry/latest/source/examples/wgpu.rs
- Manifold : https://github.com/elalish/manifold
- LibreDWG (GPL-3.0) : https://en.wikipedia.org/wiki/LibreDWG
- IfcOpenShell (LGPL-3.0) : https://wiki.osarch.org/index.php/IfcOpenShell
- web-ifc (MPL-2.0) : https://github.com/ThatOpen/engine_web-ifc
- SDK MCP Rust : https://github.com/modelcontextprotocol/rust-sdk
- ICU4X : https://github.com/unicode-org/icu4x ; Fluent : https://github.com/projectfluent/fluent-rs
- Tauri 2 : https://v2.tauri.app/release/tauri/v2.13.0/
