# Stories : du backlog au ticket prêt à implémenter

Objectif : quiconque prend un ticket trouve dans `docs/stories/<id>.md` tout ce qu'il faut pour coder,
sans redécouvrir le contexte ni deviner le comportement attendu.

## Méthode

Gabarit inspiré de la méthode BMAD v7 (agent Product Owner, « Refined Story ») : la story est un
**contrat de vérification** (exigences EARS, invariants, tableau de vérification, références).
Adaptation PlanCraft : on y ajoute le **contrat des commandes** (règle « commande d'abord »), les
**règles et normes** sourcées par pays, l'**interface** et un **guide d'implémentation** (les
« Dev Notes » de BMAD), parce qu'un contributeur qui prend un ticket n'a pas d'agent pour préparer
son plan.

Gabarit : [`_gabarit.md`](_gabarit.md). Invariants communs : [`../invariants.md`](../invariants.md).

## Où vivent les fichiers

| Quoi | Où | Qui l'écrit |
| --- | --- | --- |
| Liste, ordre, priorité, mode, critères courts | `docs/backlog.yaml` | backlog (source unique) |
| Story à l'état d'ébauche | `docs/stories/<id>.md` sans en-tête YAML | généré par `scripts/backlog.py docs` |
| Story affinée | `docs/stories/<id>.md` avec en-tête YAML | écrit à la main (ou par Claude), validé par Cédric |
| Ticket GitHub | issue `<id> <titre>` | `scripts/backlog.py github` |
| Avancement (en cours, revue, fait) | ticket et PR GitHub | jamais dans le fichier de story |

`scripts/backlog.py docs` ne réécrit **jamais** une story qui a un en-tête YAML : une fois affinée,
elle appartient au fichier.

## Cycle de vie

1. **Ébauche** : générée depuis le backlog (titre, critères courts).
2. **À affiner** : on remplit le gabarit (`refined: false`). Les points non réglés vont dans Notes
   (`Hypothèse :`, `Question ouverte :`, `Inconnu :`).
3. **Prête** (`refined: true`) : Cédric a validé Critères d'acceptation et Vérification, plus aucun `Inconnu :`,
   prérequis (`after`) connus. `scripts/backlog.py github --sync-ready` pose l'étiquette `ready`.
   Si le titre ou les critères courts changent dans le backlog, `scripts/backlog.py github --update`
   met à jour le ticket (cases déjà cochées conservées ; `--dry` pour un essai à blanc).
4. **Prête, architecture validée** (`arch_validated: true`) : le Guide d'implémentation suit
   l'architecture validée. Tant que c'est `false`, le guide est indicatif.
5. En cours, revue, fait : suivi par GitHub (une story = une branche `story/<id>-<slug>` = une PR
   qui ferme le ticket).

## Définition de « prête » (DoR)

`python3 scripts/backlog.py check` vérifie automatiquement (aussi en CI) :
- en-tête complet (`id`, `title`, `parent`, `priority`, `mode`, `risk`, `refined`, …) et cohérent
  avec `docs/backlog.yaml` ;
- toutes les sections du gabarit présentes ;
- chaque `REQ-nn` contient « doit » une seule fois et apparaît dans le tableau de Vérification ;
- invariants cités présents dans `docs/invariants.md` ; prérequis présents dans le backlog ;
  chemins de `context` existants ;
- story `refined: true` : aucune ligne `Inconnu :` et une ligne `Vérifier :`.

À relire par une personne : exigences testables sans regarder le code, cas d'erreur couverts, taille
raisonnable (une capacité vérifiable de bout en bout, une PR relisible), sources publiques citées.

## Définition de « fait » (DoD)

- Tous les cas de Vérification sont des tests automatisés qui passent (sauf méthode « manuelle »).
- Commandes au registre, dans `docs/commands.md` et dans le catalogue MCP.
- `cargo fmt`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace` verts.
- Textes par clés de traduction (INV-6), règles par le référentiel (INV-7).
- PR avec la case clean-room cochée et les sources publiques citées.

## Règles d'écriture

- Critères d'acceptation en **EARS français** : `QUAND …, le système doit …` ; `SI …, ALORS le système doit …` ;
  `PENDANT …, le système doit …` ; `OÙ [option], le système doit …`. Une obligation par ligne,
  25 mots au plus, aucun qualificatif vague, valeurs chiffrées avec unité.
- Identifiants d'exigence locaux à la story (`REQ-01`) ; ailleurs on écrit `S03.1/REQ-01`.
- Pas de recopie du PRD ni de l'architecture : on cite (`type — chemin, section`).
- Pas de code complet dans la story ; des décisions, des pistes et les fichiers concernés.
- Jamais le nom d'un produit concurrent (INV-4).

## Exemples

- [S02.1](S02.1.md) — socle technique, aucune interface.
- [S03.1](S03.1.md) — fonction de dessin avec interface et commandes.
- [S05.2](S05.2.md) — calcul réglementaire, dépend de la vérification des textes (S18.2).
