# Référentiel de règles (S18.1, S23.1)

Toute valeur réglementaire utilisée par PlanCraft (seuil de hauteur des surfaces, largeur de
passage, distance…) vient de ces fichiers, jamais du code (invariant INV-7).

## Organisation (packs par juridiction, S23.1)

- `schema.json` : schéma JSON (2020-12) des fichiers de règles.
- `pack.schema.json` : schéma JSON du manifeste d'un pack.
- `<juridiction>/` : un **pack** par juridiction, dossier nommé d'après son code en minuscules
  (`fr`, `be`, `be-bru`, `ch-vd`). Il contient :
  - `pack.json`, le manifeste : `jurisdiction` (ISO 3166-1 alpha-2 pour un pays, `FR` ; ISO 3166-2
    pour une région, `BE-BRU`, `CH-VD`, `CA-QC`), `parent` éventuel (une région hérite par défaut
    de son pays ; un pays n'a pas de parent), `version` (`MAJEUR.MINEUR.CORRECTIF`),
    `published_on`, `languages` (la langue du pays obligatoire), `domains` et `defaults` éventuel,
    valeurs par défaut du profil pays d'un projet (S23.2 : `doc_language`, `locale`, `units`,
    `paper`, `currency`, `vat_profile`, `graphic_conventions`), un champ absent venant du parent ;
  - un fichier `<domaine>.json` par domaine déclaré (`surface`, `electricity`, `accessibility`,
    `urbanism`…), ni plus ni moins.
- Chaque fichier d'un pack livré est embarqué dans le logiciel par
  `crates/plancraft-rules/src/lib.rs` (`BUILTIN_FILES`). Un pack ajouté hors du logiciel se charge
  sans recompiler par la commande `rules.packs.load {"path": ".../<juridiction>"}` ;
  `rules.packs.list` liste les packs chargés.

## Pack sans pays (S23.3)

`zz/` est le pack des projets sans pays : juridiction `ZZ` (code de la région inconnue dans CLDR,
réservé à l'usage privé par ISO 3166-1), désignée aussi par `none` (`project.set_locale`
`{"jurisdiction": "none"}`). Il ne contient que des recommandations d'ergonomie, contrôlées au
chargement : chaque règle est une règle de l'art (`nature: practice`), chaque contrôle a la
sévérité `advice` (jamais `error`) et chaque version cite une source publique (`url`) ou porte
`"project_recommendation": true` (recommandation du projet PlanCraft). Ses règles d'escaliers
portent les mêmes noms que celles des packs nationaux (`blondel`, `riser_height`, `headroom`) pour
que le calcul des escaliers fonctionne. Un projet sans pays reçoit l'avertissement
`no_regulatory_check` dans chaque rapport de contrôle et la mention « Aucune conformité
réglementaire vérifiée » dans le cartouche de ses feuilles. Ce pack n'a pas de régions.

## Ajouter un pays (S23.10)

Guide pas à pas : [`docs/guides/ajouter-un-pays.md`](../../docs/guides/ajouter-un-pays.md)
([English](../../docs/guides/add-a-country.md)). `_template/` est le gabarit à copier (juridiction
`XY` à remplacer) ; `xx/` est un pack d'exemple complet du pays fictif `XX`. Ces deux dossiers sont
validés par la CI mais jamais embarqués ni chargés par défaut (`NOT_SHIPPED` dans
`crates/plancraft-rules/src/lib.rs`).

## Héritage et surcharge

Quand une règle manque dans un pack régional, la règle de même identifiant du pack parent
s'applique ; quand elle existe dans les deux, celle de la région l'emporte. Les identifiants
gardent le préfixe du pays (`ch.stairs.min_width` dans `ch` comme dans `ch-vd`). La juridiction se
résout d'abord, la date ensuite : une règle régionale sans version à la date ne retombe pas sur le
parent. Deux packs pour la même juridiction sont refusés (`pack_conflict`).

## Une règle

- `id` : `pays.domaine.nom`, en minuscules (`fr.surface.habitable`).
- `summary` : résumé **reformulé** par langue, la langue du pays obligatoire. Jamais d'extrait
  recopié d'une norme payante : une norme se cite par sa référence.
- `nature` (facultatif) : `regulation` (texte réglementaire, par défaut) ou `practice` (règle de
  l'art, usage de la profession non obligatoire, par exemple la loi de Blondel).
- `check` (facultatif) : contrôle évalué par `rules.check` (`min` ou `max` d'une propriété d'objet
  comparée à un paramètre), ou liste de contrôles de propriétés différentes. Objets : `door`,
  `window`, `wall`, `stair`, `railing`. `scope: "upper_floors"` ne garde que les objets au-dessus du
  rez-de-chaussée (une fenêtre doit donner sur le vide). `message_key` nomme un message du
  catalogue quand « sous le minimum » ne dit pas quoi faire. Une règle sans `check` reste
  annoncée : `rules.check` la liste dans `not_evaluated`.
- `checked_by` (facultatif) : commande qui contrôle la règle quand une comparaison simple ne suffit
  pas (`stair.check`, `decency.check`…).
- `profile_notes` (facultatif) : par profil que la règle ne vise pas, clé du catalogue qui dit ce que
  ce profil laisse sans contrôle.
- `cases` : au moins un **cas de test**, exécuté à chaque chargement du pack et par la CI. Un cas
  a un `name`, une `date` et les valeurs attendues des `parameters` de la version en vigueur à
  cette date ; pour une règle à contrôle, une `measure` et l'écart attendu (`finding`), avec la `property` mesurée si la règle a plusieurs
  contrôles.
- `profiles` (facultatif) : profils réglementaires de projet auxquels la règle s'applique
  (`new_sale` neuf vendu, `new_own` neuf pour soi, `renovation`, `rental` location ; S18.9).
  Absent : la règle s'applique à tous les profils. `rules.check` n'applique à un projet que les
  règles de son profil ; un projet sans profil reçoit toutes les règles et l'avertissement
  `profile_missing`.
- `versions` : une entrée par version du texte, sans chevauchement. `valid_from` est inclus,
  `valid_until` exclu (absent : toujours en vigueur). Chaque version a ses `parameters`
  (`{"value": 1800, "unit": "mm"}`), sa `source` (`text`, `article`, `version`, `url`) et son
  `status`.

## Vérification

Une règle saisie est `unverified` : tout résultat qui l'utilise affiche « règle non vérifiée ».
Elle devient `verified` quand une personne l'a relue sur le texte officiel (Légifrance pour la
France) : renseigner `verified_on`, `verified_by` et le lien `url`. La CI refuse un fichier non
conforme au schéma, sans source, sans cas de test ou avec un cas faux, non déclaré par son
manifeste, ou non embarqué (`cargo test -p plancraft-rules`). Un pack refusé renvoie
`invalid_pack` avec le fichier et le chemin JSON de l'erreur.

## Journal et veille (S18.8)

Toute modification d'un fichier de règles ajoute une entrée à `docs/rules-changelog.md` qui cite
l'identifiant de chaque règle touchée (contrôle « Journal des règles » des PR). Chaque mois, le
workflow « Veille réglementaire » ouvre ou met à jour un ticket listant les versions en vigueur
vérifiées depuis plus de 12 mois : les relire sur le texte officiel, puis mettre à jour
`verified_on` et `verified_by`.

## Sources lues ailleurs que sur le texte officiel

Légifrance refuse les lectures automatiques (HTTP 403). Quand le texte a été lu sur une copie
(impression Légifrance publiée par une collectivité, version consolidée publiée par un organisme
public) ou sur une fiche officielle, la source le dit dans `consulted_via`, avec la date de
consultation dans `consulted_on`. Une telle règle reste `unverified` jusqu'à la relecture humaine
sur le texte officiel.

## Codes des listes

Les paramètres listes (`deductions`, `excluded`, `included`) contiennent des codes stables,
traduits par l'interface :

- Déductions communes : `walls`, `partitions`, `steps_and_stairwells`, `ducts`,
  `door_and_window_reveals`.
- Exclusions de la surface habitable : `unfinished_attics`, `cellars`, `basements`, `sheds`,
  `garages`, `terraces`, `loggias`, `balconies`, `outdoor_drying_areas`, `verandas`,
  `glazed_volumes`, `common_premises`, `outbuildings`.
- Exclusions Carrez : `cellars`, `garages`, `parking_spaces`.
- Déductions de la surface de plancher : `external_opening_reveals`, `stair_and_lift_voids`,
  `low_height`, `parking`, `attics_not_convertible`, `technical_rooms_collective`,
  `cellars_via_common_parts`, `collective_residential_share`.
- Emprise au sol : comprises `overhangs`, `projections` ; exclues `ornaments`, `canopies`,
  `unsupported_roof_overhangs`.

`threshold_inclusive` dit si une hauteur égale au seuil est exclue (`true`, surface de plancher :
« inférieure ou égale ») ou comptée (`false`, surface habitable et Carrez : « inférieure »).
