---
title: Coupes, façades et 3D
help_id: guide.views
order: 15
---

Une coupe ou une élévation se dessine toute seule depuis le plan et se met à jour quand le plan
change. Leur affichage et la 3D demandent l'application de bureau ; le navigateur montre le plan.

![Trait de coupe sur le plan](/guide/captures/fr/vues.png)

## Alléger le plan : un métier à la fois

Au-dessus du plan, un bouton par métier montre ou masque ce qu'il contient : **{{t:views-trade-structure}}**,
**{{t:views-trade-rooms}}**, **{{t:views-trade-electricity}}**, **{{t:views-trade-water}}**,
**{{t:views-trade-kitchen-bath}}** et **{{t:views-trade-dimensions}}**.

- Un clic éteint un métier, un autre le rallume. Une pastille pleine veut dire affiché.
- Un double-clic (ou Maj + clic) ne garde que ce métier, avec les murs et les pièces.
- **{{t:views-trades-all}}** remet tout.
- Lavabos, douches et WC se voient avec **{{t:views-trade-water}}** comme avec
  **{{t:views-trade-kitchen-bath}}**.
- Dans une fenêtre étroite, chaque métier montre son icône ; son nom s'affiche au survol.

Rien n'est supprimé (`view.visibility.set`) : les feuilles et les exports montrent toujours tous les
métiers. Choisir un outil rallume son métier. PlanCraft retrouve ces réglages à la réouverture du
projet.

## Retrouver un objet

À droite, l'onglet **{{t:panel-outline-name}}** montre tout ce que contient le projet
(`project.tree`).

1. Choisissez **{{t:outline-group-category}}** (le niveau affiché, par métier) ou
   **{{t:outline-group-room}}** (toute la maison, niveau par niveau, la toiture en tête).
2. Dépliez une branche avec sa flèche, ou tapez un mot : un nom d'objet, une pièce.
3. Cliquez un objet : il est choisi sur le plan, et l'onglet **{{t:panel-inspector-name}}** donne ses
   réglages. Cliquer un objet du plan le montre dans l'arbre.

L'œil d'une ligne masque l'objet, ou toute la branche, sur le plan seulement.
**{{t:views-trades-all}}** remet tout.

## Voir en 3D

1. Au-dessus de la vue, cliquez **+ {{t:views-tab-3d}}**.
2. Tirez avec le bouton droit ou le bouton du milieu pour tourner autour de la maison.
3. La molette approche et éloigne.

Un clic gauche sélectionne l'objet montré : ses propriétés s'ouvrent à droite, comme sur le plan.

Au-dessus de la vue 3D, les outils changent ce que vous voyez, jamais le projet (`view.3d.mode`) :

- **{{t:views-3d-roof}}** retire les toits : on voit les pièces du dernier étage.
- **{{t:views-3d-levels}}** choisit les étages montrés.
- **{{t:views-3d-cut}}** coupe la maison à la hauteur du curseur.
- **{{t:views-3d-walk}}** vous met à hauteur d'œil dans la plus grande pièce : avancez et tournez
  avec les flèches. Un second clic vous ramène dehors.
- **{{t:views-3d-image}}** ouvre l'export réglé sur la vue affichée.
- **{{t:views-3d-all}}** remet la maison entière.

Sous la vue, faites glisser le curseur **{{t:views-3d-sun}}** : les ombres suivent l'heure. L'heure
choisie est gardée dans le projet quand vous relâchez, ou quand vous cessez de taper (`sun.set`). Il faut d'abord indiquer où se
trouve la maison, dans le panneau Terrain.

## Couper la maison

1. En mode avancé, dans **{{t:trade-dimensions}}**, choisissez **{{t:tool-section}}**.
2. Cliquez un point d'un côté de la maison, puis un point de l'autre côté : le trait doit la
   traverser.
3. La coupe s'ouvre dans un nouvel onglet (`section.create`). Les flèches du trait montrent le côté
   regardé.

## Montrer un mur ou une façade

- **Un mur** : en mode avancé, choisissez **{{t:tool-elevation}}** et cliquez le mur, du côté à
  montrer. Un onglet montre ce côté du mur, de face, avec ses ouvertures (`elevation.create`).
- **Une façade entière, toit compris** : choisissez **{{t:tool-facade}}** et cliquez un mur
  extérieur. Un onglet montre la maison de dehors, face à ce mur. Pour les avoir toutes d'un coup,
  cochez **{{t:inspector-field-all_facades}}** dans la barre avant de cliquer.

## Deux vues côte à côte

**{{t:views-split}}** affiche deux onglets ensemble : le plan à gauche, la 3D ou une coupe à droite.
La croix d'un onglet le ferme sans supprimer la vue.

Voir aussi : [mettre en page](feuilles.md), [toiture](toiture.md).
