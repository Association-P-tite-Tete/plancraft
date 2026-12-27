---
title: Exporter
help_id: guide.export
order: 18
---

Un export fait un fichier que les autres peuvent ouvrir sans PlanCraft. Votre projet ne change pas.

## Exporter

1. Ouvrez **{{t:menu-file-export}}** (Ctrl+E).
2. Choisissez un format, puis ses options.
3. Pour un PDF, cochez les feuilles voulues.
4. Cliquez **{{t:export-dialog-export}}**. Dans le navigateur, le fichier arrive dans vos
   téléchargements.

![Export](/guide/captures/fr/export.png)

## Quel format choisir

| Pour | Format |
| --- | --- |
| Envoyer ou imprimer un plan à l'échelle | PDF (il faut une [feuille](feuilles.md)) |
| Mettre le plan dans un message ou un document | image PNG ou SVG |
| Un dessinateur, un géomètre, un bureau d'études | DXF |
| Un architecte qui travaille en maquette numérique | IFC |
| Un logiciel de 3D | glTF ou OBJ |
| Voir la maison en réalité augmentée sur un téléphone | USDZ |
| Une maquette à l'imprimante 3D | STL ou 3MF, avec une échelle à choisir |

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

## Imprimer

**{{t:menu-file-print}}** (Ctrl+P) imprime les feuilles cochées ; gardez la taille réelle (100 %) pour que
l'échelle soit juste.

Commandes pour un assistant : `export.pdf`, `view.export`, `export.dxf`, `export.ifc`,
`export.gltf`, `io.formats.list`.

Voir aussi : [feuilles](feuilles.md), [importer](importer.md).
