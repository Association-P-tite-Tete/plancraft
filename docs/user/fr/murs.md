---
title: Tracer des murs
help_id: guide.walls
order: 2
---

## Tracer

1. Choisissez l'outil **{{t:tool-wall}}**.
2. Cliquez le point de départ puis chaque angle ; la longueur se tape au clavier pendant le
   tracé. Un clic sur le premier point ferme le contour.
3. Échap termine le tracé. Chaque segment devient un mur (`wall.create`).

![Murs tracés](/guide/captures/fr/murs.png)

## Épaisseur et composition

Sélectionnez un mur : le panneau de droite montre son épaisseur, sa hauteur et son type. Un type
de mur décrit les couches (structure, isolant, parement) ; changez-le avec `wall.set_type`. Les
cloisons et doublages sont des murs d'un type plus mince.

## Modifier

- Glissez une extrémité pour déplacer un angle : les murs reliés suivent (`wall.update`).
- Supprimez un mur avec la touche Suppr (`wall.delete`) ; les portes et fenêtres qu'il porte
  partent avec lui, et l'annulation les rend.

Voir aussi : [ouvertures](ouvertures.md), [pièces](pieces.md).
