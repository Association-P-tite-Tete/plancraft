#!/usr/bin/env bash
# Essai scripté Linux (REQ-02, REQ-04, REQ-05) : Xvfb + xdotool, mesures dans sortie/mesures.json.
set -euo pipefail
binaire=${1:-target/release/spike-tauri-wgpu}
export DISPLAY=${DISPLAY:-:99}
if ! xdpyinfo >/dev/null 2>&1; then
  # Sorties redirigées : sinon Xvfb garde le tube ouvert et `essai-linux.sh | tee` ne finit jamais.
  Xvfb "$DISPLAY" -screen 0 1600x1000x24 >/dev/null 2>&1 &
  xvfb=$!
  trap 'kill "$xvfb" 2>/dev/null || true' EXIT
  sleep 2
fi
rm -rf sortie && mkdir -p sortie
SPIKE_AUTO=12 timeout 90 "$binaire" > sortie/journal.txt 2>&1 &
pid=$!
# Attendre que la fenêtre soit visible (les machines de CI sont lentes), puis laisser le rendu démarrer.
if ! timeout 40 xdotool search --sync --onlyvisible --name "spike Tauri" >/dev/null; then
  echo "fenêtre jamais visible"; xwininfo -root -tree | head -30
fi
sleep 2
xwininfo -root -tree | grep -i "spike\|plancraft" | head -5 || true
import -window root sortie/capture-avant.png
# Orbite (glisser), zoom (molette), touche R dans la vue ; puis un clic dans le panneau.
xdotool mousemove 300 300 mousedown 1 mousemove 330 310 mousemove 360 320 mousemove 400 350 mouseup 1
xdotool click 4 click 5 key r
sleep 1
import -window root sortie/capture-apres.png
xdotool mousemove 1100 300 click 1
wait "$pid"
cat sortie/mesures.json; echo
python3 - <<'PY'
import json
m = json.load(open("sortie/mesures.json"))
assert m["erreurs_surface"] == 0, "erreurs de surface"
assert m["reconfigurations"] >= 5, "la vue n'a pas suivi les redimensionnements"
assert m["souris"] >= 2 and m["molette"] >= 2 and m["clavier"] >= 1, "saisie non reçue par la vue"
print("Essai Linux : OK")
PY
