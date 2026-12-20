# Journal des changements de règles

Toute pull request qui modifie un fichier de règles (`data/rules/<pays>/*.json`) ajoute ici une
entrée, en tête de liste, qui cite l'identifiant de **chaque** règle ajoutée, modifiée ou retirée.
Le contrôle « Journal des règles » (`scripts/rules_watch.py changelog`, job *Règles story,
clean-room, MCP*) refuse la PR sinon (S18.8).

Format d'une entrée :

```
## AAAA-MM-JJ — story ou motif (#PR)
- `fr.domaine.regle` : ce qui change (valeur, version du texte, statut), source citée et datée.
```

Une revérification sans changement de valeur s'inscrit aussi : `verified_on` change, donc la règle
change. La tâche mensuelle « Veille réglementaire » (`.github/workflows/rules-watch.yml`) ouvre ou
met à jour le ticket « Veille réglementaire : règles à revérifier » quand une version en vigueur a
été vérifiée il y a plus de 12 mois.

Les entrées antérieures au 2026-12-19 ont été reconstituées depuis l'historique du dépôt.

## 2026-12-19 — S18.13 seuils RE2020 des extensions, relecture (#384)
- `fr.thermal_new.extension_regime`, `fr.thermal_new.application_dates` : bornes strictes, version 2022 refaite (R. 172-3 historique, arrêté du 4 août 2021 art. 3 II), grille des surélévations de juillet 2026, dates d'application précisées ; sources Légifrance consultées le 2026-12-19 ; `verified` le 2026-12-19 (Association P'tite Tête).

## 2026-12-19 — S23.3 pack des projets sans pays (#337)
- Pack `data/rules/zz/` (juridiction `ZZ`, alias `none`), recommandations d'ergonomie seulement
  (`nature: practice`, sévérité `advice`) : `zz.ergonomics.corridor_width`,
  `zz.ergonomics.door_clear_width`, `zz.ergonomics.door_height`, `zz.stairs.blondel`,
  `zz.stairs.riser_height`, `zz.stairs.headroom` : ajoutées, chacune avec une source publique ou
  `project_recommendation`.

## 2026-12-17 — S08.3 circuits et tableau électrique (#321)
- `fr.electrical.circuits` : ajoutée, deux versions (avant et depuis le 2025-09-01), `unverified`
  (relecture humaine à faire, norme non lue par l'IA).

## 2026-12-17 — S09.2 réseaux d'eau et d'évacuation (#320)
- `fr.plumbing.waste_slope`, `fr.plumbing.waste_diameter` : ajoutées, règles de l'art,
  `unverified`.

## 2026-12-12 — S23.1 packs de règles par juridiction (#291)
- Pack `data/rules/fr/` (manifeste `pack.json`) ; cas de test (`cases`) ajoutés à chaque règle :
  `fr.surface.habitable`, `fr.surface.habitable_minimum`, `fr.surface.carrez`,
  `fr.surface.carrez_tolerance`, `fr.surface.floor_area`, `fr.surface.footprint`,
  `fr.decence.main_room`, `fr.safety.guardrail_height`, `fr.stairs.blondel`,
  `fr.stairs.riser_height`, `fr.stairs.headroom`. Versions, valeurs et statuts inchangés.

## 2026-12-11 — S18.2 règles de surfaces et de décence sourcées (#275)
- `fr.surface.habitable`, `fr.surface.habitable_minimum`, `fr.surface.floor_area`,
  `fr.surface.carrez_tolerance` (version du 2014-12-22) : `verified` le 2026-12-11 par Cédric
  Petitcuenot sur le texte officiel.
- `fr.surface.carrez`, `fr.surface.footprint`, `fr.decence.main_room` : sources consultées
  ajoutées (`consulted_on`, `consulted_via`), restent `unverified`.

## 2026-12-09 — S18.1 référentiel (#268), S04.2 trémies (#270), S04.3 escaliers (#271)
- Premières règles saisies, `unverified` : surfaces (`fr.surface.habitable`, `fr.surface.carrez`),
  garde-corps (`fr.safety.guardrail_height`), escaliers (`fr.stairs.blondel`,
  `fr.stairs.riser_height`, `fr.stairs.headroom`).
