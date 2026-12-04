# PlanCraft

Logiciel libre de conception de maisons et de rénovation, en 2D et en 3D, pensé pour être piloté par une IA.

PlanCraft vise les entreprises de rénovation, les marchands de biens, les artisans et les particuliers :
un **mode simple** (dessiner une maison, la meubler, la visiter en 3D) et un **mode avancé**
(plans d'exécution cotés, électricité, plomberie, cuisine, charpente, métrés, mise en page A0, IFC).

Toutes les fonctions sont des **commandes** exposées de la même façon dans l'application bureau,
l'application navigateur, la ligne de commande et un **serveur MCP** : une IA peut construire un projet
à partir d'un croquis, d'une photo, d'un scan LiDAR, d'un plan PDF ou d'une simple demande, puis
dialoguer avec l'utilisateur pour l'ajuster.

> Statut : démarrage du projet. Voir [docs/prd.md](docs/prd.md), [docs/architecture.md](docs/architecture.md)
> et les tickets GitHub (épiques et stories).

## Principes

- **Clean-room** : PlanCraft est une réimplémentation indépendante. Elle s'inspire du fonctionnement
  observable des logiciels du marché, jamais de leur code, de leurs fichiers internes, de leurs textes,
  de leurs icônes ni de leurs bibliothèques d'objets. Règles détaillées : [CONTRIBUTING.md](CONTRIBUTING.md).
- **Formats ouverts** : IFC (buildingSMART), DXF/DWG via des bibliothèques libres, glTF, PDF, SVG.
- **Marché français d'abord** : unités métriques, surface habitable / SDP, NF C 15-100, DTU, cartouche français.
- **IA native** : chaque action est une commande typée, rejouable, annulable et documentée.

## Pile technique

Cœur en Rust (modèle de bâtiment, géométrie, commandes), interface bureau et navigateur (WebAssembly),
CLI `plancraft-cli`, serveur MCP `plancraft-cli mcp`. Détails : [docs/architecture.md](docs/architecture.md).

## Contribuer

Les tickets sont organisés en épiques et stories (méthode BMAD). Choisissez un ticket `ready`,
lisez [CONTRIBUTING.md](CONTRIBUTING.md) et ouvrez une pull request. Le développement avec un agent
(Claude Code, en local ou dans le cloud) est prévu : voir [CLAUDE.md](CLAUDE.md).

## Licence

Double licence, au choix : [MIT](LICENSE-MIT) ou [Apache 2.0](LICENSE-APACHE).
Les contributions sont acceptées sous ces deux licences.
