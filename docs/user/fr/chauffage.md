---
title: Chauffage et ventilation
help_id: guide.hvac
order: 13
---

Posez les équipements de chauffage et de ventilation, saisissez l'isolation, puis lisez les contrôles
dans le panneau **{{t:panel-energy-name}}**.

## Poser les équipements

1. Ouvrez **{{t:trade-hvac}}** et choisissez un équipement : **{{t:tool-hvac-radiator}}**,
   **{{t:tool-hvac-boiler}}**, **{{t:tool-hvac-extract-vent}}**…
2. Cliquez sur un mur pour un radiateur, une chaudière ou une entrée d'air ; dans la pièce pour une
   unité extérieure, un ballon, un caisson de VMC ou une bouche d'extraction, posés au sol ou au
   plafond.
3. Pour un plancher chauffant, tracez le contour de la zone et recliquez le premier point.

Sélectionnez un équipement pour saisir sa puissance, son débit ou sa hauteur dans
**{{t:panel-inspector-name}}**.

## Saisir l'isolation

Dans **{{t:panel-inspector-name}}** :

- un mur montre λ et R de chacun de ses matériaux ; la valeur vaut pour tout le projet. Le R d'un
  isolant dépend de son épaisseur : saisissez aussi l'épaisseur qui lui correspond ;
- une fenêtre montre Uw et Sw, une porte Ud, le détalonnage et la grille de transfert ;
- une pièce porte la case **{{t:inspector-field-heated}}**.

Le Uw d'une fenêtre de toit se donne par l'assistant (`opening.set_thermal`).

Prenez ces valeurs sur la fiche du fabricant : PlanCraft n'en propose aucune.

## Lire les contrôles

Ouvrez le panneau **{{t:panel-energy-name}}** :

- **{{t:energy-tab-thermal}}** donne la surface et le U de chaque paroi en contact avec l'extérieur ou
  un local non chauffé, et l'écart à la règle pour les travaux neufs. Il faut le code postal du
  chantier ;
- **{{t:energy-tab-ventilation}}** compare, pièce par pièce, le débit exigé et le débit posé.

Seuls les travaux sont comparés à la règle : murs et planchers neufs qui ont une couche isolante,
menuiseries neuves, et murs existants qui reçoivent un isolant neuf. Une porte n'est comparée que si
elle donne dans une pièce d'usage Entrée. Un isolant ajouté en changeant le type d'un mur existant ne se
voit pas : dessinez-le en doublage, ou marquez le mur comme neuf. En zone H3, saisissez aussi
l'altitude du terrain : les exigences en dépendent.

Le rapport thermique est indicatif : il ne compte pas les ponts thermiques et ne remplace ni une
étude thermique ni un DPE.

Sous le tableau, PlanCraft dit ce qu'il n'a pas pu contrôler : pièce sans usage ou mal fermée, cuisine
introuvable, règle absente pour le pays. Réglez ces points avant de vous fier à « {{t:energy-state-ok}} ».

Un clic sur une ligne montre l'élément dans le plan. La mention « {{t:energy-rule-unverified}} »
signale une règle pas encore relue sur le texte officiel : confirmez avec votre professionnel.

Commandes pour un assistant : `hvac.place`, `material.set_thermal`, `opening.set_thermal`,
`thermal.report`, `thermal.check`, `ventilation.check`.

Voir aussi : [plomberie](plomberie.md), [conformité](conformite.md).
