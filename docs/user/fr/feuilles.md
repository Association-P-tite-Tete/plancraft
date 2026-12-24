---
title: Mettre en page
help_id: guide.sheets
order: 16
---

## Feuilles

Une feuille est une page au format du projet (A4, A3…) sur laquelle on pose des vues : plan,
élévation, coupe, 3D. Créez-la avec `sheet.create` et réglez-la avec `sheet.update`.

![Panneau Feuilles : vues à poser et champs du cartouche](/guide/captures/fr/feuilles.png)

## Cartouche

Le cartouche reprend seul le nom du projet, le client, l'échelle et la date
(`titleblock.apply`). Complétez les champs libres avec `titleblock.set_fields`.

## Révisions

Chaque envoi au client peut être noté comme une révision (`sheet.revision.add`) : indice, date et
description apparaissent dans le tableau au-dessus du cartouche.

Voir aussi : [export](export.md), [cotes](cotes.md).
