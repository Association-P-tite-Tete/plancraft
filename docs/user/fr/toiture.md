---
title: Toiture
help_id: guide.roof
order: 9
---

L'outil Toit couvre d'un coup tous les murs extérieurs du niveau affiché, avec deux pans par
défaut.

![Toiture à deux pans](/guide/captures/fr/toiture.png)

## Poser le toit

1. Affichez le dernier niveau de la maison ([niveaux](niveaux.md)) : ses murs doivent former un
   contour fermé.
2. Dans **{{t:trade-roof}}**, choisissez **{{t:tool-roof}}**.
3. Dans l'application de bureau, réglez la forme, la pente et les débords dans la barre sous la vue,
   puis cliquez **{{t:commandbar-apply}}**. Dans le navigateur, cliquez une fois dans la vue puis
   appuyez sur Entrée.

Le toit se dessine en pointillé sur le plan (`roof.generate`). Sans réglage, il a deux pans à 35°.
Les murs pignons montent seuls jusqu'à la pente.

## Voir tous les toits

Dans la liste des niveaux, choisissez **{{t:levels-roof}}** : tous les toits s'affichent vus de
dessus, avec leurs pentes, et les murs qu'ils couvrent en gris (`view.show_level`). Un clic sur un pan
choisit son toit. Prendre un outil d'un autre métier, comme le mur, ramène au niveau sous le toit, où
ce que vous posez se voit.

## Ajouter une lucarne ou une fenêtre de toit

Dans **{{t:trade-roof}}**, choisissez **{{t:tool-dormer}}** ou **{{t:tool-roof-window}}**, puis cliquez
l'endroit voulu sur un pan (`dormer.create`, `roof_window.place`). Pour une lucarne, le clic donne le
pied de sa façade. Elle doit tenir dans le pan : sinon, cliquez plus bas ou réduisez-la.

Pour changer une lucarne posée, cliquez-la avec **{{t:tool-select}}** : **{{t:inspector-title}}** montre
ses formes et ses dimensions. Une autre forme repart de sa pente habituelle ; videz le champ
**{{t:inspector-field-slope_deg}}** pour y revenir.

## « Toit à vérifier » dans la barre du bas

Ce message apparaît quand un toit n'est pas dessiné comme vous l'avez réglé : les murs ont une forme
qu'il ne peut pas suivre, ou une lucarne ne tient plus dans son pan. Cliquez-le : le toit s'affiche,
et **{{t:inspector-title}}** dit quoi faire.

## Corriger le toit

Avec **{{t:tool-select}}**, cliquez le contour du toit : ses poignées s'affichent.

- Un **carré** au bord déplace l'égout ou la rive : tirez-le pour changer le débord.
- Un **losange** au milieu d'un pan change sa pente ; la valeur s'affiche en degrés.

Suppr retire le toit, et l'annulation le rend.

## Le voir en volume

Ouvrez l'onglet **{{t:views-tab-3d}}** dans l'application de bureau ([coupes et 3D](vues.md)).

Voir aussi : [structure](structure.md), [coupes, façades et 3D](vues.md).
