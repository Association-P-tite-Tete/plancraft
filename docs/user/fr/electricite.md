---
title: Électricité
help_id: guide.electrical
order: 11
---

Posez les prises, les interrupteurs et les lampes sur le plan, reliez-les, puis rangez-les en
circuits dans le tableau électrique.

## Poser les appareils

1. Ouvrez **{{t:trade-electricity}}** et choisissez **{{t:tool-outlet}}**, **{{t:tool-switch}}** ou
   **{{t:tool-light}}**. Le mode avancé en propose une trentaine d'autres.
2. Cliquez contre un mur : l'appareil s'y colle et suivra ses déplacements. Un point lumineux se
   pose n'importe où dans la pièce.

Sélectionnez un appareil pour changer son type ou sa hauteur dans **{{t:panel-inspector-name}}**.

![Plan électrique](/guide/captures/fr/electricite.png)

## Compléter l'électricité

Le logiciel propose les prises, les points lumineux et les interrupteurs qui manquent dans les pièces
du niveau affiché, d'après les règles de votre pays.

1. Donnez son usage à chaque pièce : chambre, cuisine, séjour…
2. Ouvrez le panneau **{{t:panel-checks-name}}** et cliquez **{{t:panel-elec-autoplace}}**. En mode
   avancé, le bouton est aussi dans le panneau **{{t:panel-elec-name}}**.
3. Les appareils proposés s'affichent en tireté sur le plan. Cliquez
   **{{t:proposal-banner-apply}}** pour les poser, ou **{{t:proposal-banner-discard}}**.

Vos appareils sont comptés et ne bougent pas. Une seule annulation retire toute la pose. Déplacez
ensuite ce qui ne vous convient pas. Les interrupteurs posés ne sont pas reliés aux lampes : faites-le
comme ci-dessous. Vérifiez aussi les salles d'eau : les distances autour de la douche
ou de la baignoire ne sont pas contrôlées.

## Relier une commande à ses lampes

En mode avancé, choisissez **{{t:tool-elec-link}}** (touche L), cliquez l'interrupteur, puis chaque
point qu'il commande, et appuyez sur Entrée. Un trait courbe montre la liaison.

## Créer les circuits

1. Posez un **{{t:tool-panel}}** d'un clic sur le plan.
2. Ouvrez le panneau **{{t:panel-elec-name}}** : bouton + à droite.
3. Dans **{{t:panel-elec-new-circuit}}**, choisissez l'usage : prises, éclairage, cuisson…
   La section du câble et le calibre du disjoncteur sont proposés.
4. Sélectionnez les appareils sur le plan (Maj+clic pour en ajouter), puis cliquez
   **{{t:panel-elec-assign}}** sous le circuit. Son repère s'écrit à côté de chaque appareil.

**{{t:panel-elec-diagram}}** dessine le schéma du tableau.

## Contrôler

Le panneau **{{t:panel-checks-name}}** compare le projet aux règles de votre pays, dont celles de
l'installation électrique : voir [conformité](conformite.md). Il ne remplace pas l'avis d'un
électricien.

Commandes pour un assistant : `elec.place`, `elec.link`, `elec.autoplace`, `elec.circuit.create`, `elec.list`.

Voir aussi : [plomberie](plomberie.md).
