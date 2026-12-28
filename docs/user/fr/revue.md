---
title: Partager pour revue
help_id: guide.review
order: 19
---

Un client ou un artisan peut regarder votre plan, mesurer et vous laisser des remarques dans son
navigateur, sans installer PlanCraft et sans pouvoir modifier votre projet.

![Panneau Remarques](/guide/captures/fr/revue.png)

## Envoyer le plan

1. Ouvrez le panneau **{{t:panel-issues-name}}** avec le bouton + de la colonne de droite.
2. Cliquez **{{t:export-format-review}}** (`review.export`). L'application de bureau écrit un dossier, à
   envoyer entier ou réduit à son fichier `index.html`. Le navigateur met directement cette page dans
   vos téléchargements.
3. Envoyez le fichier par courriel ou par messagerie.

Pour ne joindre que certaines feuilles, ou aucune, passez par **{{t:menu-file-export}}** et
cochez-les.

## Ce que contient la page

Toute personne qui a le fichier peut tout y voir : relisez-la avant l'envoi. Elle contient :

- le plan de **tous les niveaux**, avec les noms des pièces, les cotes, les textes et les désordres
  notés pendant une visite ;
- les **feuilles** choisies, avec leur cartouche : votre entreprise, le client et l'adresse s'ils y
  figurent.

Ce que vous avez masqué dans le plan (un métier, un objet, un calque) n'est pas dans la page. Pour le
montrer quand même, passez par **{{t:menu-file-export}}** et cochez
**{{t:export-option-review-export-include-hidden}}**. Les feuilles gardent toujours leur contenu.

La page ne contient pas votre fichier de projet.

## Ce que voit la personne

Elle ouvre le fichier d'un double-clic, même sans connexion. Elle choisit un niveau, masque un métier,
puis :

- **{{t:review-measure}}** : elle touche deux points et lit la distance ;
- **{{t:review-remark}}** : elle touche un endroit, écrit sa remarque et son nom ;
- **{{t:review-pdf}}** : elle récupère vos feuilles à l'échelle.

Quand elle a fini, **{{t:review-send}}** met un fichier `.bcf` dans ses téléchargements. Elle vous le
renvoie.

## Lire les remarques

Déposez le fichier reçu dans la vue, ou cliquez **{{t:issue-panel-import}}** (`bcf.import`). Le
panneau **{{t:panel-issues-name}}** les liste. Cliquez une remarque pour aller à l'endroit et
sélectionner l'objet visé (`issue.open`). Une cible marque le point touché. Rouvrir le même fichier ne crée pas de doublon.

Le BCF est un format ouvert : un architecte ou un bureau d'études peut vous envoyer ses remarques de
la même façon depuis son logiciel, en version 3.0.

Voir aussi : [exporter](export.md), [feuilles](feuilles.md).
