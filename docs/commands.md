# Catalogue des commandes

<!-- Fichier généré par `plancraft-cli docs commands` : ne pas modifier à la main. -->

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

## Domaines

| Domaine | Commandes |
| --- | --- |
| Archives (`archive.*`) | [`archive.list`](#archivelist), [`archive.restore`](#archiverestore) |
| Ressources (`asset.*`) | [`asset.add`](#assetadd), [`asset.remove`](#assetremove) |
| Sauvegarde automatique (`autosave.*`) | [`autosave.configure`](#autosaveconfigure), [`autosave.tick`](#autosavetick) |
| Registre (`command.*`) | [`command.describe`](#commanddescribe), [`command.list`](#commandlist) |
| Historique (`history.*`) | [`history.begin_group`](#historybegin_group), [`history.end_group`](#historyend_group), [`history.list`](#historylist), [`history.redo`](#historyredo), [`history.replay`](#historyreplay), [`history.undo`](#historyundo) |
| Niveaux (`level.*`) | [`level.create`](#levelcreate), [`level.delete`](#leveldelete), [`level.list`](#levellist), [`level.update`](#levelupdate) |
| Projet (`project.*`) | [`project.close`](#projectclose), [`project.describe_schema`](#projectdescribe_schema), [`project.new`](#projectnew), [`project.open`](#projectopen), [`project.save`](#projectsave) |

## Archives (`archive.*`)

Voir aussi le domaine `autosave` : même stockage.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `archive.list` | read | Liste les versions précédentes du projet (archives datées) avec date et taille. |
| `archive.restore` | session | Ouvre une archive datée ou la sauvegarde de récupération comme nouveau document. |

### `archive.list`

**read** : Liste les versions précédentes du projet (archives datées) avec date et taille.

- En bref : entrée `{doc}` ; sortie `{archives: [{archive_id, at, bytes}]}` de la plus récente à la plus ancienne
- Story : S01.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document dont on liste les archives. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `archives` | tableau de ListedArchive | oui | Archives datées, de la plus récente à la plus ancienne. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/archive.list.schema.json`](commands/archive.list.schema.json)

### `archive.restore`

**session** : Ouvre une archive datée ou la sauvegarde de récupération comme nouveau document.

- En bref : entrée `{doc, archive_id}` (`recovery` pour la récupération) ; sortie `{doc, warnings}` : nouveau document ; une archive datée s'ouvre sans fichier, la récupération reprend le fichier du projet
- Story : S01.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `archive_id` | texte | oui | Archive (`archive.list`) ou `recovery` pour la sauvegarde de récupération. |
| `doc` | texte | oui | Document dont on ouvre une archive. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Nouveau document ouvert depuis l'archive. |
| `warnings` | tableau de Warning | oui |  |

Erreurs : `archive_not_found`, `command_not_found`, `doc_not_found`, `file_corrupted`, `invalid_input`, `invalid_project`, `schema_too_new`.

Schéma : [`commands/archive.restore.schema.json`](commands/archive.restore.schema.json)

## Ressources (`asset.*`)

Une ressource (image, PDF, modèle 3D) est identifiée par l'empreinte SHA-256 de son contenu :
le même contenu ajouté deux fois n'est stocké qu'une fois. Elle est écrite dans `assets/` de
l'archive tant que le projet la référence.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `asset.add` | write | Ajoute une ressource (image, PDF, modèle) au projet, stockée une seule fois. |
| `asset.remove` | write | Retire une ressource du projet. |

### `asset.add`

**write** : Ajoute une ressource (image, PDF, modèle) au projet, stockée une seule fois.

- En bref : entrée `{doc, media_type, name?}` et une source : `path`, `base64` ou `blob` (empreinte d'une ressource déjà chargée) ; types : `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml`, `application/pdf`, `model/gltf-binary` ; sortie `{asset_id}` ; inverse : `asset.remove`
- Erreurs : `doc_not_found`, `asset_too_large` (200 Mio par défaut), `unsupported_media_type`, `asset_not_found`, `file_not_found`, `io_error`
- Story : S01.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `base64` | texte ou `null` | non | Contenu encodé en base64 (RFC 4648). |
| `blob` | texte ou `null` | non | Ressource déjà chargée dans le document (son empreinte) : sert à l'annulation de `asset.remove`. |
| `doc` | texte | oui | Document visé. |
| `media_type` | texte | oui | Type de média : `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml`, `application/pdf` ou `model/gltf-binary`. |
| `name` | texte ou `null` | non | Nom d'origine, pour l'affichage. |
| `path` | texte ou `null` | non | Fichier de l'hôte à importer. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte | oui | Identifiant de la ressource : empreinte SHA-256 du contenu. |

Erreurs : `asset_too_large`, `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_input`, `io_error`, `unsupported_media_type`.

Schéma : [`commands/asset.add.schema.json`](commands/asset.add.schema.json)

### `asset.remove`

**write** : Retire une ressource du projet.

- En bref : entrée `{doc, asset_id}` ; sortie `{}` ; inverse : `asset.add` avec `blob`
- Story : S01.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte | oui | Ressource à retirer. |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `asset_in_use`, `asset_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/asset.remove.schema.json`](commands/asset.remove.schema.json)

## Sauvegarde automatique (`autosave.*`)

Rangées dans le stockage de l'application fourni par l'hôte (`Env::data_*` ; dossier de données
de l'application sur le bureau, `PLANCRAFT_DATA_DIR` pour le changer), par projet :
`projects/<project_id>/recovery.plancraft` et `projects/<project_id>/archives/<ms>.plancraft`.
Le fichier du projet n'est jamais écrit par la sauvegarde automatique.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `autosave.configure` | session | Règle la sauvegarde automatique : activation, intervalle, nombre d'archives gardées. |
| `autosave.tick` | session | Écrit la sauvegarde de récupération des projets modifiés dont l'intervalle est écoulé. |

### `autosave.configure`

**session** : Règle la sauvegarde automatique : activation, intervalle, nombre d'archives gardées.

- En bref : entrée `{enabled?, interval_s?, keep_archives?}` (1 à 86 400 s ; 0 à 1 000 archives) ; sortie `{enabled, interval_s, keep_archives}` (défaut : activée, 120 s, 10)
- Story : S01.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `enabled` | booléen ou `null` | non |  |
| `interval_s` | entier ou `null` (min 1, max 86400) | non | Intervalle en secondes (1 à 86 400). |
| `keep_archives` | entier ou `null` (min 0, max 1000) | non | Archives gardées par projet (0 à 1 000). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `enabled` | booléen | oui | Sauvegarde de récupération active (REQ-09). |
| `interval_s` | entier (min 0) | oui | Intervalle entre deux sauvegardes de récupération, en secondes (2 minutes par défaut). |
| `keep_archives` | entier (min 0) | oui | Nombre d'archives datées gardées par projet (REQ-06, 10 par défaut ; 0 : aucune). |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/autosave.configure.schema.json`](commands/autosave.configure.schema.json)

### `autosave.tick`

**session** : Écrit la sauvegarde de récupération des projets modifiés dont l'intervalle est écoulé.

- En bref : entrée `{}` ; appelée par la minuterie de l'application ; sortie `{written: [doc], warnings}` : récupération écrite pour chaque document modifié depuis au moins l'intervalle ; `autosave_failed` en avertissement, le travail continue
- Story : S01.7

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `warnings` | tableau de Warning | oui | `autosave_failed` par écriture échouée (REQ-10) ; le travail continue. |
| `written` | tableau de texte | oui | Documents dont la récupération vient d'être écrite. |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/autosave.tick.schema.json`](commands/autosave.tick.schema.json)

## Registre (`command.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `command.describe` | read | Décrit une commande : schémas d'entrée et de sortie, codes d'erreur. |
| `command.list` | read | Liste toutes les commandes du registre, triées par nom. |

### `command.describe`

**read** : Décrit une commande : schémas d'entrée et de sortie, codes d'erreur.

- En bref : entrée `{name}` ; sortie `{name, kind, summary_key, input_schema, output_schema, errors}`
- Story : S02.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `name` | texte | oui | Nom de la commande à décrire. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `errors` | tableau de texte | oui |  |
| `examples` | tableau de DescribedExample | non | Exemples d'appel (S02.5) : entrée et sortie attendue. |
| `input_schema` | valeur JSON | oui |  |
| `kind` | `read`, `write`, `session` | oui |  |
| `name` | texte | oui |  |
| `output_schema` | valeur JSON | oui |  |
| `summary_key` | texte | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/command.describe.schema.json`](commands/command.describe.schema.json)

### `command.list`

**read** : Liste toutes les commandes du registre, triées par nom.

- En bref : entrée `{}` ; sortie `{commands: [{name, kind, summary_key}]}` triées par nom
- Story : S02.1

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `commands` | tableau de ListedCommand | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/command.list.schema.json`](commands/command.list.schema.json)

## Historique (`history.*`)

Les opérations d'un groupe (`history.begin_group` … `history.end_group`) s'annulent et se
rétablissent en une fois ; un groupe ouvert dans un groupe ouvert n'en fait qu'un. Au-delà de
1 000 opérations par document (`Workspace::history_limit`), les plus anciennes sont gardées sur
disque par l'hôte et relues à l'annulation. L'historique est écrit dans l'archive
(`history.jsonl`, voir `docs/format/`).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `history.begin_group` | session | Ouvre un groupe : ses opérations s'annuleront en une seule fois. |
| `history.end_group` | session | Ferme le groupe d'opérations ouvert. |
| `history.list` | read | Liste les opérations de l'historique : date, commande, origine, état. |
| `history.redo` | session | Rétablit la dernière opération annulée (ou tout son groupe). |
| `history.replay` | session | Rejoue l'historique depuis le projet de départ dans un nouveau document. |
| `history.undo` | session | Annule la dernière opération du document (ou tout son groupe). |

### `history.begin_group`

**session** : Ouvre un groupe : ses opérations s'annuleront en une seule fois.

- En bref : entrée `{doc, label}` ; sortie `{}`
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `label` | texte | oui | Libellé du groupe, affiché dans « Annuler : … ». |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/history.begin_group.schema.json`](commands/history.begin_group.schema.json)

### `history.end_group`

**session** : Ferme le groupe d'opérations ouvert.

- En bref : entrée `{doc}` ; sortie `{}`
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `no_open_group`.

Schéma : [`commands/history.end_group.schema.json`](commands/history.end_group.schema.json)

### `history.list`

**read** : Liste les opérations de l'historique : date, commande, origine, état.

- En bref : entrée `{doc, limit?, offset?}` ; sortie `{ops: [{op_id, at, command, origin, undone, group?}], total}` de la plus ancienne à la plus récente
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `limit` | entier ou `null` (min 0) | non | Nombre maximal d'opérations renvoyées. |
| `offset` | entier ou `null` (min 0) | non | Nombre d'opérations sautées, depuis la plus ancienne. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ops` | tableau de ListedOp | oui | Opérations, de la plus ancienne à la plus récente. |
| `total` | entier (min 0) | oui | Nombre total d'opérations. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`.

Schéma : [`commands/history.list.schema.json`](commands/history.list.schema.json)

### `history.redo`

**session** : Rétablit la dernière opération annulée (ou tout son groupe).

- En bref : entrée `{doc}` ; sortie `{redone: op_id}` ; rétablit la dernière opération annulée, ou tout son groupe ; une nouvelle commande `write` après une annulation efface ce qui restait à rétablir
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `redone` | texte | oui | Opération rétablie (la plus ancienne du groupe). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `nothing_to_redo`.

Schéma : [`commands/history.redo.schema.json`](commands/history.redo.schema.json)

### `history.replay`

**session** : Rejoue l'historique depuis le projet de départ dans un nouveau document.

- En bref : entrée `{doc, until?: op_id}` ; sortie `{doc}` : nouveau document, rejoué depuis le projet de départ de l'historique jusqu'à `until` inclus (par défaut toutes les opérations appliquées)
- Erreurs : `doc_not_found`, `replay_failed` (`op_id`, `command`, `cause`), `io_error`
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document dont l'historique est rejoué. |
| `until` | texte ou `null` | non | Dernière opération à rejouer (incluse) ; par défaut toutes les opérations appliquées. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Nouveau document obtenu par le rejeu. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `replay_failed`.

Schéma : [`commands/history.replay.schema.json`](commands/history.replay.schema.json)

### `history.undo`

**session** : Annule la dernière opération du document (ou tout son groupe).

- En bref : entrée `{doc}` ; sortie `{undone: op_id}` ; annule la dernière opération appliquée, ou tout son groupe
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `undone` | texte | oui | Opération annulée (la plus récente du groupe). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `nothing_to_undo`.

Schéma : [`commands/history.undo.schema.json`](commands/history.undo.schema.json)

## Niveaux (`level.*`)

Longueurs en millimètres. Un niveau occupe la tranche `[elevation, elevation + storey_height)` ;
deux niveaux jointifs sont acceptés, deux niveaux qui se chevauchent non. Types : `cellar`,
`basement`, `ground_floor`, `storey`, `attic`. Les noms sont uniques sans tenir compte de la casse.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `level.create` | write | Ajoute un niveau (cave, sous-sol, rez-de-chaussée, étage, combles) avec ses hauteurs. |
| `level.delete` | write | Supprime un niveau et, avec force, les objets qu'il contient. |
| `level.list` | read | Liste les niveaux par altitude, avec hauteur sous plafond et état enterré. |
| `level.update` | write | Modifie un niveau ; les niveaux posés dessus suivent sa nouvelle hauteur. |

### `level.create`

**write** : Ajoute un niveau (cave, sous-sol, rez-de-chaussée, étage, combles) avec ses hauteurs.

- En bref : entrée `{doc, name, kind, elevation?, storey_height, floor_thickness, level_id?}` ; sans `elevation`, au-dessus du plus haut niveau ; sortie `{level_id, elevation}` ; inverse : `level.delete`
- Story : S01.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `elevation` | nombre ou `null` | non | Altitude du dessus du plancher en mm ; par défaut, au-dessus du plus haut niveau. |
| `floor_thickness` | nombre (min 0.0) | oui | Épaisseur du plancher en mm. |
| `kind` | `cellar`, `basement`, `ground_floor`, `storey`, `attic` | oui | Type : `cellar` (cave), `basement` (sous-sol), `ground_floor` (rez-de-chaussée), `storey` (étage), `attic` (combles). |
| `level_id` | texte ou `null` | non | Identifiant imposé (annulation d'une suppression, rejeu) ; par défaut un nouveau. |
| `name` | texte | oui | Nom, unique dans le projet (`R+1`). |
| `storey_height` | nombre (min 1.0) | oui | Hauteur d'étage en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `elevation` | nombre | oui | Altitude retenue en mm (calculée si absente de l'entrée). |
| `level_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_name_taken`, `level_overlap`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command level.create '{"floor_thickness":200,"kind":"storey","name":"Étage","storey_height":2700}'
```

Sortie de la commande :

```json
{
  "elevation": 2700.0,
  "level_id": "01a24f84-4c00-7000-8000-000000000003"
}
```

Schéma : [`commands/level.create.schema.json`](commands/level.create.schema.json)

### `level.delete`

**write** : Supprime un niveau et, avec force, les objets qu'il contient.

- En bref : entrée `{doc, level_id, force?}` ; sortie `{}` ; inverse : `level.create` avec le même identifiant
- Erreurs : `doc_not_found`, `level_not_found`, `level_not_empty` (objets sur le niveau, sauf `force`)
- Story : S01.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `force` | booléen ou `null` | non | Supprimer aussi les objets du niveau (sinon `level_not_empty`). |
| `level_id` | texte | oui | Niveau à supprimer. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_empty`, `level_not_found`.

Schéma : [`commands/level.delete.schema.json`](commands/level.delete.schema.json)

### `level.list`

**read** : Liste les niveaux par altitude, avec hauteur sous plafond et état enterré.

- En bref : entrée `{doc}` ; sortie `{levels: [{level_id, name, kind, elevation, storey_height, floor_thickness, clear_height, underground}]}` par altitude croissante ; `clear_height` = hauteur d'étage moins le plancher du niveau au-dessus
- Story : S01.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `levels` | tableau de ListedLevel | oui | Niveaux par altitude croissante (REQ-06). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command level.list '{}'
```

Sortie de la commande :

```json
{
  "levels": [
    {
      "clear_height": 2700.0,
      "elevation": 0.0,
      "floor_thickness": 200.0,
      "kind": "ground_floor",
      "level_id": "01a24f84-4c00-7000-8000-000000000002",
      "name": "RDC",
      "storey_height": 2700.0,
      "underground": false
    }
  ]
}
```

Schéma : [`commands/level.list.schema.json`](commands/level.list.schema.json)

### `level.update`

**write** : Modifie un niveau ; les niveaux posés dessus suivent sa nouvelle hauteur.

- En bref : entrée `{doc, level_id, name?, kind?, elevation?, storey_height?, floor_thickness?, propagate?}` ; avec `propagate` (défaut `true`), les niveaux posés sur celui-ci suivent son haut ; sortie `{level_id, moved: [level_id]}` ; inverse : `level.update` aux valeurs précédentes
- Story : S01.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `elevation` | nombre ou `null` | non | Altitude du dessus du plancher en mm. |
| `floor_thickness` | nombre ou `null` (min 0.0) | non | Épaisseur du plancher en mm. |
| `kind` | `cellar`, `basement`, `ground_floor`, `storey`, `attic` ou `null` | non |  |
| `level_id` | texte | oui | Niveau à modifier. |
| `name` | texte ou `null` | non |  |
| `propagate` | booléen ou `null` | non | Décaler les niveaux posés sur ce niveau quand son haut bouge (défaut `true`, REQ-07). |
| `storey_height` | nombre ou `null` (min 1.0) | non | Hauteur d'étage en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `level_id` | texte | oui |  |
| `moved` | tableau de texte | oui | Niveaux supérieurs décalés par la propagation. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_name_taken`, `level_not_found`, `level_overlap`.

Schéma : [`commands/level.update.schema.json`](commands/level.update.schema.json)

## Projet (`project.*`)

Les commandes sur un projet ouvert reçoivent son identifiant de document `doc`, renvoyé par
`project.new` (et `project.open`, S01.2).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `project.close` | session | Ferme le document et libère son identifiant. |
| `project.describe_schema` | read | Renvoie le schéma de project.json et sa version. |
| `project.new` | session | Crée un projet d'un niveau « RDC » et l'ouvre dans l'espace de travail. |
| `project.open` | session | Ouvre un fichier .plancraft et renvoie l'identifiant du document. |
| `project.save` | session | Enregistre le document dans un fichier .plancraft (écriture sûre). |

### `project.close`

**session** : Ferme le document et libère son identifiant.

- En bref : entrée `{doc}` ; sortie `{}` ; l'identifiant est ensuite refusé ; la récupération du projet est retirée
- Story : S01.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/project.close.schema.json`](commands/project.close.schema.json)

### `project.describe_schema`

**read** : Renvoie le schéma de project.json et sa version.

- En bref : entrée `{}` ; sortie `{schema_version, schema}` (schéma de `project.json`, voir `docs/format/`)
- Story : S01.1

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `schema` | valeur JSON | oui | Schéma JSON Schema 2020-12 de `project.json`. |
| `schema_version` | entier (min 0) | oui | Version courante du schéma de `project.json`. |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/project.describe_schema.schema.json`](commands/project.describe_schema.schema.json)

### `project.new`

**session** : Crée un projet d'un niveau « RDC » et l'ouvre dans l'espace de travail.

- En bref : entrée `{name, country?, language?, template_id?}` (pays ISO 3166-1, défaut `FR` ; langue BCP 47, défaut celle du pays) ; sortie `{doc, project_id}` ; projet d'un niveau `RDC` aux unités par défaut du pays
- Erreurs : `template_not_found` (aucun gabarit avant S01.6)
- Story : S01.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `country` | texte ou `null` | non | Pays, code ISO 3166-1 alpha-2 (défaut `FR`). |
| `language` | texte ou `null` | non | Langue des documents, BCP 47 (défaut : celle du pays). |
| `name` | texte | oui | Nom du projet. |
| `template_id` | texte ou `null` | non | Gabarit de départ (S01.6). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Identifiant du document ouvert, à redonner à chaque commande sur ce projet. |
| `project_id` | texte | oui | Identifiant stable du projet. |

Erreurs : `command_not_found`, `invalid_input`, `template_not_found`.

Exemple :

```sh
plancraft-cli run --command project.new '{"name":"Maison"}'
```

Sortie de la commande :

```json
{
  "doc": "doc-1",
  "project_id": "01a24f84-4c00-7000-8000-000000000001"
}
```

Schéma : [`commands/project.new.schema.json`](commands/project.new.schema.json)

### `project.open`

**session** : Ouvre un fichier .plancraft et renvoie l'identifiant du document.

- En bref : entrée `{path}` (fichier `.plancraft`) ; sortie `{doc, warnings: [{code, message_key, params}]}` ; un avertissement `asset_missing` par ressource absente ; `recovery_available` (`archive_id: "recovery"`, `at`) si une sauvegarde de récupération est plus récente que le fichier
- Story : S01.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `path` | texte | oui | Chemin du fichier `.plancraft`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Identifiant du document ouvert, à redonner à chaque commande sur ce projet. |
| `warnings` | tableau de Warning | oui | Avertissements : une entrée `asset_missing` par ressource absente (S01.2/REQ-08). |

Erreurs : `command_not_found`, `file_corrupted`, `file_not_found`, `invalid_input`, `invalid_project`, `io_error`, `schema_too_new`.

Schéma : [`commands/project.open.schema.json`](commands/project.open.schema.json)

### `project.save`

**session** : Enregistre le document dans un fichier .plancraft (écriture sûre).

- En bref : entrée `{doc, path?}` (défaut : fichier du document) ; sortie `{path, bytes, warnings}` ; écriture dans un fichier temporaire puis renommage ; la version précédente du fichier devient une archive datée (`archive_failed` en avertissement si impossible) ; la récupération du projet est retirée
- Story : S01.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document à enregistrer. |
| `path` | texte ou `null` | non | Fichier cible ; par défaut celui du document (ouvert ou déjà enregistré). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui | Taille de l'archive en octets. |
| `path` | texte | oui | Fichier écrit. |
| `warnings` | tableau de Warning | oui | Avertissements non bloquants : `archive_failed` si la version précédente n'a pas pu être gardée comme archive datée (S01.7). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `path_required`.

Schéma : [`commands/project.save.schema.json`](commands/project.save.schema.json)
