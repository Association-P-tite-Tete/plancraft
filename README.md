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

## Soutenir le projet

PlanCraft est porté bénévolement par une association loi 1901, qui ne peut pas financer seule
les dépenses ci-dessous. Les dons passent par HelloAsso (0 % de commission pour l'association) :
**[faire un don](https://www.helloasso.com/associations/A-RENSEIGNER)**.

| Besoin | Pourquoi | Coût estimé |
|---|---|---|
| Normes NF C 15-100 (série 2024) | Coder les contrôles électriques à partir du texte en vigueur (stories S08.4, S18.5) | 289,20 € HT / an (abonnement AFNOR, offre de lancement) |
| NF P01-012 (garde-corps) et DTU utiles | Vérifier escaliers, garde-corps et règles de mise en œuvre (S18.6) | à chiffrer |
| Signature du programme Windows | Installer PlanCraft sans alerte de sécurité | environ 110 € / an |
| Adhésion développeur Apple | Signer et notariser l'application macOS | 99 € / an (exonération demandée) |

Objectif de la première année : environ **500 €**. Les normes achetées servent à vérifier nos règles,
qui sont toujours reformulées avec nos mots : aucun extrait de norme payante n'est publié dans le dépôt.
Les montants sont des prix publics relevés en décembre 2026 et seront mis à jour.

## Licence

Double licence, au choix : [MIT](LICENSE-MIT) ou [Apache 2.0](LICENSE-APACHE).
Les contributions sont acceptées sous ces deux licences.
