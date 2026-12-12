# Ligne de commande `plancraft-cli`

La CLI exécute les commandes du registre ([`docs/commands.md`](../commands.md)) et des scripts de
commandes, sans interface. Elle n'a aucune logique propre : elle appelle le registre, comme
l'interface et le serveur MCP, avec l'origine `cli` notée dans l'historique.

## Utilisation

```sh
plancraft-cli run --command command.list '{}'
plancraft-cli run --project maison.plancraft --command level.list
plancraft-cli run --project maison.plancraft --save --command level.create \
  '{"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}'
plancraft-cli run script.json
echo '{}' | plancraft-cli run --command command.list -
plancraft-cli commands
plancraft-cli describe level.create
plancraft-cli --format text run --command level.list '{"doc": "doc-1"}'
```

- `--project F` ouvre le projet avant l'exécution ; son document est ajouté aux entrées qui ont
  un champ `doc` et ne le donnent pas.
- `--save` enregistre le projet seulement si toutes les étapes ont réussi ; sinon le fichier
  reste tel quel.
- `-` à la place de l'entrée ou du script lit l'entrée standard.
- `--format text` affiche un texte traduit ; `--lang en` choisit la langue des messages.

## Catalogue des commandes

```sh
plancraft-cli docs commands           # régénère docs/commands.md et docs/commands/*.schema.json
plancraft-cli docs commands --check   # vérifie sans écrire (CI) : code 1 et différences sinon
```

Le catalogue assemble le registre (résumés, champs, erreurs, exemples) et les textes tenus à la
main de `docs/commands-notes.md`. `--check` exécute aussi les exemples déclarés par les commandes
et échoue si une sortie a changé. `--dir` choisit un autre dossier que `docs`.

## Sortie

Un seul document JSON sur la sortie standard (les avertissements vont sur la sortie d'erreur) :

```json
{"ok": false, "results": [{"id": "a", "command": "level.create", "output": {}}],
 "error": {"step": 1, "id": "b", "code": "level_name_taken", "message_key": "error-level-name-taken",
           "message": "Un niveau s'appelle déjà « RDC ».", "params": {"name": "RDC"}, "path": "/name"}}
```

| Code de sortie | Famille |
| --- | --- |
| 0 | succès |
| 2 | entrée invalide (`invalid_input`, JSON ou script mal formé, référence inconnue) |
| 3 | commande ou objet introuvable (`*_not_found`) |
| 4 | erreur métier (règle refusée, ex. `level_overlap`) |
| 5 | erreur de fichier (`file_not_found`, `file_corrupted`, `io_error`, `schema_too_new`…) |

## Scripts

Schéma : [`docs/format/script.schema.json`](../format/script.schema.json) (JSON Schema 2020-12,
généré depuis le code ; régénérer avec
`PLANCRAFT_UPDATE_SCHEMA=1 cargo test -p plancraft-cli --test cli`). Exemple :
[`docs/format/exemples/maison.script.json`](../format/exemples/maison.script.json).

```json
{"version": 1, "steps": [
  {"id": "p", "command": "project.new", "input": {"name": "Maison"}},
  {"id": "n1", "command": "level.create", "input": {"doc": "$ref:p.doc", "name": "R+1",
   "kind": "storey", "storey_height": 2700, "floor_thickness": 200}},
  {"command": "level.update", "input": {"doc": "$ref:p.doc", "level_id": "$ref:n1.level_id", "name": "Étage"}}
]}
```

Une chaîne `$ref:<étape>.<chemin>` est remplacée par la valeur de sortie de l'étape nommée ; le
chemin descend dans les objets par nom et dans les listes par numéro (`$ref:m1.wall_ids.0`). Le
script s'arrête à la première erreur.

La sauvegarde automatique est désactivée pendant une exécution en ligne de commande.

Une commande qui demande une validation (suppression d'un mur porteur, par exemple) pose sa
question sur la sortie d'erreur et lit la réponse sur l'entrée standard : numéro, identifiant ou
libellé du choix, ligne vide pour le choix par défaut (marqué `*`). Sans réponse (fin de
l'entrée), l'étape échoue avec `input_required`. Dans un script non interactif, passer
`--confirm auto` pour appliquer les choix par défaut.
