# Format de projet PlanCraft

Un projet PlanCraft est décrit par un fichier `project.json`. S01.2 l'enveloppe dans une archive
`.plancraft` (ZIP) avec ses ressources ; le contenu de `project.json` ne dépend pas de ce
conteneur.

- Schéma : [`project.schema.json`](project.schema.json), JSON Schema 2020-12, **généré depuis les
  types Rust** (`crates/plancraft-model`). Un test de la CI échoue si ce fichier diffère du schéma
  généré ; pour le régénérer : `PLANCRAFT_UPDATE_SCHEMA=1 cargo test -p plancraft-model --test format`.
- Le schéma est aussi renvoyé par la commande `project.describe_schema`.

## Règles du format

- **Version** : `schema_version`, entier. La version courante est `1`. Tout champ ajouté
  l'incrémente, avec une migration `n → n+1` sur le JSON brut, testée (INV-9). Un fichier plus
  récent que le logiciel est refusé (`schema_too_new`) ; un fichier plus ancien est migré à la
  lecture.
- **Longueurs** : toujours en **millimètres** (nombres JSON), quelles que soient les unités
  d'affichage (`display_units`) (INV-8).
- **Identifiants** : UUID v7 (ordonnés dans le temps), stables d'un enregistrement à l'autre.
- **Dates** : UTC, RFC 3339 (`2026-12-07T13:45:00Z`).
- **Pays et langue** : ISO 3166-1 alpha-2 (`FR`) et BCP 47 (`fr-FR`) ; le pays choisit le
  référentiel de règles, la langue celle des documents produits.
- **Champs inconnus** : refusés (`invalid_project`, avec le chemin du champ), sauf sous la clé
  `extensions`, réservée aux outils tiers : son contenu est conservé tel quel à l'écriture.
- **Écriture stable** : champs dans un ordre fixe, objets d'`extensions` triés par clé, JSON
  indenté de deux espaces terminé par un saut de ligne ; le même projet donne toujours les mêmes
  octets (diffs lisibles, empreintes stables).
- **Flottants** : représentation la plus courte qui se relit à l'identique.

## Exemple minimal

```json
{
  "schema_version": 1,
  "id": "019b0a1e-9f40-7000-8000-000000000001",
  "name": "Essai",
  "country": "FR",
  "language": "fr-FR",
  "display_units": {
    "length": "centimeter",
    "area": "square_meter"
  },
  "created_at": "2026-12-07T13:45:00Z",
  "modified_at": "2026-12-07T13:45:00Z",
  "levels": [
    {
      "id": "019b0a1e-9f40-7000-8000-000000000002",
      "name": "RDC",
      "elevation": 0.0,
      "height": 2700.0
    }
  ]
}
```
