# Banc d'évaluation du pilotage IA (S13.7)

Dix parcours métier joués de bout en bout par le serveur MCP (`plancraft-cli mcp`, spécification
2026-07-28, sans `initialize` ni session), de la consigne au document :

| Scénario | Consigne | Critères (commandes de lecture) |
| --- | --- | --- |
| `plain-pied-90` | maison de plain-pied de 90 m² ± 3 m², 3 chambres | `surface.report`, `room.list` |
| `cloison` | cloison 72/48 et porte de 83 cm dans le séjour | `wall.list`, `opening.list`, `room.list` |
| `cuisine-en-l` | cuisine en L de 3,0 × 2,4 m, évier sous la fenêtre | `kitchen.list`, `kitchen.check` |
| `prises` | prises de chaque pièce, tableau et circuit selon le référentiel | `elec.list`, `elec.panel.list`, `elec.circuit.list`, `rules.check` |
| `cotation` | cotes extérieures complètes du niveau | `dimension.list` |
| `feuille-a3` | feuille A3 au 1:50 avec cartouche, PDF lisible | `sheet.list`, `export.pdf` (texte extrait) |
| `renovation` | démolir une cloison existante, ouverture de 1,20 m | `phase.list`, `opening.list`, `room.list` |
| `etage` | étage de 2,50 m sous plafond, escalier conforme | `level.list`, `stair.list`, `stair.check` |
| `metre` | peinture des murs, métré exporté en tableur | `takeoff.compute`, `takeoff.export` |
| `salle-de-bain` | douche, vasque, WC, évacuations, ventilation | `plumb.fixture.list`, `plumb.pipe.list`, `plumb.check`, `ventilation.check` (repli : `elec.list`) |

Chaque dossier contient :

- `scenario.json` : consigne, projet de départ, outils de lecture donnés à l'agent et critères,
  validé par [`scenario.schema.json`](scenario.schema.json) ;
- `scripted.json` : le script de l'agent témoin.

## Projet de départ

Le banc crée un projet vide (`project.new`) puis joue les étapes `start.setup` (murs, ouvertures,
vues…) directement, hors agent. Le départ est ainsi toujours au format courant, sans fichier
binaire à régénérer à chaque version du format.

## Critères

Un critère appelle une commande de lecture du registre (`read`), choisit une valeur dans sa sortie
(`select`, chemin pointé ; `*` aplatit une liste), filtre une liste (`where`), l'agrège (`agg` :
`count`, `distinct:champ`, `sum:champ`, `min:champ`, `max:champ`) et la compare (`op`, `value`).
`foreach` appelle la commande pour chaque élément d'une autre lecture (par exemple `stair.check`
pour chaque escalier de `stair.list`). Aucune expression libre : le schéma refuse tout autre champ
(REQ-02). Une commande pas encore publiée par le serveur (absente de `tools/list`) bascule sur la
mesure `fallback`.

Note d'un scénario : part des critères atteints, de 0 à 100 (REQ-07). Un critère dont la commande
échoue n'est pas atteint.

## Agents

- **`scripted`** : témoin déterministe, sans clé ni réseau ; il doit noter les dix scénarios à
  100 et vérifie la chaîne. Ses étapes : `propose` (proposition créée puis appliquée), `tool`
  (lecture), `find_room` (pièce sous un point) ; `${uuid:nom}` fixe à l'avance l'identifiant d'un
  objet pour que les étapes suivantes d'une même proposition s'y réfèrent ; `when` / `unless`
  jouent une étape seulement si le serveur publie (ou non) une commande.
- **`claude`** : un modèle Claude (`claude-opus-5-5` par défaut) reçoit la consigne, les outils de
  base (`command.list`, `command.describe`, `project.describe`, `level.list`, `view.render`,
  `proposal.*`) et les lectures du scénario.

Les deux passent par la même porte : un appel direct à une commande modifiante est refusé
(`proposal_required`), toute modification passe par `proposal.create` puis `proposal.apply`
(REQ-06). Un scénario s'arrête à 60 appels d'outils ou 15 minutes et garde la note des critères
atteints (REQ-10).

## Lancer le banc

```sh
cargo build --release -p plancraft-cli
python3 scripts/eval/scenario_bench.py --agent scripted
python3 -m pytest scripts/eval/tests        # tests du banc (pip install jsonschema pytest)
pip install anthropic
python3 scripts/eval/scenario_bench.py --agent claude [--scenario cloison] [--model claude-opus-5-5]
python3 scripts/eval/scenario_bench.py --agent claude --previous ancien/rapport.json
```

Rapport : `target/eval-scenarios/rapport.json` et `rapport.md`. Avec `--previous`, une note qui
baisse de plus de 20 points est signalée en tête du rapport (« Régression », REQ-09). Le scénario
`feuille-a3` lit le texte du PDF avec `pdftotext` (paquet `poppler-utils`).

## En CI

`.github/workflows/eval-scenarios.yml` tourne chaque nuit et à la demande (`workflow_dispatch`,
modèle et scénario au choix). Il compare chaque rapport à celui de la dernière nuit réussie et
publie l'artefact `eval-scenarios` (`scripted/` et `claude/`, chacun avec `rapport.json` et
`rapport.md`). L'agent Claude ne tourne que si le secret `ANTHROPIC_API_KEY` existe ; sa note ne
fait jamais échouer le job. Sur les PR, seuls les tests du banc sans serveur tournent (contrôles
PR).
