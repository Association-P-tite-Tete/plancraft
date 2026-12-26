---
title: Terrain et ensoleillement
help_id: guide.site
order: 23
---

## Trouver la parcelle

Dans le panneau Terrain, tapez une adresse ou une référence cadastrale puis « {{t:site-panel-search}} » : les
parcelles les plus proches s'affichent (`cadastre.search`). Un clic sur une parcelle importe son
contour officiel et, si la case est cochée, les bâtiments existants
(`site.parcel.import_cadastre`). La recherche ne part qu'à votre demande et peut être annulée.

![Panneau Terrain](/guide/captures/fr/terrain.png)

Si le service du cadastre ne répond pas, dessinez le contour avec l'outil « {{t:tool-site-parcel}} » du métier
Terrain (`site.parcel.set`).

## Nord, altitude et éléments du terrain

Tournez la flèche du nord ou saisissez l'angle (`site.set_north`) ; au clavier, les flèches la
tournent d'un degré. L'altitude du terrain se donne en mètres NGF (`site.set_altitude`). Les
outils du métier Terrain posent arbres, accès, réseaux et clôtures (`site.feature.place`).

## Plan de masse

« {{t:site-panel-siteplan-create}} » (`siteplan.create`) l'ouvre dans un onglet ;
« {{t:site-panel-setbacks}} » ajoute les distances de la maison aux limites de la parcelle (`siteplan.setback_dims`).

## Soleil

L'import de la parcelle remplit la latitude et la longitude ; sinon, saisissez-les. Réglez la date
et l'heure : les ombres de la vue 3D suivent (`sun.set`). Dans l'application de bureau, l'étude d'ensoleillement écrit une image par pas dans
un dossier (`sun.study`).

Voir aussi : [niveaux](niveaux.md), [mettre en page](feuilles.md).
