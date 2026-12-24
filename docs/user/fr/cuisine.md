---
title: Cuisine
help_id: guide.kitchen
order: 13
---

## Meubles

Posez les meubles bas, hauts et colonnes avec `kitchen.cabinet.place`, ou une rangée entière le
long d'un mur avec `kitchen.run.create`. Largeur, hauteur et façades se règlent avec
`kitchen.cabinet.update`.

![Cuisine](/guide/captures/fr/cuisine.png)

## Plan de travail et électroménager

- `kitchen.worktop.create` pose le plan de travail sur les meubles bas ; `kitchen.cutout.add`
  y découpe l'évier ou la plaque.
- `kitchen.appliance.place` pose four, plaque, lave-vaisselle, réfrigérateur.

## Vérifier et présenter

`kitchen.check` contrôle les besoins (prises, eau, évacuation) de chaque appareil ;
`kitchen.elevations` produit les élévations murales cotées de la cuisine.

Voir aussi : [plomberie](plomberie.md), [électricité](electricite.md).
