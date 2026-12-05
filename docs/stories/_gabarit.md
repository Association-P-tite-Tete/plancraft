---
id: S00.0            # identifiant du backlog (docs/backlog.yaml), jamais réutilisé
type: story          # story | spike | bug
title: "Ce qui marche quand la story est faite"
parent: E00          # épique
priority: mvp        # mvp | v1 | v2
mode: tous           # simple | avance | tous
ticket: 0            # numéro du ticket GitHub
risk: medium         # low | medium | high : impact si c'est faux, avec la raison dans Notes
after: []            # prérequis : stories qui doivent être fusionnées avant (S01.1, …)
invariants: [INV-1, INV-2, INV-3, INV-4, INV-6]   # docs/invariants.md
commands: []         # commandes du registre ajoutées ou modifiées (wall.create, …)
context: []          # documents à lire avant de coder, chemins depuis la racine du dépôt
refined: false       # true quand Cédric a validé Critères d'acceptation et Vérification
arch_validated: false  # true quand le Guide d'implémentation suit l'architecture validée
hitl: false          # true si une personne fait une partie du travail (préciser dans Notes)
---

<!-- Gabarit PlanCraft d'une story prête à implémenter (méthode BMAD v7 adaptée).
     Règles d'écriture : docs/stories/README.md. Supprimer les commentaires en remplissant. -->

# S00.0 — Titre

## Récit

En tant que [utilisateur du PRD : entreprise de rénovation, marchand de biens, particulier, agent IA],
je veux [capacité], afin de [bénéfice].

[1 à 2 phrases : ce que la story apporte à l'épique, sans recopier le PRD.]

## Critères d'acceptation

<!-- EARS en français : une seule obligation (« doit ») par ligne, voix active, sujet nommé,
     25 mots au plus, aucun qualificatif vague (« rapide », « simple », « correct »).
     Formes : « QUAND …, le système doit … » · « SI …, ALORS le système doit … »
     · « PENDANT …, le système doit … » · « OÙ [option active], le système doit … ».
     Chaque exigence a au moins une ligne dans Vérification. Inclure les cas d'erreur. -->

- **REQ-01 — [Libellé court] :** QUAND [déclencheur], le système doit [résultat observable].
- **REQ-02 — [Cas d'erreur] :** SI [condition indésirable], ALORS le système doit [erreur ou repli observable].

## Invariants et limites

- Invariants : INV-1 (commande d'abord), INV-3 (annulable), …
- Ne doit pas changer : [comportement voisin ou contrat existant à préserver].
- Hors périmètre : [ce qui est traité par une autre story, avec son identifiant].

## Contrat des commandes

<!-- Une ligne par commande. Le schéma définitif est dans le code ; ici le contrat attendu.
     « Sans objet » si la story n'ajoute aucune commande (rare : voir INV-1). -->

| Commande | Entrée | Sortie | Erreurs | Annulation |
| --- | --- | --- | --- | --- |
| `domaine.verbe` | `{champ: type, …}` | `{champ: type, …}` | `code_erreur` : cas | inverse ou état restauré |

Exposition : CLI `plancraft-cli run` · MCP outil `domaine.verbe` · interface : [outil, raccourci].

## Vérification

| Cas | Entrée / condition | Résultat observable attendu | Méthode |
| --- | --- | --- | --- |
| REQ-01 | [entrée valide] | [sortie, état du projet] | test unitaire / test CLI / test MCP |
| REQ-02 | [entrée invalide] | [code d'erreur, projet inchangé] | test négatif |

Vérifier : [une vérification de bout en bout qu'une personne qui n'a pas codé peut lancer, par
exemple une commande `plancraft-cli` et la sortie attendue].

## Règles et normes

<!-- Règles réglementaires utilisées, par pays : référence de la règle dans le référentiel
     (INV-7), texte source, version, date de vérification. « Sans objet » sinon. -->

- Sans objet.

## Interface

<!-- Outil, icône, raccourci, mode simple/avancé, états (vide, erreur, chargement), clés de
     traduction. Renvoyer aux documents d'interface validés. « Sans objet » si aucune interface. -->

- Sans objet.

## Guide d'implémentation

<!-- Ce que le développeur doit savoir pour coder sans redécouvrir le contexte (Dev Notes BMAD).
     Provisoire tant que arch_validated: false. Pas de code complet : des décisions et des pistes. -->

**Où coder** : [crates et modules concernés, nouveaux fichiers].

**Modèle et données** : [types ajoutés ou modifiés, champs de project.json, migration].

**Tâches** (dans l'ordre, tests d'abord) :
- [ ] Écrire les tests de la section Vérification (REQ-01, REQ-02)
- [ ] [Tâche] (REQ-01)
- [ ] Ajouter la commande au registre, à `docs/commands.md` et au catalogue MCP
- [ ] `cargo fmt`, `clippy -D warnings`, `cargo test` verts

**Pièges connus** : [cas limites, tolérances numériques, performance].

**Bibliothèques** : [bibliothèque, version, licence vérifiée compatible MIT/Apache].

## Références

<!-- `type — chemin ou URL, section`, ouverts avant d'être cités. -->

- épique — docs/epics/E00.md
- architecture — docs/architecture.md, section …

## Notes

<!-- Seulement ce qui n'est pas réglé, une ligne marquée par point :
     Hypothèse : … · Question ouverte : … · Inconnu : … (bloque le démarrage)
     · Décision (AAAA-MM-JJ) : … · Abandonné : … · Risque : … -->

- Risque : medium, [raison en une ligne].
