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

## Démolir et noter un désordre

- En mode avancé, l'outil **{{t:tool-renovation-demolish}}** (touche X) marque démoli l'élément existant
  cliqué ; un carré hachuré accompagne le pointeur (`phase.demolish`).
- L'outil **{{t:tool-defect-add}}** pose un repère numéroté (`defect.add`). Posé sur un mur, il le suit
  quand le mur bouge ; si le mur est supprimé, le repère reste à sa place.
  Copier un mur ne copie pas ses repères.
- Le panneau **{{t:panel-defects-name}}** liste les repères : déposez-y une photo sur une ligne, sa vignette
  s'affiche.

Voir aussi : [ouvertures](ouvertures.md), [pièces](pieces.md).
