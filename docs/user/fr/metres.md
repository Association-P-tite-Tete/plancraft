---
title: Métrés et estimation
help_id: guide.takeoff
order: 19
---

## Métrés

Dans **{{t:menu-view-panels}}**, le panneau **{{t:panel-takeoff-name}}** donne les quantités lues
dans le plan (`takeoff.compute`), regroupées par lot, par pièce ou par phase. Un clic sur une ligne
sélectionne ses objets.

![Panneau Métrés](/guide/captures/fr/metres.png)

## Estimation

L'onglet Estimation applique vos prix aux quantités (`estimate.build`) : total HT, TVA par taux et
TTC. La marge saisie sert à la lecture seule : elle n'est pas écrite dans le projet. Une ligne sans
prix est signalée ; le prix que vous saisissez rejoint votre bibliothèque (`pricebook.set`).

## Figer les prix

**{{t:panel-estimate-freeze}}** copie dans le projet, à la date du jour, les prix de votre
bibliothèque (`pricebook.freeze`). L'estimation ne bouge plus quand la bibliothèque change. Une seule
annulation retire tous les prix figés.

## Tableur

**{{t:panel-takeoff-export}}** écrit l'onglet ouvert en XLSX, ODS ou CSV (`takeoff.export`,
`estimate.export`).

Voir aussi : [pièces](pieces.md), [exporter](export.md).
