---
title: Démarrer
help_id: guide.start
order: 1
---

PlanCraft dessine des plans de maison et de rénovation en 2D et en 3D. Tout ce que fait
l'interface passe par une **commande** du registre : la même action est possible au clavier, en
ligne de commande ou par un assistant IA.

## Créer un projet

1. Choisissez **{{t:menu-file-new}}** (Ctrl+N). Le projet reçoit le profil de votre pays : unités,
   papier, conventions graphiques et règles applicables (commande `project.new`).
2. Donnez-lui un nom et les coordonnées du client dans les informations du projet
   (`project.set_info`).
3. Enregistrez avec **{{t:menu-file-save}}** (Ctrl+S) : un fichier `.plancraft` contient tout le
   projet (`project.save`).

![Fenêtre principale](/guide/captures/fr/demarrer.png)

## Se repérer

- La barre d'outils en haut donne les outils de dessin ; **{{t:tool-select}}** revient à la
  sélection.
- La vue au centre montre le niveau courant ; **{{t:menu-view-fit}}** cadre tout le plan.
- Le panneau de droite affiche les propriétés de l'objet sélectionné et le journal.
- Chaque action s'annule avec **{{t:menu-edit-undo}}** (Ctrl+Z), y compris celles de l'assistant
  (`history.undo`).

## Régler l'application

Ctrl+, ouvre les préférences : langue, unités des nouveaux projets, thème, sauvegarde
automatique. Le mode simple masque les réglages avancés (`mode.set`).

Pages suivantes : [murs](murs.md), puis [ouvertures](ouvertures.md).
