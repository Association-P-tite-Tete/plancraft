---
title: Niveaux
help_id: guide.levels
order: 6
---

## Ajouter un niveau

Un projet commence avec un rez-de-chaussée. Ajoutez un étage ou un sous-sol avec `level.create` :
hauteur d'étage et épaisseur de plancher se règlent avec `level.update`.

![Niveaux](/guide/captures/fr/niveaux.png)

Le panneau {{t:panel-levels-name}} fait la même chose à la souris : ajouter au-dessus ou en dessous,
modifier une hauteur par un double-clic, masquer ou verrouiller un calque.

## Changer de niveau

Le sélecteur de niveau de la barre d'outils change le niveau dessiné. Le niveau du dessous peut
s'afficher en transparence pour caler les murs (`view.set_ghost_level`).

## Supprimer

`level.delete` retire un niveau et tout ce qu'il contient ; l'annulation le rend entier. Le
seul niveau d'un projet ne peut pas être supprimé.

Voir aussi : [murs](murs.md), [pièces](pieces.md).
