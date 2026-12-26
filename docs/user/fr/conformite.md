---
title: Conformité
help_id: guide.checks
order: 20
---

## Lire les résultats

Dans **{{t:menu-view-panels}}**, le panneau **{{t:panel-checks-name}}** réunit tous les contrôles du
projet : règles du pays, escaliers, évacuations, électricité et cuisine (`checks.run`). Les points sont groupés en
erreurs, avertissements et conseils. La liste se met à jour quand vous modifiez le plan ; le choix
**{{t:panel-checks-source}}** n'affiche qu'un seul contrôle.

![Panneau Conformité avec une règle dépliée](/guide/captures/fr/conformite.png)

## Aller à l'objet

Un clic sur un point sélectionne l'objet concerné, ouvre son niveau et le cadre dans la vue.

## Comprendre une règle

Dépliez un point issu d'une règle pour lire son texte, sa source, sa version et sa date de
vérification (`rules.explain`). La mention **{{t:checks-rule-unverified}}** signale une règle pas
encore relue sur le texte officiel : vérifiez-la avant de vous y fier.

## Installation électrique

Dès qu'un appareil ou un tableau est dessiné, le panneau compare l'installation aux règles du
logement en vigueur à la date du projet (`elec.check`) :

- prises, points lumineux et commandes de chaque pièce, selon son usage et sa surface ;
- circuit réservé à chaque gros appareil et aux prises de la cuisine ;
- points, câble et disjoncteur de chaque circuit, différentiels du tableau.

Ce qui n'a pas pu être contrôlé apparaît en conseil : pièce sans usage, tableau absent, prises et lampes
sans circuit. Dans un séjour ouvert sur une cuisine, la limite entre les deux n'est pas dessinée : ses écarts sont des
avertissements, à vérifier.

Un interrupteur posé dans le couloir compte pour la pièce qu'il éclaire s'il est
[relié](electricite.md) à sa lampe. Les volumes de la salle d'eau et les prises de communication ne sont pas contrôlés. Ces
règles viennent de guides publics, pas du texte de la norme, et le panneau le rappelle en tête : faites valider l'installation par un
électricien.

## Décence du logement

En mode avancé, l'onglet **{{t:panel-decency-title}}** vérifie, logement par logement, qu'une pièce
principale atteint la surface et la hauteur, ou le volume, de la règle du pays (`decency.check`).
Chaque critère montre la valeur mesurée et le minimum. Sous un rampant, la hauteur retenue est la
plus basse de la partie habitable, et le volume suit la pente.
Une pièce sans plafond défini prend la hauteur du niveau, et le panneau le signale. Un projet divisé donne un résultat
par lot de type logement.

![Onglet Décence](/guide/captures/fr/conformite-decence.png)

Ce contrôle s'arrête au critère national. Le règlement sanitaire départemental peut être plus strict :
vérifiez-le auprès de la mairie. Une colocation à baux individuels a ses propres critères, que PlanCraft
ne contrôle pas.

## Ce qui est vérifié, ce qui ne l'est pas

Sous les résultats, le panneau indique combien de règles du pays ont été comparées au plan. La liste
des règles non évaluées se déplie : chaque règle s'ouvre sur son texte, et le contrôle qui la vérifie
à part est nommé quand il existe. Les autres restent à vérifier par vous. Deux autres listes nomment
les règles sans objet à comparer dans le plan et celles que le profil choisi écarte.

La liste **{{t:panel-checks-profile}}** fixe le profil réglementaire du projet (neuf vendu, neuf pour soi, rénovation, location) :
seules les règles qui le concernent sont appliquées. Avec le profil Location, l'escalier d'une maison
neuve construite pour être louée n'est pas contrôlé : le panneau le rappelle.

À l'étage, une fenêtre basse donne un avertissement tant qu'aucune protection n'est dessinée. Placez
un garde-corps assez haut devant la fenêtre, sur toute sa largeur, ou dessinez le plancher du balcon
et son garde-corps.

## Limites

Un panneau vide ne garantit pas que le projet est conforme : seuls les contrôles listés sont faits.
Quand aucune règle n'a pu être comparée au plan, le panneau l'écrit en tête.
Sans pays choisi pour le projet, aucun contrôle réglementaire n'est fait et le panneau le signale.

Voir aussi : [pièces](pieces.md), [plomberie](plomberie.md), [cuisine](cuisine.md).
