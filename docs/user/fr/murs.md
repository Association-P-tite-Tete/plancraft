---
title: Tracer des murs
help_id: guide.walls
order: 3
---

Les murs et les cloisons se tracent point par point, puis se coupent, se joignent, se prolongent ou
se décalent.

## Tracer

1. Choisissez l'outil **{{t:tool-wall}}**.
2. Cliquez le point de départ puis chaque angle ; la longueur se tape au clavier pendant le
   tracé. Un clic sur le premier point ferme le contour. Les angles se calent tous les 15° : Alt
   maintenu laisse la souris libre, F10 coupe ou remet ce réglage.
3. Échap termine le tracé. Chaque segment devient un mur (`wall.create`).

![Murs tracés](/guide/captures/fr/murs.png)

## Épaisseur et composition

Sélectionnez un mur : le panneau de droite montre son épaisseur, sa hauteur et son type. Un type
de mur décrit les couches (structure, isolant, parement) ; changez-le avec `wall.set_type`. Les
cloisons et doublages sont des murs d'un type plus mince.

## Modifier

- Glissez une extrémité pour déplacer un angle, puis celle du mur voisin pour refermer la pièce
  (`wall.update`).
- Supprimez un mur avec la touche Suppr (`wall.delete`) ; les portes et fenêtres qu'il porte
  partent avec lui, et l'annulation les rend.

## Démolir

Pour marquer un mur à démolir ou noter une fissure, voir [rénovation](renovation.md).

Voir aussi : [ouvertures](ouvertures.md), [pièces](pieces.md), [structure](structure.md).
