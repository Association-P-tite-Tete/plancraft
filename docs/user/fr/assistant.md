---
title: Assistant IA
help_id: guide.assistant
order: 24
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

## Connecter une IA

La première fois, **{{t:commandbar-ask}}** ouvre le panneau **{{t:panel-assistant-name}}**. Choisissez :

- **{{t:assistant-way-key}}** : Mistral, Google, OpenAI, Anthropic ou une autre adresse compatible. Le
  bouton du fournisseur ouvre la page où créer votre clé ; collez-la, puis **{{t:assistant-test}}**. Le
  paiement doit être activé sur votre compte chez lui : un abonnement à son application ne suffit pas toujours.
- **{{t:assistant-way-local}}** : ouvrez Ollama ou LM Studio, choisissez un modèle qui sait utiliser les
  outils, puis **{{t:assistant-test}}**. Réglez sa mémoire de travail (« Context length ») à 64 000, sinon
  il ne peut pas lire un projet entier. Rien ne part sur Internet, sauf si vous
  avez activé LM Link dans LM Studio : un autre de vos appareils peut alors répondre.

L'essai vérifie la clé, le modèle et son accès aux outils, sans rien envoyer de votre projet. S'il
échoue, le panneau dit pourquoi et quoi faire.

Pour une demande, votre phrase et les parties du projet utiles à la réponse partent chez le fournisseur
choisi, qui facture son usage sur votre compte ; le panneau donne une estimation du prix avant de
commencer, puis les jetons de la dernière demande. La clé est rangée dans le trousseau du système,
jamais dans le projet, et n'est envoyée qu'à ce fournisseur.

Quel que soit votre choix, l'IA a les mêmes droits : elle propose, vous validez.

## Garder la main

Chaque action de l'assistant est notée au journal, avec son origine, et s'annule comme les vôtres
(`history.undo`). L'assistant lit vos préférences mais ne les change pas.

Le branchement d'un assistant est décrit dans le guide technique MCP du dépôt.

Voir aussi : [démarrer](demarrer.md).
