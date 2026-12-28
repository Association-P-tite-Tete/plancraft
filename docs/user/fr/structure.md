---
title: Dalles, escaliers et doublages
help_id: guide.structure
order: 8
---

Ces outils complètent les murs : dalles, trémies, faux plafonds, doublages, coffrages, escaliers et
garde-corps. Ils se trouvent dans **{{t:trade-structure}}**, sous les outils de mur. Le mode
simple montre le faux plafond, l'escalier et le garde-corps ; les autres demandent le mode avancé.

![Escalier dans le séjour](/guide/captures/fr/structure.png)

## Dalle, trémie et faux plafond

Ces trois outils dessinent une surface fermée. Une dalle se crée toute seule sous les pièces
fermées ; l'outil sert pour une terrasse ou un balcon.

- **Dans une pièce** : choisissez **{{t:tool-slab}}**, **{{t:tool-shaft}}** ou
  **{{t:tool-dropceiling}}**, puis faites Maj+clic dans la pièce. L'outil reprend son contour.
- **À la main** : cliquez chaque angle, puis recliquez le premier pour fermer.

Une trémie est un trou dans le plancher, pour un escalier par exemple (`slab_opening.create`).

Pour un faux plafond isolé, saisissez l'épaisseur de l'isolant dans **{{t:inspector-field-insulation}}**,
sous la vue. Il compte dans le contrôle thermique ([chauffage](chauffage.md)), les métrés et la coupe.

## Escalier

Un escalier relie deux niveaux : ajoutez d'abord l'étage du dessus ([niveaux](niveaux.md)).

1. Revenez au niveau de départ et choisissez **{{t:tool-stair}}**.
2. Cliquez le pied de l'escalier, puis un second point dans le sens de la montée.
3. Le nombre de marches et la longueur se calculent depuis la hauteur d'étage (`stair.create`).

Sélectionnez ensuite l'escalier pour changer sa largeur, son giron ou son niveau d'arrivée
dans **{{t:panel-inspector-name}}**. Le panneau **{{t:panel-checks-name}}** signale un escalier trop raide
([conformité](conformite.md)).

## Garde-corps et coffrage

1. Choisissez **{{t:tool-railing}}** ou **{{t:tool-boxing}}**.
2. Cliquez les points du tracé, puis appuyez sur Entrée.

Le garde-corps suit la ligne cliquée (`railing.create`). Le coffrage habille une gaine ou un tuyau
(`boxing.create`).

## Doublage d'un mur

Le doublage ajoute de l'isolant et une plaque sur une face de mur.

1. Choisissez **{{t:tool-lining}}**.
2. Dans la barre sous la vue, réglez au besoin le mode de pose, l'isolant (10 cm au départ) et la
   plaque.
3. Cliquez le mur, du côté de la face à doubler (`lining.create`).

Au clavier : choisissez d'abord le mur, puis l'outil. Le côté du mur se règle alors dans la barre, et
**{{t:commandbar-apply}}** pose le doublage.

La surface de la pièce se réduit de l'épaisseur du doublage.

Voir aussi : [murs](murs.md), [toiture](toiture.md).
