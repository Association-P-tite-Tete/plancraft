# Banc d'évaluation du décalque (S13.1)

Trois maisons fictives de plain-pied, chacune à décalquer dans un projet vide, puis à comparer
au projet de référence avec `model.compare` :

| Cas | Plan | Murs | Ouvertures | Échelle |
| --- | --- | --- | --- | --- |
| `pdf-vectoriel` | PDF vectoriel A4 au 1:50, cotes en texte | 7 | 8 | connue |
| `scan` | plan imprimé puis numérisé (150 dpi, gris, rotation 1,2°, flou, bruit, JPEG) | 8 | 8 | connue |
| `croquis` | croquis coté à main levée, photographié en biais | 5 | 4 | aucune : seules les cotes font foi |

Chaque dossier contient `case.json` (consignes données à l'agent, nature du fichier, nombre de
murs et d'ouvertures attendus), le plan et `reference.plancraft`.

**Réussite (REQ-08)** : chaque mur et chaque ouverture de la référence a un homologue, et l'écart
maximal entre homologues est inférieur à 20 mm.

## Lancer le banc

```sh
cargo build --release -p plancraft-cli
python3 scripts/eval/trace_bench.py --agent scripted          # témoin sans IA, sans clé
pip install anthropic
ant auth login   # ou exporter ANTHROPIC_API_KEY
python3 scripts/eval/trace_bench.py --agent claude [--case scan] [--model claude-opus-5-5]
```

Rapport : `target/eval-trace/rapport.json` et `rapport.md`.

- **Agent `claude`** : un modèle Claude pilote PlanCraft par le serveur MCP (`plancraft-cli mcp`,
  spécification 2026-07-28) avec un sous-ensemble d'outils (fond de plan, murs, ouvertures,
  rendu, annulation) et le guide `plancraft://guides/trace-from-plan`. `model.compare` ne lui est
  pas donné : seul le banc compare.
- **Agent `scripted`** : témoin déterministe. Il cale le fond à l'échelle connue et trace un mur
  par candidat sûr de `underlay.detect_lines`, sans ouvertures : il échoue au critère par
  construction et sert à suivre ce que la détection seule apporte et à vérifier la chaîne.

## En CI

`.github/workflows/eval-trace.yml` tourne chaque nuit et à la demande (`workflow_dispatch`).
L'agent Claude ne tourne que si le secret de dépôt `ANTHROPIC_API_KEY` existe ; les rapports sont
joints à l'exécution (artefact `eval-trace`).

## Régénérer les cas

```sh
cargo build -p plancraft-cli
python3 scripts/eval/trace_cases.py   # besoin de pdftoppm (poppler) et de Pillow
```
