---
title: Portes et fenêtres
help_id: guide.openings
order: 4
---

Une porte ou une fenêtre se pose d'un clic sur un mur ou une cloison, puis se règle dans le panneau
de droite.

## Poser

1. Ouvrez **{{t:trade-openings}}** et choisissez **{{t:tool-door}}** (touche P),
   **{{t:tool-window}}** (touche F) ou **{{t:tool-frenchdoor}}**.
2. Approchez la souris d'un mur : l'ouverture apparaît avec ses distances aux deux bouts.
3. Cliquez pour la poser. Pour une position exacte, tapez avant la distance depuis le bout le plus
   proche, puis Entrée.

Une porte ou une fenêtre s'ouvre d'abord vers la pièce. Pendant l'aperçu, F change le côté où elle
s'ouvre et G le côté des paumelles. L'outil reste actif pour en poser d'autres ; Échap le quitte.

![Porte et fenêtre posées](/guide/captures/fr/ouvertures.png)

En mode avancé, **{{t:tool-opening-free}}** perce le mur sans menuiserie et **{{t:tool-niche}}** le
creuse sans le traverser.

## Régler

Cliquez **{{t:tool-select}}**, puis l'ouverture : le panneau **{{t:panel-inspector-name}}** donne son type, sa
largeur, sa hauteur, l'allège d'une fenêtre et sa position le long du mur. Tirez ses poignées pour
la déplacer ou l'élargir à la souris.

## Retirer

La touche Suppr retire l'ouverture et rebouche le mur ; Ctrl+Z la remet.

Commandes pour un assistant : `door.place`, `window.place`, `opening.update`, `opening.delete`.

Voir aussi : [murs](murs.md), [cotes](cotes.md).
