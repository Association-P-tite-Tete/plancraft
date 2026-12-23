---
title: Exporter
help_id: guide.export
order: 11
---

## PDF à imprimer

`export.pdf` produit un PDF de toutes les feuilles ou d'une sélection, à l'échelle, avec un calque
par catégorie (murs, cotes, textes…). C'est le format à envoyer à un client ou à imprimer.

![Export](/guide/captures/fr/export.png)

Le menu {{t:menu-file}} ouvre le même dialogue pour tous les formats ({{t:menu-file-export}}, Ctrl+E) :
choisissez le format, ses options et les feuilles. {{t:menu-file-print}} (Ctrl+P) imprime les
feuilles cochées ; gardez la taille réelle (100 %) pour que l'échelle soit juste.

## Image réaliste

Dans le dialogue {{t:menu-file-export}}, le format {{t:export-format-png_realistic}} calcule une image
de la vue 3D affichée, avec la lumière du soleil et du ciel, les ombres douces, les reflets et les
matières. Placez d'abord la vue 3D à l'endroit voulu, puis choisissez :

- la qualité : {{t:export-value-draft}} pour un essai, {{t:export-value-standard}} pour un document,
  {{t:export-value-high}} pour une grande impression ;
- les luminaires allumés, pour une image du soir ;
- la pelouse et l'horizon autour de la maison ;
- une coupe horizontale, pour un plan meublé vu de dessus.

Les meubles, plantes et appareils de la bibliothèque marqués ◆ y apparaissent avec un modèle détaillé, à
la taille et à la place de l'objet posé.

Le calcul prend de quelques secondes à plusieurs minutes selon la taille et la qualité ; vous pouvez
l'annuler. Il n'utilise aucun modèle d'IA.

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
