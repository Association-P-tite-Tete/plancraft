# Format de projet PlanCraft

Un projet PlanCraft est décrit par un fichier `project.json`, enveloppé avec ses ressources dans
une archive `.plancraft` (voir plus bas) ; le contenu de `project.json` ne dépend pas de ce
conteneur.

- Schéma : [`project.schema.json`](project.schema.json), JSON Schema 2020-12, **généré depuis les
  types Rust** (`crates/plancraft-model`). Un test de la CI échoue si ce fichier diffère du schéma
  généré ; pour le régénérer : `PLANCRAFT_UPDATE_SCHEMA=1 cargo test -p plancraft-model --test format`.
- Le schéma est aussi renvoyé par la commande `project.describe_schema`.

## Règles du format

- **Version** : `schema_version`, entier. La version courante est `30`. Tout champ ajouté
  l'incrémente, avec une migration `n → n+1` sur le JSON brut, testée (INV-9). Un fichier plus
  récent que le logiciel est refusé (`schema_too_new`) ; un fichier plus ancien est migré à la
  lecture.
- **Longueurs** : toujours en **millimètres** (nombres JSON), quelles que soient les unités
  d'affichage (`display_units`) (INV-8).
- **Identifiants** : UUID v7 (ordonnés dans le temps), stables d'un enregistrement à l'autre.
- **Dates** : UTC, RFC 3339 (`2026-12-07T13:45:00Z`).
- **Pays et langue** : ISO 3166-1 alpha-2 (`FR`) et BCP 47 (`fr-FR`) ; le pays choisit le
  référentiel de règles, la langue celle des documents produits.
- **Champs inconnus** : refusés (`invalid_project`, avec le chemin du champ), sauf sous la clé
  `extensions`, réservée aux outils tiers : son contenu est conservé tel quel à l'écriture.
- **Écriture stable** : champs dans un ordre fixe, objets d'`extensions` triés par clé, JSON
  indenté de deux espaces terminé par un saut de ligne ; le même projet donne toujours les mêmes
  octets (diffs lisibles, empreintes stables).
- **Flottants** : représentation la plus courte qui se relit à l'identique.

## Niveaux

Chaque niveau a un type (`cellar` cave, `basement` sous-sol, `ground_floor` rez-de-chaussée,
`storey` étage, `attic` combles), l'altitude du dessus de son plancher (`elevation`), sa hauteur
d'étage (`storey_height`, jusqu'au dessus du plancher suivant) et l'épaisseur de son plancher
(`floor_thickness`). La hauteur sous plafond et l'état enterré se calculent, ils ne sont pas
enregistrés.

## Murs

Un niveau porte ses murs dans `walls` (absent quand il n'y en a pas), dans l'ordre de création.
Un mur n'enregistre que ses paramètres : `start` et `end` (ligne tracée, `[x, y]` en mm dans le
repère du niveau), `thickness`, `height` et `alignment` (`center` : la ligne est l'axe ; `left` :
la ligne est la face gauche, corps à droite dans le sens du tracé ; `right` : l'inverse). Les
contours et les raccords en L, T et X se calculent ; à un croisement, le mur le plus ancien reste
entier. L'épaisseur d'un mur tracé sans épaisseur vient de `preferences.wall_thickness`.

## Types de murs

`wall_types` (absent quand il n'y en a pas) liste les types de murs du projet : `id`, `name`,
`name_key` (clé de traduction des types de la bibliothèque) et `layers`, de l'extérieur vers
l'intérieur (`material_id`, `thickness`, `function` parmi `structure`, `insulation`, `finish`,
`air`, `load_bearing`). L'extérieur est à droite du sens du tracé. Un mur typé porte `walltype_id`,
son `thickness` égal à celui du type, et éventuellement `reference` (`core_exterior`,
`core_interior`, `center`) : la ligne tracée sur une face ou le milieu de la partie porteuse.

## Cloisons et doublages

Une cloison est un mur de `category` `partition` (absent : mur ordinaire) qui porte un type de
cloison. Un mur porte ses doublages dans `linings` (absent quand il n'y en a pas) : `id`, `side`
(`left` ou `right` dans le sens du tracé), `from` et `to` facultatifs (portion en mm le long de la
ligne tracée ; absents : toute la longueur), `mode` (`glued` ou `framed`), `insulation`,
`air_gap` (mode `framed`) et `board` en mm. Le contour du doublage se calcule depuis la face du mur.

## Ouvertures

Un mur porte ses ouvertures dans `openings` (absent quand il n'y en a pas) : `id`, `kind`
(`swing`, `double_swing`, `sliding_surface`, `pocket`), `offset` (mm entre le départ de la ligne
tracée et le bord du tableau), `width` et `height` (tableau), `hinge_side` (`start` par défaut, ou
`end`), `opens_to` (`left` ou `right` dans le sens du tracé) et `frame` (huisserie, 0 par défaut).
Une fenêtre (`single`, `double`, `tilt_turn`, `sliding`, `fixed`, `french_door`) porte aussi
`sill` (allège en mm depuis le plancher fini), `shutter` (`{kind: "roller", box: "inside" |
"outside", box_height}`) et `setting` (`inner`, `outer` ou `middle`). Percement, débattement,
linteau et logement de galandage se calculent.

## Pièces

Un niveau porte ses pièces dans `rooms` (absent quand il n'y en a pas) : `id`, `name`, `usage`
facultatif, `color` facultative (`#rrggbb`), `polygon` (contour calculé : anneau extérieur puis
trous) et `state` (`closed` par défaut, ou `not_closed`). `room_counter` compte les pièces créées
sur le niveau : il numérote « Pièce N » et sert de graine aux identifiants des nouvelles pièces,
pour que rétablir et rejouer redonnent les mêmes.

Une pièce peut porter un plafond `ceiling` (S04.4) : `planes`, un ou plusieurs pans
(`low_line` : ligne basse `[[x, y], [x, y]]`, `low_height` en mm, `slope_deg` de 0 à 89 ; le pan
monte à gauche de la ligne basse) et `max_height` facultative (partie plate). En chaque point, la
hauteur est celle du pan le plus bas, plafonnée par `max_height`. Sans plafond : plafond plat à la
hauteur sous plafond du niveau.

## Planchers

Le projet porte ses types de planchers dans `floor_types` (même forme que `wall_types`, couches
du **dessus vers le dessous**). Un niveau porte ses planchers dans `slabs` : `id`, `basis` (ce que
suit le contour : `{"kind": "level"}` emprise des murs, `{"kind": "room", "room_id": …}` une
pièce, `{"kind": "free"}` un contour saisi), `floortype_id` facultatif (sans type : épaisseur
`floor_thickness` du niveau), `offset` facultatif (décalage du dessus en mm, négatif pour un
décaissé) et `polygon` (anneaux remplis pair-impair, vide tant que le niveau n'a pas de murs). Le
plancher de niveau a un identifiant dérivé de celui du niveau (UUID version 8). Le dessus d'un
plancher, sol fini des pièces qu'il porte, est à `elevation + offset`.

## Historique des versions

| Version | Changement | Migration |
| --- | --- | --- |
| 1 | première version (S01.1, S01.2) | — |
| 2 | niveaux : `kind` et `floor_thickness` ajoutés, `height` renommé `storey_height` (S01.4) | type déduit de l'altitude (négative : cave, nulle : rez-de-chaussée, positive : étage), plancher 200 mm |
| 3 | `preferences` (`wall_thickness`) ; murs des niveaux (`walls`) (S03.1) | épaisseur de mur par défaut 200 mm, aucun mur |
| 4 | types de murs (`wall_types`) ; sur les murs, `walltype_id` et `reference` (S03.2) | aucune réécriture : champs facultatifs |
| 5 | cloisons (`category: "partition"`) et doublages (`linings`) sur les murs (S03.3) | aucune réécriture : champs facultatifs |
| 6 | ouvertures des murs (`openings`) (S03.4) | aucune réécriture : champ facultatif |
| 7 | fenêtres : types d'ouverture, `sill`, `shutter`, `setting` (S03.5) | aucune réécriture : champs facultatifs |
| 8 | pièces des niveaux (`rooms`, `room_counter`) (S05.1) | aucune réécriture : les pièces apparaissent à la prochaine modification des murs ou avec `room.detect` |
| 9 | types de planchers (`floor_types`) ; planchers des niveaux (`slabs`) (S04.1) | chaque niveau reçoit son plancher de niveau, contour vide : il prend l'emprise des murs à la prochaine modification des murs |
| 10 | plafond des pièces (`ceiling`) (S04.4) | aucune réécriture : champ facultatif |
| 11 | trémies des niveaux (`slab_openings` : contour, usage, garde-corps) (S04.2) | aucune réécriture : champ facultatif |
| 12 | escaliers des niveaux (`stairs` : niveau d'arrivée, forme, origine, direction, largeur, marches, giron, limon, reculement) (S04.3) | aucune réécriture : champ facultatif |
| 13 | calques (`layers` : nom, couleur, verrou, catégorie par défaut) et rangement des objets hors de leur calque par défaut (`object_layers`) (S01.5) | ajout des calques par défaut, d'identifiants dérivés du projet, nommés dans sa langue |
| 14 | fiche du projet (`info` : client, concepteur avec logo, adresse du chantier) (S01.6) | aucune réécriture : champ facultatif |
| 15 | élévations (`elevations` : façade ou intérieure, direction ou mur et côté, profondeur, échelle) (S06.3) | aucune réécriture : champ facultatif |
| 16 | cotation des vues (`dimensions` : par niveau ou élévation, options de la cotation automatique et style des cotes) (S07.1) | aucune réécriture : champ facultatif |
| 17 | cotes manuelles (`manual` : linéaires, angulaires, rayon, accroches sur objets ou points libres) et repères d'altitude (`level_marks`) de la cotation des vues (S07.2) | aucune réécriture : champs facultatifs |
| 18 | vues enregistrées (`views` : nom, vue fournie, niveau, calques visibles, phase, échelle, style, cadrage) (S06.6) | ajout des vues fournies (Plan général, Électricité, Plomberie, Démolition, Projet), d'identifiants dérivés du projet, nommées dans sa langue |
| 19 | phases des objets (`phases` : création existant ou neuf, démoli, provisoire) et phase active du projet (`info.active_phase`) (S16.2) | aucune réécriture : champs facultatifs |
| 20 | styles de phase du projet (`phase_styles` : couleur, trait et hachure des états conservé, démoli, neuf) (S16.1) | aucune réécriture : champ facultatif |
| 21 | coupes (`sections` : nom, niveau de tracé, ligne de coupe éventuellement brisée, sens de vue, profondeur, échelle) (S06.4) | aucune réécriture : champ facultatif |
| 22 | terrain du projet (`site` : parcelle, direction du nord, altitudes NGF du terrain naturel et du niveau 0, en mm) (S20.1) | aucune réécriture : champ facultatif |
| 23 | calques de fond (`underlays` : image ou page PDF importée, niveau, mise à l'échelle par deux points, rotation, opacité, verrou) (S12.1) | aucune réécriture : champ facultatif |
| 24 | lots du projet (`lots` : numéro, nom, type, couleur) et rattachement des pièces (`rooms[].lot_id`) (S05.5) | ajout de la vue fournie « Lots » aux projets qui ont les vues fournies |
| 25 | étiquettes de pièces (`room_labels` : champs affichés, police, taille, cadre, par vue plan) et position déplacée des étiquettes (`rooms[].label_point`) (S05.3) | aucune réécriture : champs facultatifs |
| 26 | profil réglementaire et date de référence du projet (`info.regulatory` : `profile` parmi `new_sale`, `new_own`, `renovation`, `rental` ; `reference_date` `AAAA-MM-JJ`, absente : jour de création) (S18.9) | aucune réécriture : champs facultatifs |
| 27 | feuilles de mise en page (`sheets` : nom, format A4 à A0 ou sur mesure, orientation, marges, fenêtres de vue avec échelle et cadrage) (S11.1) | aucune réécriture : champ facultatif |
| 28 | appareils électriques des niveaux (`electrical_devices` : type, point, hauteur de pose, quantité, rotation, accroche à une face de mur) (S08.1) | aucune réécriture : champ facultatif |
| 29 | liaisons de commande (`electrical_links` : commande et point commandé, au niveau du projet) (S08.2) | aucune réécriture : champ facultatif |
| 30 | cartouche des feuilles (`sheets[].titleblock` : modèle et champs libres) et tableau des indices (`sheets[].revisions`) (S11.2) | aucune réécriture : champs facultatifs |

## Exemple minimal

```json
{
  "schema_version": 30,
  "id": "019b0a1e-9f40-7000-8000-000000000001",
  "name": "Essai",
  "country": "FR",
  "language": "fr-FR",
  "display_units": {
    "length": "centimeter",
    "area": "square_meter"
  },
  "preferences": {
    "wall_thickness": 200.0
  },
  "created_at": "2026-12-07T13:45:00Z",
  "modified_at": "2026-12-07T13:45:00Z",
  "levels": [
    {
      "id": "019b0a1e-9f40-7000-8000-000000000002",
      "name": "RDC",
      "kind": "ground_floor",
      "elevation": 0.0,
      "storey_height": 2700.0,
      "floor_thickness": 200.0,
      "walls": [
        {
          "id": "019b0a1e-9f40-7000-8000-000000000003",
          "start": [0.0, 0.0],
          "end": [5000.0, 0.0],
          "thickness": 200.0,
          "height": 2700.0,
          "alignment": "center"
        }
      ],
      "slabs": [
        {
          "id": "c2e9fd2f-e6d0-85c8-9735-2cc79c9e4c7d",
          "basis": {"kind": "level"},
          "polygon": []
        }
      ]
    }
  ]
}
```

## Archive `.plancraft`

Un fichier `.plancraft` est une archive ZIP ordinaire (renommée en `.zip`, elle s'ouvre avec
n'importe quel outil d'archive) :

| Entrée | Contenu |
| --- | --- |
| `project.json` | le projet, décrit ci-dessus (compressé) |
| `manifest.json` | `format_version` (version du conteneur, `1`), `application`, `saved_at`, et pour chaque autre fichier `path`, `sha256`, `size` |
| `assets/<sha256>.<ext>` | une ressource par empreinte SHA-256 de son contenu, référencée par la table `assets` de `project.json` ; images et PDF stockés sans recompression |
| `history-base.json` | projet de départ de l'historique, même format que `project.json` (point de départ de `history.replay`) |
| `history.jsonl` | historique : une opération JSON par ligne, de la plus ancienne à la plus récente : `op_id`, `at`, `command`, `input`, `inverse` (`{command, input}`), `origin` (`ui`, `cli`, `mcp`), `group?` (`{id, label}`), `undone` ; les opérations annulées (à rétablir) sont en fin de fichier |
| `history/blobs/<sha256>` | ressources citées par l'historique que le projet ne référence plus (retirées, ajout annulé), pour que le rejeu reste possible |

- À l'ouverture, chaque empreinte du manifeste est contrôlée : une différence refuse le fichier
  (`file_corrupted`). Une ressource référencée mais absente n'empêche pas l'ouverture : elle est
  signalée (`asset_missing`).
- Les chemins absolus, avec `..`, `\` ou `:` sont refusés.
- L'enregistrement écrit un fichier temporaire puis le renomme sur la cible : une coupure
  pendant l'écriture laisse l'ancien fichier intact.
- Un fichier sans `history-base.json` s'ouvre avec un historique vide qui part du projet lu.
- Seules les ressources encore référencées (par le projet ou l'historique) sont écrites ; l'archive est identique à l'octet
  pour un même projet et une même date d'enregistrement.
