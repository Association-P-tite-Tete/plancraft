---
title: Pièces et surfaces
help_id: guide.rooms
order: 4
---

## Pièces détectées

Un contour fermé de murs devient une pièce, sans action de votre part (`room.detect`). La liste des
pièces du niveau s'obtient par `room.list`.

![Pièces et surfaces](/guide/captures/fr/pieces.png)

## Nom et usage

Sélectionnez une pièce pour lui donner un nom et un usage (séjour, chambre, garage…) avec
`room.update`. L'usage compte pour les surfaces : un garage n'entre pas dans la surface habitable.

## Surfaces

`surface.report` donne la surface au sol et la surface habitable de chaque pièce et de chaque
niveau, selon la méthode de votre pays (surface habitable, loi Carrez, surface de plancher en
France). Les parties sous 1,80 m et les trémies d'escalier sont déduites, avec le motif.

Voir aussi : [murs](murs.md), [niveaux](niveaux.md).
