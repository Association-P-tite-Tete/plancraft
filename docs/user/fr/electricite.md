---
title: Électricité
help_id: guide.electrical
order: 11
---

## Poser les appareils

Prises, interrupteurs, points lumineux et équipements se posent avec `elec.place`. Un appareil
mural se colle au mur le plus proche et suit ses déplacements ; les symboles suivent les
conventions graphiques du projet.

![Plan électrique](/guide/captures/fr/electricite.png)

## Commandes et circuits

- Reliez un interrupteur aux points qu'il commande avec `elec.link`.
- Créez le tableau (`elec.panel.create`) et ses circuits (`elec.circuit.create`), puis affectez
  les appareils (`elec.circuit.assign`).

## Contrôler

`rules.check` compare le projet aux règles du pays, dont celles de l'installation électrique, et
liste les écarts. `elec.list` donne l'inventaire des appareils.

Voir aussi : [plomberie](plomberie.md).
