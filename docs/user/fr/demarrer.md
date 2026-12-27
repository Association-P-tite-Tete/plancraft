---
title: Démarrer
help_id: guide.start
order: 1
---

PlanCraft dessine des plans de maison et de rénovation en 2D et en 3D. Tout ce que fait
l'interface passe par une **commande** du registre : la même action est possible au clavier, en
ligne de commande ou par un assistant IA.

## Créer un projet

1. Choisissez **{{t:menu-file-new}}** (Ctrl+N). Le pays choisi règle le papier, les
   conventions graphiques et les règles applicables ; les unités, proposées selon vos préférences,
   se changent à l'étape **{{t:newproject-step-options}}** (commande `project.new`).
2. Donnez-lui un nom et les coordonnées du client dans les informations du projet
   (`project.set_info`).
3. Enregistrez avec **{{t:menu-file-save}}** (Ctrl+S) : un fichier `.plancraft` contient tout le
   projet (`project.save`). La première fois, l'application de bureau demande où le ranger ; dans le
   navigateur, le projet [reste sur cet appareil](versions.md#où-sont-vos-projets).

![Fenêtre principale](/guide/captures/fr/demarrer.png)

## Se repérer

- La colonne de gauche range les outils par métier : cliquez un métier, puis un outil dans la liste
  à côté. **{{t:tool-select}}**, dans la barre sombre sous la vue, revient à la sélection.
- Chaque outil qui a un raccourci affiche sa lettre dans la palette : tapez-la dans la vue pour
  choisir l'outil. Une lettre tapée pendant un tracé ou une saisie n'en change pas.
- La vue au centre montre le niveau courant ; **{{t:menu-view-fit}}**, au-dessus d'elle à droite, cadre
  tout le plan.
- À droite, des onglets donnent la liste des objets, les propriétés de l'objet sélectionné, la
  bibliothèque et le journal ; le bouton « + » ouvre les autres panneaux.
- Chaque action s'annule avec **{{t:menu-edit-undo}}** (Ctrl+Z), y compris celles de l'assistant
  (`history.undo`).

## Sélectionner et modifier

- Cliquez un élément pour le choisir ; Maj+clic l'ajoute à la sélection ou l'en retire.
- Tirez un rectangle de gauche à droite pour choisir ce qu'il contient en entier, de droite à
  gauche pour choisir tout ce qu'il touche (`selection.set`).
- Tirez le carré central pour déplacer la sélection, le rond pour la tourner par pas de 15°
  (`edit.move`, `edit.rotate`). Pendant le geste, tapez une distance ou un angle, puis Entrée.
- Ctrl+C, Ctrl+V et Ctrl+D copient, collent et dupliquent ; Suppr supprime (`edit.delete`).
- Le clic droit ouvre le menu de la sélection : dupliquer, symétrie, réseau, supprimer,
  propriétés.

## Utiliser le clavier seul

- F6 passe à la zone suivante de la fenêtre (outils, vue, barre de commande, panneaux), Maj+F6 à
  la précédente ; Tab va d'un bouton à l'autre.
- Dans la vue, les flèches déplacent un repère sur la grille (dix fois plus fin avec Maj), Espace
  clique, Entrée termine le tracé. Échap l'abandonne, sauf pour un mur ou une
  cloison : les segments posés sont gardés.
- Le panneau **{{t:panel-outline-name}}** range les objets en arborescence : flèches pour
  parcourir et déplier, Entrée pour choisir, Maj+Entrée pour ajouter à la sélection, M pour masquer.

## Régler l'application

Ctrl+, ouvre les préférences : langue, unités des nouveaux projets, thème, sauvegarde
automatique. Le mode simple masque les réglages avancés (`mode.set`).

Page suivante : [votre premier plan](premierplan.md), pas à pas. Voir aussi : [murs](murs.md),
[raccourcis](raccourcis.md), [navigateur ou bureau](versions.md).
