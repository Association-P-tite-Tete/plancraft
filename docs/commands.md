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
| `project.open` | session | `{path}` (fichier `.plancraft`) | `{doc, warnings: [{code, message_key, params}]}` ; un avertissement `asset_missing` par ressource absente | `file_not_found`, `file_corrupted`, `schema_too_new`, `invalid_project`, `io_error` | S01.2 |
| `project.save` | session | `{doc, path?}` (défaut : fichier du document) | `{path, bytes}` ; écriture dans un fichier temporaire puis renommage | `doc_not_found`, `path_required`, `io_error` | S01.2 |
| `project.close` | session | `{doc}` | `{}` ; l'identifiant est ensuite refusé | `doc_not_found` | S01.2 |

## Ressources (`asset.*`)

Une ressource (image, PDF, modèle 3D) est identifiée par l'empreinte SHA-256 de son contenu :
le même contenu ajouté deux fois n'est stocké qu'une fois. Elle est écrite dans `assets/` de
l'archive tant que le projet la référence.

| Commande | Nature | Entrée | Sortie | Erreurs | Story |
| --- | --- | --- | --- | --- | --- |
| `asset.add` | write | `{doc, media_type, name?}` et une source : `path`, `base64` ou `blob` (empreinte d'une ressource déjà chargée) ; types : `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml`, `application/pdf`, `model/gltf-binary` | `{asset_id}` ; inverse : `asset.remove` | `doc_not_found`, `asset_too_large` (200 Mio par défaut), `unsupported_media_type`, `asset_not_found`, `file_not_found`, `io_error` | S01.2 |
| `asset.remove` | write | `{doc, asset_id}` | `{}` ; inverse : `asset.add` avec `blob` | `doc_not_found`, `asset_not_found`, `asset_in_use` | S01.2 |
