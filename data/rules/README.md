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
- `nature` (facultatif) : `regulation` (texte réglementaire, par défaut) ou `practice` (règle de
  l'art, usage de la profession non obligatoire, par exemple la loi de Blondel).
  recopié d'une norme payante : une norme se cite par sa référence.
- `check` (facultatif) : contrôle évalué par `rules.check` (`min` ou `max` d'une propriété d'objet
  comparée à un paramètre).
- `versions` : une entrée par version du texte, sans chevauchement. `valid_from` est inclus,
  `valid_until` exclu (absent : toujours en vigueur). Chaque version a ses `parameters`
  (`{"value": 1800, "unit": "mm"}`), sa `source` (`text`, `article`, `version`, `url`) et son
  `status`.

## Vérification

Une règle saisie est `unverified` : tout résultat qui l'utilise affiche « règle non vérifiée ».
Elle devient `verified` quand une personne l'a relue sur le texte officiel (Légifrance pour la
France) : renseigner `verified_on`, `verified_by` et le lien `url`. La CI refuse un fichier non
conforme au schéma, sans source, ou non embarqué (`cargo test -p plancraft-rules`).
