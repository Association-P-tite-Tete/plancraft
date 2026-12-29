---
title: Imprimer et exporter
help_id: guide.export
order: 18
---

Un export fait un fichier que les autres peuvent ouvrir sans PlanCraft. Votre projet ne change pas.

## Imprimer ou faire un PDF

1. Ouvrez **{{t:menu-file-print}}** (Ctrl+P). Il faut au moins une [feuille](feuilles.md).
2. Choisissez **{{t:print-dialog-paper}}** ou **{{t:print-dialog-pdf}}**.
3. Cochez les feuilles voulues.
4. Cliquez le bouton en bas à droite : il dit combien de feuilles partent.

![Fenêtre Imprimer](/guide/captures/fr/export-imprimer.png)

Sur papier, gardez la taille réelle (100 %) dans la fenêtre de l'imprimante : l'échelle reste juste. Sur
Mac et Linux, les feuilles s'ouvrent d'abord dans votre lecteur de PDF, qui les imprime.

## Exporter

1. Ouvrez **{{t:menu-file-export}}** (Ctrl+E).
2. Choisissez à quoi sert le fichier. À droite, PlanCraft dit ce qu'il contient.
3. Changez les réglages si besoin. Les plus techniques sont sous **{{t:export-dialog-more}}**.
4. Cliquez **{{t:export-dialog-export}}**. PlanCraft dit dans quel dossier est le fichier ;
   **{{t:export-dialog-reveal}}** (Finder sur Mac) l'y montre. Dans le navigateur, il arrive dans vos
   téléchargements.

![Fenêtre Exporter](/guide/captures/fr/export.png)

## Que choisir

| Pour | Choix | Fichier |
| --- | --- | --- |
| Un architecte, un bureau d'études | {{t:export-family-model}} | IFC |
| Un dessinateur, un géomètre | {{t:export-family-plan}} | DXF ou DWG |
| Passer les points à régler | {{t:export-family-remarks}} | BCF |
| Mettre le plan dans un message ou un document | {{t:export-family-image}} | PNG ou SVG |
| Avoir l'avis d'un client ou d'un artisan | {{t:export-family-review}} ([revue](revue.md)) | page web |
| Voir la maison chez soi avec un téléphone | {{t:export-family-room}} | USDZ |
| Un logiciel de 3D | {{t:export-family-mesh}} | glTF ou OBJ |
| Une imprimante 3D | {{t:export-family-maquette}} | STL ou 3MF |

L'IFC contient les murs, planchers, ouvertures, pièces, toitures, garde-corps, faux plafonds et doublages,
le mobilier, les sanitaires, l'électricité, les canalisations, le chauffage et la ventilation. Les pignons,
les lucarnes et les fenêtres de toit y sont aussi ; une lucarne y est dessinée par ses surfaces, avec
l'épaisseur des parois où vous l'avez saisie, et la porte-fenêtre d'une terrasse de toit y est une fenêtre. La charpente, les plans de
travail et les coffrages n'y sont pas encore. Un escalier y figure sans sa forme.

Le DWG demande l'application de bureau et un convertisseur installé sur l'ordinateur.

Commandes pour un assistant : `export.pdf`, `view.export`, `export.dxf`, `export.ifc`,
`export.gltf`, `io.formats.list`.

Voir aussi : [feuilles](feuilles.md), [importer](importer.md).
