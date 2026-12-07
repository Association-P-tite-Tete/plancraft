<!-- Textes tenus à la main du catalogue des commandes (S02.5). `plancraft-cli docs commands`
     les assemble avec le registre pour écrire docs/commands.md. Format : « # En-tête » (début du
     catalogue), « # Domaine <préfixe> : <titre> » (introduction d'un domaine), « ## <commande> »
     (remarques sur une commande). -->

# En-tête

Toutes les fonctions de PlanCraft sont des commandes du registre (`crates/plancraft-commands`),
appelées de la même façon par l'interface, la CLI et le serveur MCP (INV-1, INV-2).
En ligne de commande : [`docs/guides/cli.md`](guides/cli.md). Par un assistant IA (MCP) : [`docs/guides/mcp.md`](guides/mcp.md).

Ce fichier est **généré** depuis le registre par `plancraft-cli docs commands` (S02.5) et vérifié
en CI : ne pas le modifier à la main. Les textes d'introduction et les remarques viennent de
[`docs/commands-notes.md`](commands-notes.md) ; résumés, champs, sorties, erreurs et exemples
viennent du registre. Schéma JSON de chaque commande : [`docs/commands/`](commands/).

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
- Exemples : exécutés en CI sur un espace de travail neuf, avec une horloge et un aléa fixes ;
  une entrée qui vise `doc-1` trouve ouvert un projet neuf « Maison » (`maison.plancraft` dans
  l'appel CLI). Les identifiants affichés sont donc fixes, ceux d'un vrai appel diffèrent.

# Domaine command : Registre

## command.list

- En bref : entrée `{}` ; sortie `{commands: [{name, kind, summary_key}]}` triées par nom
- Story : S02.1

## command.describe

- En bref : entrée `{name}` ; sortie `{name, kind, summary_key, input_schema, output_schema, errors}`
- Story : S02.1

# Domaine project : Projet

Les commandes sur un projet ouvert reçoivent son identifiant de document `doc`, renvoyé par
`project.new` (et `project.open`, S01.2).

## project.new

- En bref : entrée `{name, country?, language?, template_id?}` (pays ISO 3166-1, défaut `FR` ; langue BCP 47, défaut celle du pays) ; sortie `{doc, project_id}` ; projet d'un niveau `RDC` aux unités par défaut du pays
- Erreurs : `template_not_found` (aucun gabarit avant S01.6)
- Story : S01.1

## project.describe_schema

- En bref : entrée `{}` ; sortie `{schema_version, schema}` (schéma de `project.json`, voir `docs/format/`)
- Story : S01.1

## project.open

- En bref : entrée `{path}` (fichier `.plancraft`) ; sortie `{doc, warnings: [{code, message_key, params}]}` ; un avertissement `asset_missing` par ressource absente ; `recovery_available` (`archive_id: "recovery"`, `at`) si une sauvegarde de récupération est plus récente que le fichier
- Story : S01.2

## project.save

- En bref : entrée `{doc, path?}` (défaut : fichier du document) ; sortie `{path, bytes, warnings}` ; écriture dans un fichier temporaire puis renommage ; la version précédente du fichier devient une archive datée (`archive_failed` en avertissement si impossible) ; la récupération du projet est retirée
- Story : S01.2

## project.close

- En bref : entrée `{doc}` ; sortie `{}` ; l'identifiant est ensuite refusé ; la récupération du projet est retirée
- Story : S01.2

# Domaine history : Historique

Les opérations d'un groupe (`history.begin_group` … `history.end_group`) s'annulent et se
rétablissent en une fois ; un groupe ouvert dans un groupe ouvert n'en fait qu'un. Au-delà de
1 000 opérations par document (`Workspace::history_limit`), les plus anciennes sont gardées sur
disque par l'hôte et relues à l'annulation. L'historique est écrit dans l'archive
(`history.jsonl`, voir `docs/format/`).

## history.undo

- En bref : entrée `{doc}` ; sortie `{undone: op_id}` ; annule la dernière opération appliquée, ou tout son groupe
- Story : S01.3

## history.redo

- En bref : entrée `{doc}` ; sortie `{redone: op_id}` ; rétablit la dernière opération annulée, ou tout son groupe ; une nouvelle commande `write` après une annulation efface ce qui restait à rétablir
- Story : S01.3

## history.list

- En bref : entrée `{doc, limit?, offset?}` ; sortie `{ops: [{op_id, at, command, origin, undone, group?}], total}` de la plus ancienne à la plus récente
- Story : S01.3

## history.replay

- En bref : entrée `{doc, until?: op_id}` ; sortie `{doc}` : nouveau document, rejoué depuis le projet de départ de l'historique jusqu'à `until` inclus (par défaut toutes les opérations appliquées)
- Erreurs : `doc_not_found`, `replay_failed` (`op_id`, `command`, `cause`), `io_error`
- Story : S01.3

## history.begin_group

- En bref : entrée `{doc, label}` ; sortie `{}`
- Story : S01.3

## history.end_group

- En bref : entrée `{doc}` ; sortie `{}`
- Story : S01.3

# Domaine autosave : Sauvegarde automatique

Rangées dans le stockage de l'application fourni par l'hôte (`Env::data_*` ; dossier de données
de l'application sur le bureau, `PLANCRAFT_DATA_DIR` pour le changer), par projet :
`projects/<project_id>/recovery.plancraft` et `projects/<project_id>/archives/<ms>.plancraft`.
Le fichier du projet n'est jamais écrit par la sauvegarde automatique.

## autosave.configure

- En bref : entrée `{enabled?, interval_s?, keep_archives?}` (1 à 86 400 s ; 0 à 1 000 archives) ; sortie `{enabled, interval_s, keep_archives}` (défaut : activée, 120 s, 10)
- Story : S01.7

## autosave.tick

- En bref : entrée `{}` ; appelée par la minuterie de l'application ; sortie `{written: [doc], warnings}` : récupération écrite pour chaque document modifié depuis au moins l'intervalle ; `autosave_failed` en avertissement, le travail continue
- Story : S01.7

# Domaine archive : Archives

Voir aussi le domaine `autosave` : même stockage.

## archive.list

- En bref : entrée `{doc}` ; sortie `{archives: [{archive_id, at, bytes}]}` de la plus récente à la plus ancienne
- Story : S01.7

## archive.restore

- En bref : entrée `{doc, archive_id}` (`recovery` pour la récupération) ; sortie `{doc, warnings}` : nouveau document ; une archive datée s'ouvre sans fichier, la récupération reprend le fichier du projet
- Story : S01.7

# Domaine level : Niveaux

Longueurs en millimètres. Un niveau occupe la tranche `[elevation, elevation + storey_height)` ;
deux niveaux jointifs sont acceptés, deux niveaux qui se chevauchent non. Types : `cellar`,
`basement`, `ground_floor`, `storey`, `attic`. Les noms sont uniques sans tenir compte de la casse.

## level.create

- En bref : entrée `{doc, name, kind, elevation?, storey_height, floor_thickness, level_id?}` ; sans `elevation`, au-dessus du plus haut niveau ; sortie `{level_id, elevation}` ; inverse : `level.delete`
- Story : S01.4

## level.update

- En bref : entrée `{doc, level_id, name?, kind?, elevation?, storey_height?, floor_thickness?, propagate?}` ; avec `propagate` (défaut `true`), les niveaux posés sur celui-ci suivent son haut ; sortie `{level_id, moved: [level_id]}` ; inverse : `level.update` aux valeurs précédentes
- Story : S01.4

## level.delete

- En bref : entrée `{doc, level_id, force?}` ; sortie `{}` ; inverse : `level.create` avec le même identifiant
- Erreurs : `doc_not_found`, `level_not_found`, `level_not_empty` (objets sur le niveau, sauf `force`)
- Story : S01.4

## level.list

- En bref : entrée `{doc}` ; sortie `{levels: [{level_id, name, kind, elevation, storey_height, floor_thickness, clear_height, underground}]}` par altitude croissante ; `clear_height` = hauteur d'étage moins le plancher du niveau au-dessus
- Story : S01.4

# Domaine asset : Ressources

Une ressource (image, PDF, modèle 3D) est identifiée par l'empreinte SHA-256 de son contenu :
le même contenu ajouté deux fois n'est stocké qu'une fois. Elle est écrite dans `assets/` de
l'archive tant que le projet la référence.

## asset.add

- En bref : entrée `{doc, media_type, name?}` et une source : `path`, `base64` ou `blob` (empreinte d'une ressource déjà chargée) ; types : `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml`, `application/pdf`, `model/gltf-binary` ; sortie `{asset_id}` ; inverse : `asset.remove`
- Erreurs : `doc_not_found`, `asset_too_large` (200 Mio par défaut), `unsupported_media_type`, `asset_not_found`, `file_not_found`, `io_error`
- Story : S01.2

## asset.remove

- En bref : entrée `{doc, asset_id}` ; sortie `{}` ; inverse : `asset.add` avec `blob`
- Story : S01.2
