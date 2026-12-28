---
title: Rénovation et état des lieux
help_id: guide.renovation
order: 10
---

Dessinez d'abord la maison telle qu'elle est, puis ce que vous démolissez et ce que vous
construisez : PlanCraft garde les trois états dans le même plan.

![Cloison à démolir et désordre repéré](/guide/captures/fr/renovation.png)

## Dessiner l'existant

1. Dans la barre du haut, cliquez **{{t:renovation-phase-existing}}**. Le bandeau
   « {{t:renovation-banner-existing}} » rappelle ce mode.
2. Tracez les murs, portes et fenêtres comme d'habitude.
3. Cliquez **{{t:renovation-phase-new}}** : tout ce que vous dessinez ensuite est neuf.

Un élément dessiné dans le mauvais état se corrige par un clic droit :
**{{t:renovation-mark-existing}}** ou **{{t:renovation-mark-new}}**.

## Démolir

1. En mode avancé, choisissez **{{t:tool-renovation-demolish}}** (touche X). Un carré hachuré
   accompagne le pointeur.
2. Cliquez l'élément existant à démolir (`phase.demolish`). Il reste au plan, marqué à démolir.

Un élément neuf ne se démolit pas : supprimez-le avec Suppr.

## Montrer un état ou l'autre

Les boutons de la légende, dans la barre du bas, choisissent ce que montre la vue :
**{{t:legend-phase-kept}}**, **{{t:legend-phase-demolished}}**, **{{t:legend-phase-new}}** ou
**{{t:legend-phase-overlay}}**, qui affiche tout.

## Relever les désordres

Fissure, humidité, bois abîmé : notez-les sur le plan pendant la visite.

1. Choisissez **{{t:tool-defect-add}}** et cliquez l'endroit : un repère numéroté se pose
   (`defect.add`). Posé sur un mur, il le suit quand le mur bouge ; si le mur est supprimé, le repère
   reste à sa place.
2. Sélectionnez le repère pour choisir son type, sa gravité de 1 à 3 et écrire un commentaire dans
   **{{t:panel-inspector-name}}**.
3. Ouvrez le panneau **{{t:panel-defects-name}}** avec le bouton + de la colonne de droite. Il liste
   les repères ; déposez une photo sur une ligne pour l'ajouter. La
   position GPS et le nom du fichier n'entrent pas dans le projet ; cochez
   **{{t:defect-panel-keep-gps}}** avant l'ajout pour garder la position
   (photos JPEG seulement). Annuler cet ajout ne suffit pas à retirer la position du fichier
   enregistré : elle y reste tant que l'ajout peut être rétabli.
4. **{{t:defect-panel-report}}** produit un PDF avec le plan repéré et la liste.

Copier un mur ne copie pas ses repères.

Voir aussi : [murs](murs.md), [dossier acquéreur](dossier.md).
