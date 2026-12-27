# Icônes PlanCraft

Jeu d'icônes original, dessiné pour PlanCraft (clean-room : aucun pictogramme repris d'un logiciel
ou d'un jeu d'icônes existant). Licence : MIT OR Apache-2.0, comme le reste du dépôt.

Principes et usage : [`docs/design/interface.md`](../../docs/design/interface.md).

## Trois styles, un seul langage

| Dossier | Style | Usage |
| --- | --- | --- |
| `metiers/` | **Pastille** : dessin blanc sur un carré à la couleur du métier | rail des métiers, filtres, légendes, cartouches |
| `outils/` | **Calque** : l'objet tel qu'on le dessine en plan | palettes d'outils, barre de commande, inspecteur, application |
| `objets/` | **Volume** : petite maquette ombrée vue de trois quarts | vignettes de la bibliothèque d'objets |

`manifest.json` liste chaque icône : identifiant, style, fichier, famille, couleur d'accent, libellé
français de référence (le libellé affiché vient des catalogues de traduction, jamais du fichier) et,
quand elle existe, la commande pressentie (`command_hint`, indicatif tant que la commande n'est pas
au registre).

## Règles de dessin

- Grille de 32, zone utile de 26, marge de 3. Aucun texte ni chiffre dans une icône.
- **Encre** `#15202B` : contour de la forme. L'application la remplace pour le thème sombre.
- **Trait épais** (bouts droits, angles vifs) : le bâti, c'est-à-dire murs, dalles, toitures.
- **Trait fin** (1,5 à 1,8, bouts arrondis) : équipements et actions.
- **Aplat** : couleur du métier à 22 % d'opacité, pour l'emprise au sol.
- **Accent** : couleur du métier, pour ce qui se règle (charnière, sens, flèche, point de pose).
- **Pointillé** : ce qui est caché, vide, encastré ou démoli.
- Une pastille est le dessin en calque, en blanc, réduit à 77,5 % sur un carré arrondi (rayon 8).
- Un outil actif s'affiche comme une pastille ; un outil indisponible change aussi de contour.

## Couleurs des métiers

| Métier | Couleur |
| --- | --- |
| Structure | `#15202B` |
| Ouvertures | `#8A5A1F` |
| Pièces et surfaces | `#3F7D20` |
| Électricité | `#C2410C` |
| Eau | `#0B6BCB` |
| Chauffage et ventilation | `#B23428` |
| Cuisine et bains | `#0F766E` |
| Toiture | `#7A4B2A` |
| Cotation et vues | `#6D3FC4` |
| Mise en page | `#4B5563` |
| Terrain | `#3F7D20` |
| Sélection (réservée à l'application) | `#D61F69` |

Toutes tiennent un contraste d'au moins 4,5:1 sur fond blanc.

## À faire avant usage dans l'application

- Vérifier les symboles électriques contre la norme publiée (épique E18) : ils en
  suivent l'esprit, pas encore la lettre.
- Affiner les objets en volume (formes en boîtes, sans courbes).
- Les symboles par pays (S23.5) viendront en variantes, sans modifier ce jeu de base.
