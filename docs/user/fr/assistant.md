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

## Garder la main

Chaque action de l'assistant est notée au journal, avec son origine, et s'annule comme les vôtres
(`history.undo`). L'assistant lit vos préférences mais ne les change pas.

Le branchement d'un assistant est décrit dans le guide technique MCP du dépôt.

Voir aussi : [démarrer](demarrer.md).
