---
title: Niveaux
help_id: guide.levels
order: 6
---

## Ajouter un niveau

Un projet commence avec un rez-de-chaussée. Ajoutez un étage ou un sous-sol avec `level.create` :
hauteur d'étage et épaisseur de plancher se règlent avec `level.update`.

![Niveaux](/guide/captures/fr/niveaux.png)

## Changer de niveau

Le sélecteur de niveau de la barre d'outils change le niveau dessiné. Le niveau du dessous peut
s'afficher en transparence pour caler les murs (`view.set_ghost_level`).

## Supprimer

`level.delete` retire un niveau et tout ce qu'il contient ; l'annulation le rend entier.

Voir aussi : [murs](murs.md), [pièces](pieces.md).
