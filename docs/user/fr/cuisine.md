---
title: Cuisine
help_id: guide.kitchen
order: 14
---

Alignez les meubles bas contre un mur, couvrez-les d'un plan de travail, puis posez l'évier et les appareils.

## Poser les meubles

1. Ouvrez **{{t:trade-kitchen-bath}}** et choisissez **{{t:tool-cabinet}}**.
2. Dans la barre du bas, choisissez le type (bas, haut, colonne) et la largeur.
3. Cliquez près d'un mur : le meuble s'y adosse.
4. Cliquez à côté pour le suivant : il se colle au premier.

Pour changer un meuble posé, cliquez-le avec l'outil Sélection : son type et ses mesures se règlent dans
**{{t:panel-inspector-name}}**.

![Cuisine](/guide/captures/fr/cuisine.png)

## Plan de travail

1. Choisissez **{{t:tool-worktop}}**.
2. Cliquez le premier meuble bas, puis les autres en tenant Maj.
3. Cliquez **{{t:commandbar-apply}}** : un seul plan de travail les couvre.

## Évier, plaque, four et réfrigérateur

1. Choisissez **{{t:tool-kitchen}}**.
2. Dans la barre du bas, choisissez le type d'appareil.
3. Cliquez à l'endroit voulu.

La plaque et l'évier percent le plan de travail, au milieu du meuble cliqué. Le four et le
lave-vaisselle entrent dans le meuble. Le réfrigérateur se met dos au mur ou dans une colonne.

Si la place manque, la plaque ou l'évier est réduit et la barre du bas l'indique : prenez un meuble
plus large pour garder la taille courante. Deux découpes ne se posent jamais au même endroit.

Pour deux éviers côte à côte, posez-les tous les deux avec cet outil. Un évier pris dans la
bibliothèque à moins d'un mètre d'un évier de cuisine sans arrivée d'eau compte comme cette arrivée :
il n'apparaît pas dans la liste des sanitaires.

## Ce qui passe par l'assistant

Certains réglages n'ont pas encore de bouton : un [assistant](assistant.md) les fait pour vous.

- Une rangée de meubles posée d'un coup : `kitchen.run.create`.
- Le contrôle des passages et des distances : `kitchen.check`.
- Les élévations cotées des murs : `kitchen.elevations`.

Voir aussi : [plomberie](plomberie.md), [électricité](electricite.md),
[meubles et objets](bibliotheque.md).
