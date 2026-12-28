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

- un mur ou une dalle montre λ et R de chacun de ses matériaux ; la valeur vaut pour tout le projet. Le R d'un
  isolant dépend de son épaisseur : saisissez aussi l'épaisseur qui lui correspond ;
- une dalle sans couches connues demande d'abord son type de plancher, dans le même panneau ;
- une fenêtre, de mur ou de toit, montre Uw et Sw, une porte Ud, le détalonnage et la grille de transfert ;
- un mur dit ce qu'il touche là où aucune pièce n'est dessinée derrière lui : l'extérieur, un bâtiment
  voisin chauffé ou non, ou la terre. PlanCraft ne le devine pas. Un mur mitoyen d'un bâtiment chauffé
  ne compte aucune perte et n'est pas contrôlé. Si une partie seulement du mur est mitoyenne, coupez
  d'abord le mur (`wall.split`) ;
- une pièce porte la case **{{t:inspector-field-heated}}**.

L'isolant posé sur un faux plafond se saisit au dessin du faux plafond ([structure](structure.md)) :
il compte dans le plancher ou les combles au-dessus. Pour corriger son épaisseur ou donner le λ de la laine,
choisissez la pièce, ou le plancher du dessus.

L'isolant d'une toiture en pente ne se décrit pas encore : sa ligne le dit, et son U n'est pas calculé.

Prenez ces valeurs sur la fiche du fabricant : PlanCraft n'en propose aucune.

## Lire les contrôles

Ouvrez le panneau **{{t:panel-energy-name}}** :

- **{{t:energy-tab-thermal}}** donne la surface et le U de chaque paroi en contact avec l'extérieur ou
  un local non chauffé, et l'écart à la règle pour les travaux neufs. Il faut le code postal du
  chantier ;
- **{{t:energy-tab-ventilation}}** compare, pièce par pièce, le débit exigé et le débit posé.

![Panneau Énergie](/guide/captures/fr/chauffage.png)

Chaque ligne dit son état et la règle qui la vise : « {{t:energy-state-ok}} », l'écart à combler, la
donnée à saisir, le motif d'un examen par un professionnel, ou « {{t:energy-state-existing}} ». Un mur
qui donne à la fois dehors et sur un garage a une ligne pour chaque portion.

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
