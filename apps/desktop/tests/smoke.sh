#!/usr/bin/env bash
# Essai de démarrage réel de l'application de bureau (S14.1/REQ-02, REQ-03, REQ-09) : un projet
# de quatre murs est créé par la CLI, l'application l'ouvre (argument, comme un double-clic),
# écrit son rapport après la première image puis quitte. Sous Linux, lancé dans Xvfb.
#
# Sous Linux avec xdotool, un scénario pilote ensuite la souris et le clavier comme
# l'utilisateur (REQ-04 à REQ-07) : outil Mur dans la barre d'outils, deux clics dans la vue,
# Entrée, porte inversée par F puis posée, outil Sélection et clic sur le mur ; le rapport doit montrer `wall.create` et
# `selection.set` dans le journal, et l'inspecteur du mur. Avant cela, deux pas de visite dans la 3D. Suppr et une lettre d'outil tapés ensuite
# dans la fenêtre Préférences ne doivent rien changer au plan.
#
# Usage : PLANCRAFT_CLI=<plancraft-cli> PLANCRAFT_APP=<plancraft> smoke.sh [dossier de sortie]
set -euo pipefail
cli="${PLANCRAFT_CLI:?chemin de plancraft-cli}"
app="${PLANCRAFT_APP:?chemin de l application}"
out="${1:-sortie}"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export PLANCRAFT_DATA_DIR="$work/donnees"
project="$work/maison.plancraft"
cat > "$work/creer.json" <<JSON
{"version": 1, "steps": [
  {"id": "p", "command": "project.new", "input": {"name": "Maison d'essai"}},
  {"id": "l", "command": "level.list", "input": {"doc": "\$ref:p.doc"}},
  {"command": "wall.create", "input": {"doc": "\$ref:p.doc", "level_id": "\$ref:l.levels.0.level_id",
    "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true}},
  {"command": "project.save", "input": {"doc": "\$ref:p.doc", "path": "$project"}}
]}
JSON
"$cli" run "$work/creer.json" > "$work/creer.log"
report="$out/smoke.json"
rm -f "$report" "$report.ready" "$report.go"
export PLANCRAFT_SMOKE="$report"
xvfb=""
if [ "$(uname)" = "Linux" ]; then
  export GDK_BACKEND=x11
  export DISPLAY=:97
  Xvfb "$DISPLAY" -screen 0 1400x900x24 >/dev/null 2>&1 &
  xvfb=$!
  sleep 1
fi
scenario=""
prefs_missing=""
if [ -n "$xvfb" ] && command -v xdotool >/dev/null; then
  scenario=1
  # Délai laissé aux panneaux après la première image avant le scénario.
  export PLANCRAFT_SMOKE_WAIT_MS=3000
  export PLANCRAFT_SMOKE_SCENARIO=1
fi
"$app" "$project" &
pid=$!
if [ -n "$scenario" ]; then
  # Première image (le démarrage à froid en CI peut prendre une demi-minute), puis panneaux.
  for _ in $(seq 1 240); do
    [ -e "$report.ready" ] && break
    sleep 0.5
  done
  # Au tout premier lancement, les panneaux s'affichent plusieurs secondes après la vue : un clic
  # trop tôt dans la palette est perdu et le scénario sélectionne au lieu de dessiner.
  sleep 8
  # Fenêtre en 0,0 (Xvfb sans gestionnaire de fenêtres) ; coordonnées de la disposition par
  # défaut 1280 × 800 : barre de menus, barre d'outils, rail des métiers (220 px) à gauche, vue
  # plan entre le rail et le panneau latéral.
  # Visite de la 3D (S24.24/REQ-05) : un pas aussitôt après le bouton Visiter, un autre après un
  # clic dans la vue, puis retour au plan.
  xdotool mousemove 355 105 click 1; sleep 6             # onglet 3D
  xdotool mousemove 616 146 click 1; sleep 3             # Visiter
  xdotool key Up; sleep 1
  xdotool mousemove 560 420 click 1; sleep 1
  xdotool key Up; sleep 1
  import -window root "$out/visite.png" 2>/dev/null || true
  xdotool mousemove 292 105 click 1; sleep 1             # onglet Plan
  xdotool mousemove 145 138 click 1; sleep 0.5           # outil Mur, premier de la palette Structure
  xdotool mousemove 400 420 click 1; sleep 0.3         # premier point
  xdotool mousemove 800 420 click 1; sleep 0.3         # second point
  xdotool key Return; sleep 0.5                         # fin du tracé : wall.create
  # Porte (S03.4) : F aussitôt après le clic sur l'outil, sans clic préalable dans la vue.
  xdotool mousemove 43 202 click 1; sleep 1              # métier Ouvertures
  xdotool mousemove 145 138 click 1; sleep 1             # outil Porte
  xdotool mousemove 590 420; sleep 0.3
  xdotool mousemove 600 420; sleep 0.5                   # aperçu sur le nouveau mur
  xdotool key f; sleep 0.5
  import -window root "$out/porte.png" 2>/dev/null || true
  xdotool click 1; sleep 0.5
  xdotool mousemove 287 744 click 1; sleep 0.5           # outil Sélection
  xdotool mousemove 480 420 click 1; sleep 1           # clic sur le nouveau mur
  # Fenêtre Préférences (S25.2) : ce qu'on y tape reste chez elle. Le mur reste choisi : ni la
  # lettre d'un outil ni Suppr ne doivent atteindre le plan.
  xdotool key ctrl+comma
  # Affichée, et pas seulement créée : X refuse le focus à une fenêtre encore cachée.
  prefs=""
  for _ in $(seq 1 60); do
    prefs="$(xdotool search --onlyvisible --name '^Préférences$|^Preferences$' 2>/dev/null | tail -1 || true)"
    [ -n "$prefs" ] && xdotool windowfocus "$prefs" 2>/dev/null && break
    prefs=""
    sleep 0.5
  done
  if [ -z "$prefs" ]; then
    echo "::error::fenêtre Préférences introuvable après Ctrl+virgule"
    prefs_missing=1
  else
    # Le temps que la page de la fenêtre se charge, puis de nouveau le focus.
    sleep 4
    xdotool windowmove "$prefs" 700 40 windowraise "$prefs" windowfocus "$prefs"; sleep 1
    xdotool key Delete; sleep 0.5
    xdotool key m; sleep 1
  fi
  import -window root "$out/preferences.png" 2>/dev/null || true
  touch "$report.go"
fi
for _ in $(seq 1 240); do
  [ -s "$report" ] && break
  sleep 0.5
done
if [ -s "$report" ] && [ -n "$xvfb" ] && command -v import >/dev/null; then
  import -window root "$out/smoke.png" || true
fi
if [ -s "$report" ] && [ "$(uname)" = "Darwin" ]; then
  screencapture -x "$out/smoke.png" || true
fi
if ! [ -s "$report" ]; then
  kill "$pid" 2>/dev/null || true
  [ -n "$xvfb" ] && kill "$xvfb" 2>/dev/null
  echo "aucun rapport après 120 s" >&2
  exit 1
fi
wait "$pid" || true
[ -n "$xvfb" ] && kill "$xvfb" 2>/dev/null || true
python3 "$here/check_smoke.py" "$report"
[ -z "$prefs_missing" ]
