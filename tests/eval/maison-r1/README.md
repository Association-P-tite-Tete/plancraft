# Cas de référence : maison R+1 avec cave (S13.5)

Un agent reçoit les plans d'une maison existante et un cahier des charges, puis produit seul, par le
serveur MCP, le dossier de rénovation : plans cotés des trois niveaux, façades, coupes, plan de masse,
électricité et eau depuis l'arrivée du terrain, élévations de cuisine, deux planches A0 et maquette
IFC. La maison est **fictive**, dessinée par le projet (S12.9) : aucune donnée ne vient d'un bien réel.

| Fichier | Rôle |
| --- | --- |
| `plans/cave.pdf`, `rdc.pdf`, `etage.pdf` | plans existants au 1:50, cotes écrites |
| `cahier-des-charges.md` | travaux demandés |
| `scenario.md` | demandes faites à l'agent, étape par étape |
| `releve.json` | relevé de référence : cotes intérieures des pièces, modèle comparé |
| `case.json` | tolérances, limites, livrables et critères du banc |
| `scripted.json` | script de l'agent témoin |

## Lancer le banc

```
cargo build --release -p plancraft-cli
pip install ifcopenshell==0.9.0.post1 ifctester==0.9.0 xmlschema==4.3.2   # et poppler-utils
python3 scripts/eval/house_bench.py --agent scripted
ANTHROPIC_API_KEY=… python3 scripts/eval/house_bench.py --agent claude
```

Sortie dans `target/eval-maison/maison-r1/` : `rapport.html` (à lire), `livrables/`, `journal.json`.

## Ce que prouve chaque agent

- **Témoin** (`scripted`, chaque nuit) : ses coordonnées sont écrites d'avance. Il prouve que les
  commandes MCP suffisent à produire le dossier et que les mesures fonctionnent. Son écart de 0 mm
  ne dit rien de la lecture des plans par une IA.
- **Claude** (`claude`, si la clé d'API existe) : il lit les plans et le cahier des charges, sans
  voir ni le relevé ni le script. C'est lui qui démontre la promesse du MVP.

## Régénérer les plans

`python3 scripts/eval/house_plans.py` redessine `plans/` depuis la maison du corpus
(`tests/corpus/reference/maison-r1-cave.plancraft`) et les textes de `releve.json`. Le cas réel suivra
[`ANONYMISATION.md`](../ANONYMISATION.md) et passera alors en premier.
