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
4. Cliquez **{{t:export-dialog-export}}**. PlanCraft dit dans quel dossier est le fichier ;
   **{{t:export-dialog-reveal}}** (Finder sur Mac) l'y montre. Dans le navigateur, il arrive dans vos
   téléchargements.

![Export](/guide/captures/fr/export.png)

## Quel format choisir

| Pour | Format |
| --- | --- |
| Envoyer ou imprimer un plan à l'échelle | PDF (il faut une [feuille](feuilles.md)) |
| Mettre le plan dans un message ou un document | image PNG ou SVG |
| Avoir l'avis d'un client ou d'un artisan | [Partager pour revue](revue.md) |
| Un dessinateur, un géomètre, un bureau d'études | DXF |
| Un architecte qui travaille en maquette numérique | IFC |
| Un logiciel de 3D | glTF ou OBJ |
| Voir la maison en réalité augmentée sur un téléphone | USDZ |
| Une maquette à l'imprimante 3D | STL ou 3MF, avec une échelle à choisir |

L'IFC contient les murs, planchers, ouvertures, pièces, toitures, garde-corps, faux plafonds et doublages,
le mobilier, les sanitaires, l'électricité, les canalisations, le chauffage et la ventilation. Les pignons,
les lucarnes et les fenêtres de toit y sont aussi ; une lucarne y est dessinée par ses surfaces, avec
l'épaisseur des parois où vous l'avez saisie, et la porte-fenêtre d'une terrasse de toit y est une fenêtre. La charpente, les plans de
travail et les coffrages n'y sont pas encore. Un escalier y figure sans sa forme.

## Imprimer

**{{t:menu-file-print}}** (Ctrl+P) imprime les feuilles cochées ; gardez la taille réelle (100 %) pour que
l'échelle soit juste.

Commandes pour un assistant : `export.pdf`, `view.export`, `export.dxf`, `export.ifc`,
`export.gltf`, `io.formats.list`.

Voir aussi : [feuilles](feuilles.md), [importer](importer.md).
