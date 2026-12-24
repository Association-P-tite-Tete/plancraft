---
title: Coter le plan
help_id: guide.dimensions
order: 6
---

Une cote écrit une longueur sur le plan. Elle reste attachée aux murs et change avec eux.

## Ajouter une cote

En mode avancé :

1. Ouvrez **{{t:trade-dimensions}}** et choisissez **{{t:tool-dimension}}** (touche D).
2. Cliquez les deux points à mesurer, par exemple deux angles de mur.
3. Cliquez une troisième fois là où la ligne de cote doit s'écrire.

**{{t:tool-dimension-angular}}** mesure l'angle entre deux murs : cliquez chaque mur, puis la place du
texte.

![Plan coté](/guide/captures/fr/cotes.png)

## Écrire sur le plan

- **{{t:tool-annotation-text}}** : cliquez l'endroit, écrivez, Entrée.
- **{{t:tool-annotation-leader}}** : cliquez l'objet à montrer, puis la place du texte ; écrivez,
  Entrée.
- **{{t:tool-level-mark}}** (mode avancé) : écrit l'altitude du sol au point cliqué.

## Coter tout le plan d'un coup

La commande `dimension.auto` calcule les chaînes de cotes extérieures et intérieures. Demandez-la à
un [assistant](assistant.md), ou tapez-la dans la barre de commande de l'application de bureau.

Commandes pour un assistant : `dimension.create`, `dimension.auto_style`.

Voir aussi : [feuilles](feuilles.md), [export](export.md).
