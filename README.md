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
CLI `plancraft-cli` ([guide](docs/guides/cli.md)), serveur MCP `plancraft-cli mcp` ([guide](docs/guides/mcp.md)). Détails : [docs/architecture.md](docs/architecture.md).

## Contribuer

Les tickets sont organisés en épiques et stories (méthode BMAD). Choisissez un ticket `ready`,
lisez [CONTRIBUTING.md](CONTRIBUTING.md) et ouvrez une pull request. Le développement avec un agent
(Claude Code, en local ou dans le cloud) est prévu : voir [CLAUDE.md](CLAUDE.md).

## Soutenir le projet

PlanCraft est porté bénévolement par une association loi 1901, qui ne peut pas financer seule les
normes officielles, les serveurs et les services d'IA dont le projet a besoin. Les dons passent par
HelloAsso (0 % de commission pour l'association) :
**[soutenir PlanCraft sur HelloAsso](https://www.helloasso.com/associations/p-tite-tete/collectes/plancraft-un-logiciel-libre-pour-dessiner-et-renover-sa-maison)**.
L'association ne délivre pas de reçu fiscal : les dons n'ouvrent pas droit à réduction d'impôt.

| Palier | Ce que nous achetons | Coût | Cumul |
|---|---|---:|---:|
| 1. Les fondations | Certificat de signature de code Windows | 110 € | |
| | Compte développeur Apple (signature macOS), 1 an | 99 € | |
| | NF P01-012 (garde-corps, édition de novembre 2024, S18.6) | 141 € | |
| | Télémètre laser Bluetooth Leica DISTO D1 (import des mesures, S14.20) | 138 € | |
| | Serveur VPS : site, démo en ligne et tests, mois 1 à 6 (offre minimale, 21,49 €/mois) | 129 € | **617 €** |
| 2. Les murs | NF C 15-100, édition 2024, parties 1 (exigences générales) et 10 (bâtiments d'habitation), PDF 1 utilisateur (contrôles électriques, S08.4, S18.5) | 759 € | |
| | Crédits d'IA pour l'assistant (démo en ligne et tests), 1 an | 600 € | |
| | Serveur VPS, mois 7 à 12 (1re année complète) | 129 € | **2 105 €** |
| 3. Le toit | 6 NF DTU : 20.1 maçonnerie, 31.2 ossature bois, 36.5 menuiseries extérieures, 25.41 plaques de plâtre, 40.21 tuiles, 60.11 plomberie | 1 211 € | |
| | Normes Suisse (SIA 500, SIA 358, SIA 416, NIBT 2025) et Québec (Code électrique CSA C22.10 ; le code du bâtiment du Québec est gratuit) (E23) | 1 004 € | |
| | Serveur, 2e année, sur le VPS idéal (35,99 €/mois) | 432 € | |
| | Compte développeur Apple et crédits d'IA, 2e année | 699 € | **5 451 €** |

Montants TTC. Les paliers sont cumulatifs : chaque palier inclut le précédent. De nouveaux paliers
s'ajouteront au fur et à mesure de l'avancement du projet.

Les premiers contrôles électriques s'appuient sur l'édition 2002 de la NF C 15-100 (titre 10, rendu
obligatoire par l'arrêté du 3 août 2016), consultable gratuitement sur le site de l'AFNOR ; l'édition 2024,
appliquée par la profession depuis septembre 2025, est payante. Les normes achetées servent à vérifier nos
règles, toujours reformulées avec nos mots : aucun extrait de norme payante n'est publié dans le dépôt.
Prix publics relevés en décembre 2026 ; chaque achat sera listé ici avec sa facture. Site officiel à
venir : plancraft.ptitetete.org.

## Licence

Double licence, au choix : [MIT](LICENSE-MIT) ou [Apache 2.0](LICENSE-APACHE).
Les contributions sont acceptées sous ces deux licences.
