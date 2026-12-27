---
title: Pièces et surfaces
help_id: guide.rooms
order: 5
---

Dès que des murs forment un contour fermé, la pièce se colore et sa surface s'écrit au milieu.

![Pièces et surfaces](/guide/captures/fr/pieces.png)

Aucune surface ne s'affiche ? Le contour n'est pas fermé : rapprochez les bouts de mur, voir
[résoudre un problème](depannage.md).

## Nom et usage

1. Cliquez **{{t:tool-select}}**, puis l'intérieur de la pièce.
2. Dans **{{t:panel-inspector-name}}**, écrivez son nom et choisissez son usage : séjour, chambre, garage…

L'usage compte pour les surfaces : un garage n'entre pas dans la surface habitable.

## Surfaces

Le panneau **{{t:panel-rooms-name}}** donne deux surfaces : au sol, et habitable selon la méthode de
votre pays. Les parties sous 1,80 m et les trémies d'escalier sont déduites de la surface habitable. `surface.report` donne
le détail, avec le motif de chaque déduction.

## Panneau Pièces

Dans **{{t:menu-view-panels}}**, le panneau **{{t:panel-rooms-name}}** liste les pièces du niveau
avec leurs surfaces. Un clic sélectionne la pièce et la cadre, un double clic la renomme. Cochez
des pièces puis ouvrez **{{t:panel-lots-title}}** pour les réunir en un lot.

## Tantièmes

L'onglet **{{t:panel-shares-title}}** répartit une base (1000, 10000…) entre les lots selon leur
surface pondérée (`shares.compute`). Chaque usage de pièce a son coefficient, et chaque lot un
coefficient de situation (étage, orientation, vue) : en mode avancé, modifiez-les dans le tableau
(`weighting.set`). La somme des tantièmes égale la base.
Une pièce non fermée n'est pas comptée : le panneau et le fichier exporté la signalent. Le tableau s'exporte en tableur
(`shares.export`). Les coefficients fournis sont indicatifs : le géomètre valide la répartition.

![Onglet Tantièmes : coefficients et parts de deux lots](/guide/captures/fr/pieces-tantiemes.png)

## Matériaux

Le panneau **{{t:panel-materials-name}}** liste les matériaux du projet puis de la bibliothèque,
avec la surface posée de chacun. Choisissez un matériau, puis cliquez une face avec le
**{{t:tool-brush}}** (touche B) : le sol d'une pièce, un côté de mur, dans le plan ou en 3D
(`material.apply`). La **{{t:tool-eyedropper}}** (touche I) reprend le matériau d'une face ;
**{{t:material-panel-remove}}** l'enlève. Repris sans choisir de matériau, le pinceau garde le dernier.

![Panneau Matériaux : parquet affecté au sol du séjour, avec sa surface](/guide/captures/fr/pieces-materiaux.png)

Voir aussi : [murs](murs.md), [niveaux](niveaux.md).
