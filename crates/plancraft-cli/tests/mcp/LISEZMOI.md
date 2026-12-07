# Requêtes de conformité MCP hors spécification

Requêtes JSON-RPC rejouées par `tests/mcp_stdio.rs` et `tests/mcp_http.rs` (S02.3/REQ-14). Les cas
négatifs (version de protocole antérieure, poignée de main historique) vivent ici, en données, pour
que le code de PlanCraft ne contienne aucune méthode ni version hors spécification 2026-07-28 : ils
servent seulement à prouver le refus.

- `version-refusee.jsonl` : `tools/list` avec une version antérieure dans `_meta` (erreur -32022).
- `poignee-de-main.jsonl` : poignée de main historique, en premier puis annonçant 2026-07-28 (refus).
