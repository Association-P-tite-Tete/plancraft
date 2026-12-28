# Interface PlanCraft : principes et langage visuel

Statut : proposition v0.1, validée dans son principe le 2026-12-05. Sert de référence aux
stories d'interface de l'épique E14. Icônes : [`assets/icons/`](../../assets/icons/README.md).

Dessin original (clean-room) : les pictogrammes viennent des conventions de dessin du bâtiment
(symboles en plan, schémas normalisés) et d'aucun logiciel existant.

## 1. Six principes

1. **Le plan d'abord.** Le dessin occupe toute la place disponible. Les panneaux se rangent à côté
   de la vue et se replient ; ce qui flotte sur le plan (éventail d'outils, aperçus, poignées) est
   dessiné par le rendu lui-même et ne recouvre jamais l'objet en cours de modification (ADR 0001).
2. **Un métier, une couleur, un symbole.** La même couleur et la même pastille dans le rail
   d'outils, sur le plan, dans les légendes et sur les feuilles imprimées.
3. **Une seule barre de commande.** Cliquer un outil, taper, dicter ou demander à l'assistant
   aboutit à la même commande du registre, affichée en clair avec ses paramètres (INV-2).
4. **Simple ou avancé, même place.** Le mode simple retire des outils et des paramètres. Il ne
   déplace rien.
5. **Existant, démoli, projeté.** Les trois phases sont toujours visibles et se distinguent par le
   trait autant que par la couleur.
6. **Jamais la couleur seule, jamais de texte dans l'icône.** Chaque repère combine forme, trait et
   couleur. Les libellés restent du texte traduisible (INV-6) : ils peuvent s'allonger de 40 % et
   s'inverser en lecture droite-gauche sans redessiner.

## 2. Métiers

Onze métiers forment le rail principal, dans cet ordre : Structure, Ouvertures, Pièces et surfaces,
Électricité, Eau, Chauffage et ventilation, Cuisine et bains, Toiture, Cotation et vues, Mise en
page, Terrain. Mobilier s'ajoute quand son épique arrive. Couleurs : voir
`assets/icons/README.md`.

Au-dessus du plan, six filtres montrent ou masquent les métiers à l'écran (S24.21) : Murs, Pièces,
Électricité, Eau, Aménagement, Cotes, dans les couleurs du rail. Les feuilles et les exports les
ignorent.

Le rail et les palettes sont générés depuis le registre de commandes : une commande déclare son
métier, son icône et son niveau (simple ou avancé). Aucun outil n'existe seulement dans l'interface.

## 3. Phases

| Phase | Trait | Couleur par défaut |
| --- | --- | --- |
| Existant | plein | encre `#2B3440` |
| Démoli | pointillé sur aplat | jaune `#F2CD4A`, contour `#7A5600` |
| Projeté | plein | rouge `#C81E1E` |

Jaune pour ce qui tombe, rouge pour ce qui se construit : convention courante des plans de
rénovation. Les teintes dépendent du profil pays (S23.5) et restent modifiables.

## 4. Barre de commande

Présente sur tous les écrans (sous le plan au bureau et sur tablette, en bas sur téléphone). De
gauche à droite :

1. la pastille et le nom traduit de l'outil actif ;
2. une pastille modifiable par paramètre (clavier, doigt, voix) ;
3. le nom stable de la commande (`wall.create`), identique en CLI et en MCP, jamais traduit ;
4. dicter ;
5. demander à l'assistant, qui propose des commandes que l'on valide avant exécution.

Bande sombre à coins arrondis sous la vue (jetons `bar.*`). Ce qui dépend de l'outil défile au
milieu ; la sélection et l'outil actif à gauche, la recherche, dicter et demander à droite restent
en vue.

## 5. Typographie

Trois polices libres (SIL OFL) : Space Grotesk pour les titres, Inter pour les libellés et les
textes, JetBrains Mono pour les noms de commande et les cotes (chiffres à chasse fixe, alignés dans
les tableaux). Polices embarquées dans l'application, aucun chargement réseau.

## 6. Selon l'environnement

| Environnement | Usage principal | Ce qui change |
| --- | --- | --- |
| Bureau (souris, clavier) | produire les plans d'exécution | rail à gauche, palette du métier, inspecteur + contrôles + journal à droite, vue 3D liée, raccourcis clavier |
| Tablette (stylet, doigts) | dessiner et corriger sur place | rail replié en éventail sous le pouce, dans le coin choisi ; stylet = dessiner, un doigt = déplacer, deux doigts = zoomer ; un trait à main levée est reconnu en mur ou cloison, à valider |
| Navigateur | même atelier qu'au bureau, plus un mode revue | lien partagé en lecture et commentaires : filtres par métier, mesure, commentaires épinglés, questions au plan |
| Téléphone (une main) | chantier | tout en bas de l'écran ; demande vocale dont le résultat est montré en aperçu et validé ; relevé guidé mur par mur, télémètre connecté en option |

Cibles tactiles d'au moins 44 px. Aucune fonction n'est réservée à un environnement : seules la
disposition et les entrées changent.

## 7. Accessibilité

Contraste d'au moins 4,5:1 pour le texte et 3:1 pour les éléments graphiques, tout au clavier au
bureau, noms accessibles sur chaque bouton à icône, états jamais portés par la seule couleur.

Une fenêtre posée sur la page (Préférences, À propos, Imprimer, Exporter) emploie l'action
`use:modal` de `apps/shared/ui/a11y/modal.js`, avec `role="dialog"` et `aria-modal="true"` : le
clavier y entre à l'ouverture, Tab n'en sort pas, et il revient d'où il venait à la fermeture. Si
deux fenêtres se superposent, celle du dessus tient seule le clavier.

## 8. Présentation de la fenêtre

Validée sur image le 2026-12-24 (S24.25). Fonds blancs pour la barre du haut, le rail et le panneau
de droite, gris très clair autour de la vue.

| Bande | Contenu |
| --- | --- |
| Barre du haut, 56 px | projet, niveaux, Existant ou Projet, Simple ou Avancé, annuler, rétablir, Exporter |
| Rail, 92 px environ | une pastille et un nom entier par métier, sans barre de défilement ; le métier ouvert sur fond teinté |
| Palette | titre du métier, puis icône, nom et raccourci de chaque outil ; l'outil actif sur fond blanc cerné |
| Au-dessus de la vue | onglets de vues, partage, Tout voir ; filtres par métier sur le plan, outils de la vue 3D sur la 3D (S24.24), chacun sur sa moitié quand la vue est partagée |
| Sous une vue 3D, 44 px | soleil : date, heure au curseur, ombres (S24.24) |
| Panneau de droite, 400 px | onglets soulignés sur une ligne ; l'onglet ouvert porte le bouton « fermer » |
| Barre d'état, 30 px | projet, enregistrement, échelle, zoom, curseur, légende des phases |

- Un choix parmi quelques valeurs s'écrit en boutons groupés (`Segmented.svelte`), la valeur en
  cours pleine. Des niveaux trop nombreux pour la barre passent dans un menu.
- Une fenêtre de moins de 1 440 px réduit la palette, puis, sous 1 280 px, le panneau de droite :
  la vue garde sa place (`apps/desktop/src/layout.rs` et la grille de `apps/web/src/Shell.svelte`).
- Couleurs, arrondis et espacements viennent de `design/tokens.json` ; `tokens_check.py` refuse une
  couleur ou un arrondi écrits en dur dans les styles.
