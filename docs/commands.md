# Catalogue des commandes

Toutes les fonctions de PlanCraft sont des commandes du registre (`crates/plancraft-commands`),
appelées de la même façon par l'interface, la CLI et le serveur MCP (INV-1, INV-2).

Ce fichier est tenu à la main jusqu'à S02.5, qui le générera depuis le registre et le vérifiera en
CI. Schémas complets : `command.describe {"name": "<commande>"}`.

## Conventions

- Nom : `domaine.verbe` en minuscules ASCII (`wall.create`, `room.label.update`).
- Nature : `read` (lecture seule), `write` (modifie un projet, rend son inverse pour l'annulation)
  ou `session` (agit sur l'espace de travail : créer, ouvrir, fermer, enregistrer ; hors historique).
  Une commande `write` ou `session` qui échoue laisse tout dans l'état d'avant l'appel.
- Entrée et sortie : objets JSON décrits par JSON Schema 2020-12 ; l'entrée est validée avant
  l'appel.
- Erreur : `{code, message_key, params, path}` ; `path` est un pointeur JSON (RFC 6901) vers le
  champ fautif, vide sinon ; `message_key` se traduit (français par défaut).
- Erreurs possibles pour toute commande : `command_not_found`, `invalid_input`.

## Registre (`command.*`)

| Commande | Nature | Entrée | Sortie | Erreurs | Story |
| --- | --- | --- | --- | --- | --- |
| `command.list` | read | `{}` | `{commands: [{name, kind, summary_key}]}` triées par nom | — | S02.1 |
| `command.describe` | read | `{name}` | `{name, kind, summary_key, input_schema, output_schema, errors}` | `command_not_found` | S02.1 |

## Projet (`project.*`)

Les commandes sur un projet ouvert reçoivent son identifiant de document `doc`, renvoyé par
`project.new` (et `project.open`, S01.2).

| Commande | Nature | Entrée | Sortie | Erreurs | Story |
| --- | --- | --- | --- | --- | --- |
| `project.new` | session | `{name, country?, language?, template_id?}` (pays ISO 3166-1, défaut `FR` ; langue BCP 47, défaut celle du pays) | `{doc, project_id}` ; projet d'un niveau `RDC` aux unités par défaut du pays | `template_not_found` (aucun gabarit avant S01.6) | S01.1 |
| `project.describe_schema` | read | `{}` | `{schema_version, schema}` (schéma de `project.json`, voir `docs/format/`) | — | S01.1 |
