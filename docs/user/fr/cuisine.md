---
title: Cuisine
help_id: guide.kitchen
order: 13
---

Alignez les meubles bas contre un mur, couvrez-les d'un plan de travail, puis posez la plaque.

## Poser les meubles bas

1. Ouvrez **{{t:trade-kitchen-bath}}** et choisissez **{{t:tool-cabinet}}**.
2. Cliquez près d'un mur : un meuble de 60 cm s'y adosse.
3. Cliquez à côté pour le suivant : il se colle au premier.

![Cuisine](/guide/captures/fr/cuisine.png)

## Plan de travail

1. Choisissez **{{t:tool-worktop}}**.
2. Cliquez un meuble bas, puis appuyez sur Entrée : le plan de travail le couvre.

## Plaque de cuisson

Choisissez **{{t:tool-kitchen}}** et cliquez à l'endroit voulu.

## Ce qui passe par l'assistant

Certains réglages n'ont pas encore de bouton : un [assistant](assistant.md) les fait pour vous.

- Un plan de travail continu sur plusieurs meubles : `kitchen.worktop.create`.
- Les meubles hauts, les colonnes et les autres largeurs : `kitchen.cabinet.place`,
  `kitchen.cabinet.update`, ou une rangée entière avec `kitchen.run.create`.
- Le four, le réfrigérateur, le lave-vaisselle : `kitchen.appliance.place`.
- Le contrôle des passages et des distances : `kitchen.check`.
- Les élévations cotées des murs : `kitchen.elevations`.

Voir aussi : [plomberie](plomberie.md), [électricité](electricite.md),
[meubles et objets](bibliotheque.md).
