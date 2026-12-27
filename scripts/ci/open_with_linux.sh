#!/usr/bin/env bash
# Double-clic sur un projet (Linux, S25.9/REQ-01, REQ-02) : le .deb installé, le fichier .plancraft
# doit avoir son propre type (et non celui d'une archive ZIP) et PlanCraft pour application ;
# `gio open` (l'équivalent du double-clic) doit alors ouvrir le projet.
#
# Usage : PLANCRAFT_CLI=<plancraft-cli> open_with_linux.sh <paquet.deb> [dossier de sortie]
set -euo pipefail
cli="${PLANCRAFT_CLI:?chemin de plancraft-cli}"
deb="$(realpath "${1:?chemin du .deb}")"
out="${2:-sortie-desktop}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$(mktemp -d)"
sudo apt-get install -y -q shared-mime-info desktop-file-utils libglib2.0-bin "$deb" >/dev/null
xvfb=""
trap '[ -z "$xvfb" ] || kill "$xvfb" 2>/dev/null; rm -rf "$work"' EXIT

cat > "$work/creer.json" <<JSON
{"version": 1, "steps": [
  {"id": "p", "command": "project.new", "input": {"name": "Double-clic"}},
  {"command": "project.save", "input": {"doc": "\$ref:p.doc", "path": "$work/projet.plancraft"}}
]}
JSON
"$cli" run "$work/creer.json" >/dev/null

bad=0
fail() { echo "::error::$1"; bad=1; }
type="$(gio info -a standard::content-type "$work/projet.plancraft" | sed -n 's/.*standard::content-type: //p')"
echo "type : $type"
[ "$type" = application/x-plancraft ] || fail "type du fichier .plancraft : $type"
gio mime "$type" | tee "$work/apps.txt"
grep -q "PlanCraft.desktop" "$work/apps.txt" || fail "PlanCraft n'est pas associé à $type"

r="$out/double-clic-linux.json"; rm -f "$r"*
export DISPLAY=:98 GDK_BACKEND=x11
Xvfb "$DISPLAY" -screen 0 1400x900x24 >/dev/null 2>&1 &
xvfb=$!
sleep 1
PLANCRAFT_SMOKE="$r" PLANCRAFT_DATA_DIR="$work/donnees" gio open "$work/projet.plancraft" || true
for _ in $(seq 1 180); do [ -s "$r" ] && break; sleep 0.5; done
if [ -s "$r" ]; then
  name="$(python3 -c 'import json,sys; print((json.load(open(sys.argv[1])).get("status") or {}).get("project"))' "$r")"
  [ "$name" = "Double-clic" ] || fail "double-clic : projet affiché « $name »"
else
  fail "le double-clic n'ouvre pas PlanCraft"
fi
[ "$bad" = 0 ] && echo "double-clic : projet ouvert"
exit "$bad"
