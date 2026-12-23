---
title: Conformité
help_id: guide.checks
order: 13
---

## Lire les résultats

Dans **{{t:menu-view-panels}}**, le panneau **{{t:panel-checks-name}}** réunit tous les contrôles du
projet : règles du pays, escaliers, évacuations et cuisine (`checks.run`). Les points sont groupés en
erreurs, avertissements et conseils. La liste se met à jour quand vous modifiez le plan ; le choix
**{{t:panel-checks-source}}** n'affiche qu'un seul contrôle.

![Panneau Conformité avec une règle dépliée](/guide/captures/fr/conformite.png)

## Aller à l'objet

Un clic sur un point sélectionne l'objet concerné, ouvre son niveau et le cadre dans la vue.

## Comprendre une règle

Dépliez un point issu d'une règle pour lire son texte, sa source, sa version et sa date de
vérification (`rules.explain`). La mention **{{t:checks-rule-unverified}}** signale une règle pas
encore relue sur le texte officiel : vérifiez-la avant de vous y fier.

## Limites

Un panneau vide ne garantit pas que le projet est conforme : seuls les contrôles listés sont faits.
Sans pays choisi pour le projet, aucun contrôle réglementaire n'est fait et le panneau le signale.

Voir aussi : [pièces](pieces.md), [plomberie](plomberie.md), [cuisine](cuisine.md).
