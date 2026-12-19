# Serveur MCP `plancraft-cli mcp`

Le serveur MCP permet à un assistant IA de piloter PlanCraft avec exactement les commandes de
l'interface et de la CLI : **chaque commande du registre est un outil MCP de même nom**
(`level.create`, `project.save`…), avec ses schémas d'entrée et de sortie
([`docs/commands.md`](../commands.md)). Le serveur n'a aucune logique propre ; les commandes
modifiantes sont notées dans l'historique avec l'origine `mcp`.

Il suit **uniquement la spécification MCP 2026-07-28** : sans état, sans poignée de main
`initialize` ni session. Chaque requête porte dans `_meta` la version du protocole
(`io.modelcontextprotocol/protocolVersion` = `2026-07-28`), les capacités et l'identité du client.
Une requête sans `_meta` est refusée (-32602) ; une autre version aussi (-32022, avec la liste des
versions prises en charge). `server/discover` renvoie les informations du serveur.

## Lancer le serveur

```sh
plancraft-cli mcp                          # stdio : le client lance le processus
plancraft-cli mcp --http 127.0.0.1:8765    # Streamable HTTP sur http://127.0.0.1:8765/mcp
plancraft-cli --lang en mcp                # descriptions et messages d'erreur en anglais
```

### Langue des réponses (S22.7)

Une requête choisit la langue de ses textes lisibles (descriptions d'outils, titres de ressources,
messages d'erreur, consignes) par la clé `_meta` `io.plancraft/locale` : étiquette BCP 47 dont
seule la langue compte (`en`, `fr-CA`). Sans cette clé, le serveur répond dans la langue de
l'utilisateur (`--lang`, français par défaut) ; une langue non livrée donne le français, sans
erreur. Les noms d'outils et de paramètres et les codes d'erreur restent en anglais dans toutes
les langues.

```json
{"jsonrpc": "2.0", "id": 1, "method": "tools/list",
 "params": {"_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
                      "io.modelcontextprotocol/clientCapabilities": {},
                      "io.plancraft/locale": "en"}}}
```

La ressource `plancraft://instructions` (et le champ `instructions` de `server/discover`) donne
à l'assistant la manière d'appeler les outils et lui demande de répondre dans la langue de
l'utilisateur.

Configuration type d'un client MCP en stdio (le nom des champs dépend du client) :

```json
{
  "mcpServers": {
    "plancraft": { "command": "plancraft-cli", "args": ["mcp"] }
  }
}
```

La sortie standard est réservée au protocole ; les journaux vont sur la sortie d'erreur.

## Documents

`project.new` et `project.open` renvoient un identifiant de document `doc`, à passer aux outils
suivants (`level.list {doc}`, `project.save {doc}`). Les documents restent ouverts tant que le
serveur tourne, y compris d'une requête HTTP à l'autre. La sauvegarde de récupération (S01.7) est
active : un projet modifié et non enregistré est copié dans le dossier de données de
l'application (`PLANCRAFT_DATA_DIR` pour le changer).

## Résultats et erreurs

- Succès : `structuredContent` = sortie de la commande, recopiée en texte JSON dans `content`.
- Image : `view.render` rend en plus son PNG en contenu image (`type: "image"`, `mimeType:
  "image/png"`) à la place du texte JSON ; pour comprendre un projet, commencer par
  `project.describe` avec `detail: "summary"`, puis `view.render` avec `labels: true`.
- Échec d'une commande : résultat `isError: true`, `structuredContent.error` =
  `{code, message_key, message, params, path}` (erreur structurée du registre, message traduit).
- Outil inconnu ou ressource inconnue : erreur de protocole -32602.
- Annotations : `readOnlyHint` pour les commandes de lecture, `destructiveHint` pour les
  suppressions ; `_meta` de l'outil : `plancraft/kind` (read, write, session) et
  `plancraft/errors` (codes d'erreur possibles).
- `tools/list` et `resources/list` portent `ttlMs` (1 h) et `cacheScope: public` : la liste ne
  change qu'avec le programme.

## Ressources

| URI | Contenu |
| --- | --- |
| `plancraft://commands` | catalogue : chaque commande avec nature, résumé traduit, schémas, erreurs |
| `plancraft://schema/project` | schéma JSON de `project.json` ([format](../format/README.md)) |

## Transport HTTP

- Un seul chemin, `/mcp`, en POST : en-têtes `MCP-Protocol-Version: 2026-07-28`, `Mcp-Method`
  (méthode JSON-RPC) et, pour `tools/call` et `resources/read`, `Mcp-Name` (nom de l'outil ou URI),
  identiques au corps ; réponse JSON simple.
- Aucune session : pas d'en-tête de session, pas de flux SSE (un GET d'ouverture de flux est
  refusé).
- Sécurité locale : seuls les hôtes de boucle locale (`localhost`, `127.0.0.1`, `::1`) sont
  acceptés, et toute requête portant un en-tête `Origin` (page web) est refusée (403).

## Tâches (opérations longues)

Le serveur déclare l'extension `io.modelcontextprotocol/tasks`. Un client qui la déclare aussi
dans `_meta` (`clientCapabilities.extensions`) reçoit les commandes longues (rendu HD, exports,
imports : `long_running: true` dans `command.describe`) en tâche : `tools/call` rend aussitôt
`resultType: "task"` et un `taskId`.

- `tasks/get` : état (`working`, `completed`, `failed`, `cancelled`), progression en tête de
  `statusMessage` (`40 % …`), puis le résultat de l'outil dans `result`, ou l'erreur structurée
  de la commande dans `error.data.error`.
- `tasks/cancel` : arrêt coopératif ; une commande modifiante arrêtée laisse le projet intact.
- Conservation : 15 minutes ; ensuite `tasks/get` rend l'erreur -32602.
- Sans l'extension, la même commande répond directement, comme les autres.
- Pas encore d'abonnement `subscriptions/listen` aux tâches : interroger `tasks/get` au rythme de
  `pollIntervalMs`.

En ligne de commande, `plancraft-cli run --progress` affiche la progression des commandes longues
sur la sortie d'erreur.

## Validation par l'utilisateur (MRTR)

Certaines commandes demandent l'accord de l'utilisateur avant d'agir (`confirms` dans
`command.describe` et `_meta["plancraft/confirms"]` de l'outil), par exemple la suppression d'un
mur porteur. Un client qui déclare l'élicitation (`clientCapabilities.elicitation`) reçoit alors
un résultat `resultType: "input_required"` :

- `inputRequests` : une élicitation en formulaire par point, champ `choice` à choix fermé ;
- `requestState` : état signé par le serveur (outil, arguments, point, empreinte du projet),
  valable une heure, à renvoyer tel quel ;
- `_meta["plancraft/confirm"]` : question, choix traduits, choix par défaut et `preview_png`
  (vue plan avec la proposition, en base64).

Le client relance le même `tools/call` avec `inputResponses` (`{"<point>": {"action": "accept",
"content": {"choice": "…"}}}`) et le `requestState`. La commande est rejouée depuis le début avec
la réponse ; un refus (`decline`, `cancel` ou le choix de refus) rend `confirmation_declined` sans
rien modifier. Un état altéré ou réutilisé avec d'autres arguments rend `invalid_continuation`.
Si le projet a changé entre-temps, la réponse est écartée : nouvelle demande, avec
`_meta["plancraft/notice"].code = "project_changed"`. La clé de signature est gardée dans les
données de l'application : une demande survit au redémarrage du serveur.

L'argument `confirm: "auto"` applique le choix par défaut sans demander. Un client sans
élicitation reçoit la demande en erreur d'outil `input_required` (question et choix dans
`params`) : l'IA pose la question elle-même, puis relance avec `confirm: "auto"` si
l'utilisateur accepte.

## Non pris en charge

Roots, Sampling et Logging ne sont pas déclarés. MCP Apps et l'autorisation distante arrivent
avec leurs stories (S02.8, S02.9).

## Conformité

La suite `crates/plancraft-cli/tests/mcp_stdio.rs`, `mcp_http.rs` et `mcp_tasks.rs` vérifie le comportement
attendu par la spécification 2026-07-28 (requêtes valides et invalides par méthode) ; elle tourne
dans la CI avec `cargo test --workspace`. Il n'existe pas encore de banc de conformité officiel
pour cette version (spike S00.11). Les requêtes hors spécification (ancienne version, poignée de
main) ne sont présentes qu'en données, dans `tests/mcp/`, pour prouver leur refus.
