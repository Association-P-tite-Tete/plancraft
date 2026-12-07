# Catalogue des commandes

Toutes les fonctions de PlanCraft sont des commandes du registre (`crates/plancraft-commands`),
appelées de la même façon par l'interface, la CLI et le serveur MCP (INV-1, INV-2).
En ligne de commande : [`docs/guides/cli.md`](guides/cli.md). Par un assistant IA (MCP) : [`docs/guides/mcp.md`](guides/mcp.md).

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
- Historique : chaque commande `write` réussie est enregistrée dans l'historique du document
  visé par son champ `doc`, avec son origine (`ui`, `cli`, `mcp`). Une commande qui génère des
  identifiants les ajoute à l'entrée enregistrée pour que le rejeu les réutilise.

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
| `project.open` | session | `{path}` (fichier `.plancraft`) | `{doc, warnings: [{code, message_key, params}]}` ; un avertissement `asset_missing` par ressource absente ; `recovery_available` (`archive_id: "recovery"`, `at`) si une sauvegarde de récupération est plus récente que le fichier | `file_not_found`, `file_corrupted`, `schema_too_new`, `invalid_project`, `io_error` | S01.2 |
| `project.save` | session | `{doc, path?}` (défaut : fichier du document) | `{path, bytes, warnings}` ; écriture dans un fichier temporaire puis renommage ; la version précédente du fichier devient une archive datée (`archive_failed` en avertissement si impossible) ; la récupération du projet est retirée | `doc_not_found`, `path_required`, `io_error` | S01.2 |
| `project.close` | session | `{doc}` | `{}` ; l'identifiant est ensuite refusé ; la récupération du projet est retirée | `doc_not_found` | S01.2 |

## Historique (`history.*`)

Les opérations d'un groupe (`history.begin_group` … `history.end_group`) s'annulent et se
rétablissent en une fois ; un groupe ouvert dans un groupe ouvert n'en fait qu'un. Au-delà de
1 000 opérations par document (`Workspace::history_limit`), les plus anciennes sont gardées sur
disque par l'hôte et relues à l'annulation. L'historique est écrit dans l'archive
(`history.jsonl`, voir `docs/format/`).

| Commande | Nature | Entrée | Sortie | Erreurs | Story |
| --- | --- | --- | --- | --- | --- |
| `history.undo` | session | `{doc}` | `{undone: op_id}` ; annule la dernière opération appliquée, ou tout son groupe | `doc_not_found`, `nothing_to_undo`, `io_error` | S01.3 |
| `history.redo` | session | `{doc}` | `{redone: op_id}` ; rétablit la dernière opération annulée, ou tout son groupe ; une nouvelle commande `write` après une annulation efface ce qui restait à rétablir | `doc_not_found`, `nothing_to_redo` | S01.3 |
| `history.list` | read | `{doc, limit?, offset?}` | `{ops: [{op_id, at, command, origin, undone, group?}], total}` de la plus ancienne à la plus récente | `doc_not_found`, `io_error` | S01.3 |
| `history.replay` | session | `{doc, until?: op_id}` | `{doc}` : nouveau document, rejoué depuis le projet de départ de l'historique jusqu'à `until` inclus (par défaut toutes les opérations appliquées) | `doc_not_found`, `replay_failed` (`op_id`, `command`, `cause`), `io_error` | S01.3 |
| `history.begin_group` | session | `{doc, label}` | `{}` | `doc_not_found` | S01.3 |
| `history.end_group` | session | `{doc}` | `{}` | `doc_not_found`, `no_open_group` | S01.3 |

## Sauvegarde automatique et archives (`autosave.*`, `archive.*`)

Rangées dans le stockage de l'application fourni par l'hôte (`Env::data_*` ; dossier de données
de l'application sur le bureau, `PLANCRAFT_DATA_DIR` pour le changer), par projet :
`projects/<project_id>/recovery.plancraft` et `projects/<project_id>/archives/<ms>.plancraft`.
Le fichier du projet n'est jamais écrit par la sauvegarde automatique.

| Commande | Nature | Entrée | Sortie | Erreurs | Story |
| --- | --- | --- | --- | --- | --- |
| `autosave.configure` | session | `{enabled?, interval_s?, keep_archives?}` (1 à 86 400 s ; 0 à 1 000 archives) | `{enabled, interval_s, keep_archives}` (défaut : activée, 120 s, 10) | — | S01.7 |
| `autosave.tick` | session | `{}` ; appelée par la minuterie de l'application | `{written: [doc], warnings}` : récupération écrite pour chaque document modifié depuis au moins l'intervalle ; `autosave_failed` en avertissement, le travail continue | — | S01.7 |
| `archive.list` | read | `{doc}` | `{archives: [{archive_id, at, bytes}]}` de la plus récente à la plus ancienne | `doc_not_found` | S01.7 |
| `archive.restore` | session | `{doc, archive_id}` (`recovery` pour la récupération) | `{doc, warnings}` : nouveau document ; une archive datée s'ouvre sans fichier, la récupération reprend le fichier du projet | `doc_not_found`, `archive_not_found`, `file_corrupted`, `schema_too_new`, `invalid_project` | S01.7 |

## Niveaux (`level.*`)

Longueurs en millimètres. Un niveau occupe la tranche `[elevation, elevation + storey_height)` ;
deux niveaux jointifs sont acceptés, deux niveaux qui se chevauchent non. Types : `cellar`,
`basement`, `ground_floor`, `storey`, `attic`. Les noms sont uniques sans tenir compte de la casse.

| Commande | Nature | Entrée | Sortie | Erreurs | Story |
| --- | --- | --- | --- | --- | --- |
| `level.create` | write | `{doc, name, kind, elevation?, storey_height, floor_thickness, level_id?}` ; sans `elevation`, au-dessus du plus haut niveau | `{level_id, elevation}` ; inverse : `level.delete` | `doc_not_found`, `level_overlap`, `level_name_taken` | S01.4 |
| `level.update` | write | `{doc, level_id, name?, kind?, elevation?, storey_height?, floor_thickness?, propagate?}` ; avec `propagate` (défaut `true`), les niveaux posés sur celui-ci suivent son haut | `{level_id, moved: [level_id]}` ; inverse : `level.update` aux valeurs précédentes | `doc_not_found`, `level_not_found`, `level_overlap`, `level_name_taken` | S01.4 |
| `level.delete` | write | `{doc, level_id, force?}` | `{}` ; inverse : `level.create` avec le même identifiant | `doc_not_found`, `level_not_found`, `level_not_empty` (objets sur le niveau, sauf `force`) | S01.4 |
| `level.list` | read | `{doc}` | `{levels: [{level_id, name, kind, elevation, storey_height, floor_thickness, clear_height, underground}]}` par altitude croissante ; `clear_height` = hauteur d'étage moins le plancher du niveau au-dessus | `doc_not_found` | S01.4 |

## Ressources (`asset.*`)

Une ressource (image, PDF, modèle 3D) est identifiée par l'empreinte SHA-256 de son contenu :
le même contenu ajouté deux fois n'est stocké qu'une fois. Elle est écrite dans `assets/` de
l'archive tant que le projet la référence.

| Commande | Nature | Entrée | Sortie | Erreurs | Story |
| --- | --- | --- | --- | --- | --- |
| `asset.add` | write | `{doc, media_type, name?}` et une source : `path`, `base64` ou `blob` (empreinte d'une ressource déjà chargée) ; types : `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml`, `application/pdf`, `model/gltf-binary` | `{asset_id}` ; inverse : `asset.remove` | `doc_not_found`, `asset_too_large` (200 Mio par défaut), `unsupported_media_type`, `asset_not_found`, `file_not_found`, `io_error` | S01.2 |
| `asset.remove` | write | `{doc, asset_id}` | `{}` ; inverse : `asset.add` avec `blob` | `doc_not_found`, `asset_not_found`, `asset_in_use` | S01.2 |
