---
title: Assistant IA
help_id: guide.assistant
order: 12
---

## Ce que fait l'assistant

Un assistant IA (Claude ou tout client compatible MCP) pilote PlanCraft avec les mêmes commandes
que vous. Il peut lire le projet (`project.describe`), dessiner, coter, contrôler les règles.

![Journal de l'assistant](/guide/captures/fr/assistant.png)

## Propositions

Pour un changement important, l'assistant prépare une **proposition** (`proposal.create`) : vous
voyez l'aperçu (`proposal.preview`), puis vous l'acceptez (`proposal.apply`) ou la refusez
(`proposal.discard`). Les opérations sensibles, comme la suppression d'un mur porteur, demandent
toujours votre accord.

Dans l'application, la proposition en attente s'affiche dans un bandeau sous la vue, que vous l'ayez
demandée ou qu'un agent connecté l'ait faite. Son aperçu est tracé en tireté magenta sur le plan.
**{{t:proposal-banner-apply}}** (Entrée) l'applique, **{{t:proposal-banner-edit}}** change ses valeurs,
**{{t:proposal-banner-discard}}** (Échap) la retire. Si le projet a changé entre-temps, la proposition
est gardée et les objets en conflit sont entourés.

## Demander dans l'application

Dans l'application de bureau, **{{t:commandbar-ask}}** ouvre un champ : écrivez ce que vous voulez, puis
Entrée. L'assistant répond par une proposition ou par une question. **{{t:commandbar-dictate}}** ouvre le
même champ pour la dictée de votre système ; rien n'est envoyé avant Entrée.

La première fois, collez la clé d'API de votre compte chez le fournisseur. Elle est rangée dans le
trousseau du système, jamais dans le projet. Le texte de la demande et les éléments du projet utiles à
la réponse partent chez ce fournisseur, qui facture son usage sur votre compte.

## Garder la main

Chaque action de l'assistant est notée au journal, avec son origine, et s'annule comme les vôtres
(`history.undo`). L'assistant lit vos préférences mais ne les change pas.

Le branchement d'un assistant est décrit dans le guide technique MCP du dépôt.

Voir aussi : [démarrer](demarrer.md).
