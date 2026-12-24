---
title: Exporter
help_id: guide.export
order: 17
---

## PDF à imprimer

`export.pdf` produit un PDF de toutes les feuilles ou d'une sélection, à l'échelle, avec un calque
par catégorie (murs, cotes, textes…). C'est le format à envoyer à un client ou à imprimer.

![Export](/guide/captures/fr/export.png)

Le menu {{t:menu-file}} ouvre le même dialogue pour tous les formats ({{t:menu-file-export}}, Ctrl+E) :
choisissez le format, ses options et les feuilles. {{t:menu-file-print}} (Ctrl+P) imprime les
feuilles cochées ; gardez la taille réelle (100 %) pour que l'échelle soit juste.

## Échange avec d'autres logiciels

- `export.dxf` : plan 2D pour les logiciels de dessin.
- `export.ifc` : maquette numérique du bâtiment (BIM).
- `export.gltf` et `export.obj` : modèle 3D.
- `export.usdz` : modèle 3D pour les téléphones et tablettes.
- `export.print3d` : maquette à imprimer en 3D (STL ou 3MF) ; son échelle est obligatoire.
- `bcf.export` : remarques à partager avec les autres intervenants.
- `view.export` : image SVG ou PNG d'un plan, d'une façade ou d'une coupe.

Les formats lus et écrits sont listés par `io.formats.list`.

Voir aussi : [feuilles](feuilles.md).
