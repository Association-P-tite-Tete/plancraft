---
title: Plomberie
help_id: guide.plumbing
order: 12
---

## Appareils sanitaires

Lavabo, douche, baignoire, WC, évier se posent avec `plumb.fixture.place` ; chacun porte ses
points de raccordement (eau froide, eau chaude, évacuation).

![Plan de plomberie](/guide/captures/fr/plomberie.png)

## Réseaux

Tracez les canalisations avec `plumb.pipe.create` : diamètre, matériau et pente se règlent avec
`plumb.pipe.update`. Les raccordements aux appareils et les traversées de murs se calculent seuls.

## Contrôler

`plumb.check` signale les appareils non raccordés, les pentes d'évacuation insuffisantes et les
sens d'écoulement contraires.

Voir aussi : [électricité](electricite.md), [cuisine](cuisine.md).
