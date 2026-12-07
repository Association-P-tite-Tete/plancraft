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
