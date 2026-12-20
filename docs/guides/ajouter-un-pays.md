# Ajouter un pays

*English version: [add-a-country.md](add-a-country.md).*

Ce guide s'adresse aux personnes qui veulent apporter les règles de leur pays (ou de leur région)
à PlanCraft, sans connaître son code. Un pays s'ajoute par un **pack de règles** : un dossier de
fichiers JSON sous `data/rules/`. Le format est décrit dans [`data/rules/README.md`](../../data/rules/README.md)
et vérifié par les schémas `data/rules/pack.schema.json` et `data/rules/schema.json`.

## 1. Avant de commencer

- Ouvrez un ticket avec le modèle **« Nouveau pays »** (onglet *Issues* > *New issue*) : vous y
  dites quel pays, quels domaines (surfaces, escaliers, sécurité…) et quels textes officiels.
- Code de la juridiction : ISO 3166-1 alpha-2 pour un pays (`BE`, `CH`), ISO 3166-2 pour une région
  (`BE-BRU`, `CH-VD`, `CA-QC`). Une région déclare son pays en `parent` et hérite de ses règles.
- Un exemple complet vous attend : le pack du pays fictif `XX` dans [`data/rules/xx/`](../../data/rules/xx/)
  (valeurs inventées ; il n'est jamais chargé par l'application).

## 2. Copier le gabarit

1. Copiez [`data/rules/_template/`](../../data/rules/_template/) en `data/rules/<code en minuscules>/`,
   par exemple `data/rules/be/`.
2. Dans `pack.json` : remplacez `XY` par votre code, mettez la `version` (`0.1.0` pour commencer),
   la date `published_on`, les `languages` (la langue du pays d'abord ; l'anglais est bienvenu), la
   liste des `domains` et les `defaults` du profil pays (langue des documents, `locale`, papier,
   devise, profil de TVA, conventions graphiques).
3. Un fichier `<domaine>.json` par domaine déclaré, ni plus ni moins.

## 3. Écrire une règle

- `id` : `<pays>.<domaine>.<nom>` en minuscules (`be.stairs.riser_height`), `country` et `domain`
  identiques à l'identifiant.
- `summary` : une phrase **reformulée** par langue du pack. Jamais de copie du texte d'une norme.
- `nature` : `regulation` (obligatoire, par défaut) ou `practice` (règle de l'art).
- `versions` : une entrée par version du texte, avec `valid_from` (inclus) et `valid_until` (exclu,
  absent si toujours en vigueur), les `parameters` (valeur et unité : `mm`, `m2`, `deg`…) et la
  `source`.
- `check` (facultatif) : contrôle automatique d'une propriété d'objet (`min` ou `max` de la largeur
  de passage d'une porte, par exemple ; voir `data/rules/xx/safety.json`).
- `cases` : au moins un cas de test. Un cas donne une date et les valeurs attendues ; pour une
  règle à contrôle, une mesure et l'écart attendu. Les cas s'exécutent à chaque chargement et en CI.

## 4. Checklist de sourçage

Pour chaque version de chaque règle, la `source` doit permettre à n'importe qui de retrouver le
texte :

- [ ] **Texte** : nom officiel du texte (loi, décret, code, norme) dans `source.text`.
- [ ] **Version** : version ou date de publication du texte dans `source.version`, article dans
  `source.article`.
- [ ] **Date** : date de consultation dans `source.consulted_on` (AAAA-MM-JJ) ; si le texte a été lu
  ailleurs que sur le site officiel, où dans `source.consulted_via`.
- [ ] **Lien** : adresse de la publication officielle dans `source.url`.
- [ ] **Statut** : `unverified` à la saisie ; `verified` seulement après relecture sur le texte
  officiel.
- [ ] **Relecteur** : la personne qui a relu, dans `verified_by`, avec `verified_on`. Ce n'est pas la
  personne qui a saisi la règle.

## 5. Règles clean-room

PlanCraft est un logiciel libre et indépendant ([CONTRIBUTING.md](../../CONTRIBUTING.md)) :

- **Reformulez** : chaque résumé est écrit avec vos mots ; une valeur chiffrée (une hauteur, une
  largeur) se reprend, une phrase ne se recopie pas.
- **Aucune norme payante recopiée** : une norme payante se cite par sa référence (numéro, année,
  article) ; ni extrait, ni tableau, ni figure.
- **Aucun symbole calqué** : les symboles graphiques d'un pays sont dessinés par le projet à partir
  de descriptions publiques, jamais copiés d'une norme, d'un guide ou d'un logiciel.
- Aucune donnée ni texte tiré d'un logiciel propriétaire, de ses bibliothèques ou de sa
  documentation interne.

## 6. Vérifier

- `cargo test -p plancraft-rules` : schémas, fichiers déclarés, cas de test.
- Sans recompiler : `plancraft-cli run --command rules.packs.load '{"path": "data/rules/be"}'` charge
  votre pack, exécute ses cas et donne le nombre de règles chargées ; un assistant (MCP) peut
  enchaîner `rules.packs.load` puis `rules.list {"country": "BE"}`.
- Un pack refusé renvoie `invalid_pack` avec le fichier et le chemin JSON de l'erreur.

## 7. Livrer

- Pour que l'application embarque votre pack, ajoutez chacun de ses fichiers à `BUILTIN_FILES`
  dans `crates/plancraft-rules/src/lib.rs` (la CI vérifie que rien n'est oublié), ou demandez-le
  dans le ticket.
- Ouvrez une pull request qui ferme le ticket, case clean-room cochée, sources dans la rubrique
  « Sources publiques ».
