---
title: Toiture
help_id: guide.roof
order: 9
---

L'outil Toit couvre d'un coup un bâtiment du niveau affiché, avec deux pans par défaut.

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

Sélectionnez le toit pour changer sa forme, sa pente, son épaisseur et ses débords dans les propriétés.

## Maison, garage et muret

Le toit se pose sur le plus grand bâtiment fermé du niveau, puis il le garde : agrandir une annexe ou
tracer un muret de jardin ne le déplace pas. Pour couvrir un garage détaché, posez un second toit : il
va sur le plus grand bâtiment encore découvert. À taille égale, c'est celui de gauche. Quand tous
sont couverts, le nouveau toit se pose sur le plus grand, et un message le signale.

Un mur mitoyen qui continue derrière la maison ne l'agrandit pas : le toit s'arrête à la maison.

Deux murs qui se manquent de 5 cm ou moins ferment quand même la maison. Au-delà, ou si vous
supprimez un mur, le toit reste en place et un message dit que la maison n'est pas fermée.
Si vous supprimez toute la maison, son toit n'est plus dessiné et ne va pas sur le garage : il revient
quand vous retracez la maison au même endroit.

Un porche ou un auvent accolé, ouvert, reste hors du toit. Pour le couvrir, sélectionnez le toit, puis
choisissez **{{t:levels-choice-roof-attached-action}}** dans l'inspecteur.

Dans un projet plus ancien, le toit garde l'emprise qu'il avait, muret et annexe compris. Pour le
limiter à la maison, sélectionnez-le, puis choisissez **{{t:levels-choice-roof-follow-action}}** : ses
quantités changent aussi. Si vous aviez réglé un côté sans effet, parce que le toit ne pouvait pas suivre
les murs, ce réglage peut alors s'appliquer : vérifiez chaque pente.

## Couvrir une annexe contre la maison

Pour un garage accolé, une véranda ou un appentis, prenez **{{t:tool-roof-annex}}**, puis cliquez dans
la pièce à couvrir : elle s'entoure d'un trait quand le pointeur est dessus. Le toit s'arrête contre le
mur de la maison (`roof.generate`).

Il a une seule pente, à 15°. Sélectionnez-le pour changer sa forme, sa pente et le sens de l'eau dans
**{{t:inspector-title}}** :

- **{{t:inspector-value-outward}}** : le haut du toit est contre la maison ;
- **{{t:inspector-value-inward}}** : la façade de l'annexe est plus haute, et l'eau arrive contre la
  maison. Un conseil rappelle de prévoir un chéneau ; les métrés le comptent, avec sa descente.

Si le toit passe devant une fenêtre de l'étage, un message le signale sans rien bloquer.

Si la maison n'a pas d'étage, son toit couvre déjà l'annexe : un message signale alors les deux toits l'un
sur l'autre. PlanCraft ne raccorde pas encore un toit d'annexe dans le toit de la maison.

## Voir tous les toits

Dans la liste des niveaux, choisissez **{{t:levels-roof}}** : tous les toits s'affichent vus de
dessus, avec leurs pentes, et les murs qu'ils couvrent en gris (`view.show_level`). Un clic sur un pan
choisit son toit. Prendre un outil d'un autre métier, comme le mur, ramène au niveau sous le toit, où
ce que vous posez se voit.

## Ajouter une lucarne ou une fenêtre de toit

Dans **{{t:trade-roof}}**, choisissez **{{t:tool-dormer}}** ou **{{t:tool-roof-window}}**, puis cliquez
l'endroit voulu sur un pan (`dormer.create`, `roof_window.place`). Pour une lucarne, le clic donne le
pied de sa façade. Elle doit tenir dans le pan : sinon, cliquez plus bas ou réduisez-la.

Une lucarne pendante s'ajuste à sa fenêtre : son petit toit commence 20 cm au-dessus, un peu
plus dans un mur épais, et la suit si vous la changez. Pour choisir vous-même la hauteur, saisissez **{{t:inspector-field-height_mm}}** ; videz le
champ pour revenir à la fenêtre. Les lucarnes déjà posées dans vos projets gardent leur hauteur.

Pour changer une lucarne posée, cliquez-la avec **{{t:tool-select}}** : **{{t:inspector-title}}** montre
ses formes et ses dimensions. Une autre forme repart de sa pente habituelle ; videz le champ
**{{t:inspector-field-slope_deg}}** pour y revenir.

Les parois d'une lucarne sont dessinées sans épaisseur tant que vous ne la donnez pas :
**{{t:inspector-field-cheek_thickness_mm}}**, **{{t:inspector-field-front_thickness_mm}}** et
**{{t:inspector-field-roof_thickness_mm}}**. Saisissez l'épaisseur réelle de votre ouvrage, isolant
compris : PlanCraft n'en propose aucune. Elle est prise vers l'intérieur : la lucarne garde sa taille
vue de dehors, et sa fenêtre dessinée d'office rétrécit s'il le faut, sans changer de forme, pour rester
entière entre les joues et sous le toit. Des épaisseurs qui ne laissent plus la place à la fenêtre sont
refusées. Une fenêtre dont vous avez choisi les dimensions n'est jamais modifiée. La 3D, les coupes, les
métrés et l'impression 3D reprennent l'épaisseur ; l'export IFC, pas encore. Videz le champ pour la
retirer.

## « Toit à vérifier » dans la barre du bas

Ce message apparaît quand un toit n'est pas dessiné comme vous l'avez réglé (les murs ont une forme
qu'il ne peut pas suivre, une lucarne ne tient plus dans son pan), quand la maison n'est pas fermée
ou quand un garage ou une annexe reste sans toit. Cliquez-le : le toit s'affiche,
et **{{t:inspector-title}}** dit quoi faire.

## Corriger le toit

Avec **{{t:tool-select}}**, cliquez le contour du toit : ses poignées s'affichent.

- Un **carré** au bord déplace l'égout ou la rive : tirez-le pour changer le débord.
- Un **losange** au milieu d'un pan change sa pente ; la valeur s'affiche en degrés.

Suppr retire le toit, et l'annulation le rend.

## Le voir en volume

Ouvrez l'onglet **{{t:views-tab-3d}}** dans l'application de bureau ([coupes et 3D](vues.md)).

Un plafond en pente s'arrête au bord des lucarnes et des fenêtres de toit, et leurs côtés sont habillés
jusqu'au toit. Si un plafond passe quand même devant une fenêtre, le panneau
**{{t:panel-checks-name}}** le signale et donne la hauteur qui la dégage. Il signale aussi un plafond qui
passe au-dessus du toit, comme dans une annexe plus basse que la maison.

Voir aussi : [structure](structure.md), [coupes, façades et 3D](vues.md).
