---
title: Niveaux
help_id: guide.levels
order: 7
---

Un projet commence avec un rez-de-chaussée. Les étages, le sous-sol et les combles s'ajoutent dans
le panneau **{{t:panel-levels-name}}**.

## Ajouter un niveau

1. Ouvrez le panneau **{{t:panel-levels-name}}** : bouton + à droite, ou menu
   **{{t:menu-view-panels}}**.
2. Cliquez **{{t:levels-add-above}}** ou **{{t:levels-add-below}}**.
3. Donnez un nom, puis cliquez **{{t:levels-add-ok}}**.

![Niveaux](/guide/captures/fr/niveaux.png)

## Changer de niveau

Les boutons de la barre du haut choisissent le niveau que vous dessinez ; quand il y en a trop pour la
barre, une liste les remplace. Pour caler les murs d'un étage sur ceux du dessous, choisissez **{{t:levels-ghost-below}}** dans **{{t:levels-ghost}}** : le niveau
voisin s'affiche en transparence.

**{{t:levels-roof}}**, en dernier dans la barre et en tête du panneau, montre tous les toits vus de
dessus, sur les murs en gris ([toiture](toiture.md)). Choisissez un niveau pour y revenir.

## Régler les hauteurs

Double-cliquez une valeur du tableau pour la changer : altitude, hauteur d'étage, épaisseur du
plancher. La hauteur sous plafond s'en déduit. Gardez **{{t:levels-propagate}}** coché pour que les étages du dessus suivent.

## Calques

L'onglet Calques masque ou verrouille une catégorie, par exemple les cotes ou les meubles.

## Supprimer

**{{t:levels-delete}}** retire un niveau et tout ce qu'il contient ; Ctrl+Z le rend entier. Le seul
niveau d'un projet ne se supprime pas.

Commandes pour un assistant : `level.create`, `level.update`, `level.delete`.

Voir aussi : [murs](murs.md), [structure](structure.md), [toiture](toiture.md).
