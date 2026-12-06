# Spike S00.11 — Serveur MCP 2026-07-28 avec rmcp

Ticket #212 · Story `docs/stories/S00.11.md` · Code jetable : `spikes/mcp-rmcp/` (hors workspace).

## Décision

**rmcp confirmé** (`rmcp` 3.12.1, Apache-2.0). Il sert la spécification 2026-07-28 sans état,
`server/discover` compris, à condition de poser les réglages ci-dessous. Aucun repli nécessaire.

## Ce qui a été construit

- Serveur `ServeurSpike` : un outil `echo` (entrée `{texte}`, sortie `{texte, longueur}`), schémas
  JSON générés par `schemars` et publiés dans `tools/list` (`inputSchema` et `outputSchema`).
- Transport stdio (par défaut) et Streamable HTTP sans état (`--features http`, `--http <adresse>`).
- Tests `tests/stdio.rs` : le binaire est lancé et reçoit des requêtes JSON-RPC rejouées depuis
  `tests/fixtures/*.jsonl`. Les cas négatifs (ancienne version, poignée de main historique) sont
  des données de test, jamais du code : le contrôle MCP des PR reste strict sur le code.
- Job CI `.github/workflows/spike-mcp-rmcp.yml` : fmt, clippy, tests.

## Résultats par critère

| Critère | Résultat |
| --- | --- |
| REQ-01 `server/discover` | Réponse `supportedVersions: ["2026-07-28"]`, capacités `tools`, `serverInfo` dans `_meta`. Testé. |
| REQ-02 outil `echo` | Listé avec schémas d'entrée et de sortie ; l'appel renvoie `structuredContent` (`"Pièce 12 m²"`, 11 caractères). Testé. |
| REQ-03 version fixée | `supported_protocol_versions()` ne renvoie que 2026-07-28. Une requête annonçant une autre version reçoit l'erreur `-32022 Unsupported protocol version` avec `supported: ["2026-07-28"]`. Une requête sans `_meta` reçoit `-32602`. Testé. |
| REQ-04 sans état | La poignée de main historique est refusée (`-32022`), qu'elle arrive en premier ou en cours de route ; les requêtes suivantes restent servies. En HTTP : aucun en-tête de session, `GET` refusé (405), requête sans en-tête de version refusée (400). Testé (stdio) et vérifié à la main (HTTP). |
| REQ-05 banc officiel | **Absent pour 2026-07-28 à ce jour.** La dernière version publiée de `@modelcontextprotocol/conformance` (0.1.16, octobre 2026) ne vise que la révision précédente. La branche principale du dépôt du banc annonce `--spec-version 2026-07-28` mais n'est pas publiée ; elle n'a pas été exécutée ici (code non publié). Le banc ne teste que des serveurs HTTP (`--url`), d'où le transport HTTP du spike. À brancher en CI dès sa publication. |
| REQ-06 décision | Ce document. |

## Réglages obligatoires (écarts à combler dans S02.x)

1. **Fixer la version** : surcharger `ServerHandler::supported_protocol_versions` pour ne renvoyer
   que `ProtocolVersion::V_2026_07_28`. Par défaut rmcp accepte toutes les versions connues et
   répond encore à la poignée de main historique. Avec la liste réduite, rmcp n'a plus de version à
   négocier et refuse d'office.
2. **HTTP sans état** : les valeurs par défaut de `StreamableHttpServerConfig` gardent le mode à
   sessions (`legacy_session_mode: true`) et tolèrent l'absence d'en-tête de version. Poser :
   `with_legacy_session_mode(false)`, `with_stateless_protocol_metadata_required(true)`,
   `with_json_response(true)`.
3. **Fonctionnalités Cargo** : n'activer que `server`, `macros`, `transport-io` (et
   `transport-streamable-http-server` pour le HTTP). Ne jamais activer `client-side-sse` ni
   `elicitation` côté produit.
4. **Test de conformité maison** (INV-5) : garder les deux tests du spike comme base du test de
   conformité du produit (S02.x), et y ajouter le banc officiel dès qu'il publie 2026-07-28.

## Points notés pour la suite

- rmcp 3.12 contient déjà les briques des extensions retenues par l'ADR (Tasks : `task_manager`,
  MRTR : `model/mrtr.rs`), à évaluer dans les stories qui les utilisent.
- Taille du binaire release du spike (stdio, Linux x86_64) : 4,8 Mo.
- `ProtocolVersion::LATEST` vaut 2026-07-28 dans rmcp 3.12.1 : l'alerte de l'ADR (version par
  défaut ancienne) ne s'applique plus à cette version, mais on fixe quand même la version.

## Reproduire

```sh
cd spikes/mcp-rmcp
cargo test                                  # REQ-01 à REQ-04
cargo run --features http -- --http 127.0.0.1:3000   # serveur HTTP sans état sur /mcp
```

## Sources publiques

- Spécification MCP 2026-07-28 : https://modelcontextprotocol.io/specification/2026-07-28
- rmcp 3.12.1 : https://crates.io/crates/rmcp, https://github.com/modelcontextprotocol/rust-sdk
- Banc de conformité : https://github.com/modelcontextprotocol/conformance,
  https://www.npmjs.com/package/@modelcontextprotocol/conformance
