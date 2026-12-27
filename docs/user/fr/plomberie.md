---
title: Plomberie
help_id: guide.plumbing
order: 12
---

Posez les appareils sanitaires, puis tracez les arrivées d'eau et les évacuations qui les desservent.

## Poser les appareils

1. Ouvrez **{{t:trade-water}}** et choisissez **{{t:tool-sink}}**, **{{t:tool-wc}}** ou
   **{{t:tool-shower}}**. Le mode avancé ajoute la baignoire, l'évier, le lave-linge, le ballon
   d'eau chaude…
2. Cliquez près d'un mur : l'appareil s'y adosse.

Sélectionnez un appareil pour changer sa taille ou sa rotation dans
**{{t:panel-inspector-name}}**. Ses points d'eau et d'évacuation sont dessinés sur le symbole.

![Plan de plomberie](/guide/captures/fr/plomberie.png)

## Tracer les réseaux

En mode avancé :

1. Choisissez **{{t:tool-drop}}** pour l'eau ou **{{t:tool-drain}}** pour l'évacuation.
2. Cliquez sur l'appareil, puis à chaque changement de direction.
3. Entrée termine le tracé.

L'eau froide est en bleu, l'évacuation en brun. Un message rouge « Pente trop faible » s'affiche
quand l'eau ne s'écoulerait pas : tracez vers une chute située plus bas.

## Contrôler

La commande `plumb.check` signale les appareils non raccordés, les pentes insuffisantes et les sens
d'écoulement contraires.

Commandes pour un assistant : `plumb.fixture.place`, `plumb.pipe.create`, `plumb.pipe.update`.

Voir aussi : [électricité](electricite.md), [chauffage et ventilation](chauffage.md), [cuisine](cuisine.md).
