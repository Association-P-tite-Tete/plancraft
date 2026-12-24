---
title: Coter le plan
help_id: guide.dimensions
order: 6
---

## Cotes automatiques

Les chaînes de cotes extérieures et intérieures se calculent depuis les murs et les ouvertures
(`dimension.auto`). Leur style (unité, précision, flèches) se règle avec `dimension.auto_style`.

![Plan coté](/guide/captures/fr/cotes.png)

## Cotes manuelles

Ajoutez une cote entre deux points ou deux murs avec `dimension.create` : elle reste attachée aux
objets et suit leurs déplacements. Une cote dont l'objet disparaît est retirée avec lui.

## Cotes temporaires

Pendant un déplacement, des cotes provisoires montrent les distances aux murs voisins
(`dimension.temporary`) ; tapez une valeur pour placer l'objet exactement.

Voir aussi : [feuilles](feuilles.md).
