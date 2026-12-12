# Référentiel de règles (S18.1)

Toute valeur réglementaire utilisée par PlanCraft (seuil de hauteur des surfaces, largeur de
passage, distance…) vient de ces fichiers, jamais du code (invariant INV-7).

## Organisation

- `schema.json` : schéma JSON (2020-12) de tous les fichiers de règles.
- `<pays>/<domaine>.json` : un pack par juridiction (code pays ISO en minuscules), un fichier par
  domaine (`surface`, `electricity`, `accessibility`, `urbanism`…). Chaque fichier est embarqué
  dans le logiciel par `crates/plancraft-rules/src/lib.rs` (`BUILTIN_FILES`).

## Une règle

- `id` : `pays.domaine.nom`, en minuscules (`fr.surface.habitable`).
- `summary` : résumé **reformulé** par langue, la langue du pays obligatoire. Jamais d'extrait
  recopié d'une norme payante : une norme se cite par sa référence.
- `nature` (facultatif) : `regulation` (texte réglementaire, par défaut) ou `practice` (règle de
  l'art, usage de la profession non obligatoire, par exemple la loi de Blondel).
- `check` (facultatif) : contrôle évalué par `rules.check` (`min` ou `max` d'une propriété d'objet
  comparée à un paramètre).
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
conforme au schéma, sans source, ou non embarqué (`cargo test -p plancraft-rules`).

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
