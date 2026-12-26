#!/usr/bin/env bash
# Double-clic sur un projet (macOS, S25.9/REQ-01 à REQ-03) : l'application est copiée du .dmg dans
# Applications, comme le fait l'utilisateur, puis `open <fichier.plancraft>` (l'équivalent du
# double-clic : macOS choisit l'application) doit ouvrir le projet, application fermée puis déjà
# ouverte. Ne pas nommer l'application à `open` : l'essai ne prouverait plus rien.
#
# Usage : PLANCRAFT_CLI=<plancraft-cli> open_with_macos.sh <image.dmg> [dossier de sortie]
set -euo pipefail
cli="${PLANCRAFT_CLI:?chemin de plancraft-cli}"
dmg="${1:?chemin du .dmg}"
out="${2:-sortie-desktop}"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$(mktemp -d)"
mnt="$(mktemp -d)"
app=/Applications/PlanCraft.app
[ ! -e "$app" ] || { echo "::error::$app existe déjà"; exit 1; }
hdiutil attach "$dmg" -nobrowse -readonly -mountpoint "$mnt" >/dev/null
ditto "$mnt/PlanCraft.app" "$app"
hdiutil detach "$mnt" -force >/dev/null
trap 'pkill -x plancraft || true; rm -rf "$app" "$work"' EXIT

bad=0
fail() { echo "::error::$1"; bad=1; }

for n in 1 2; do
  cat > "$work/creer.json" <<JSON
{"version": 1, "steps": [
  {"id": "p", "command": "project.new", "input": {"name": "Double-clic $n"}},
  {"command": "project.save", "input": {"doc": "\$ref:p.doc", "path": "$work/projet-$n.plancraft"}}
]}
JSON
  "$cli" run "$work/creer.json" >/dev/null
done

# Enregistrement par macOS après la copie : quelques secondes. Une autre copie de l'application (celle
# que Tauri laisse dans target/, l'image montée) porte le même identifiant : macOS pourrait la choisir
# et l'essai échouerait avec un paquet bon. On la désenregistre, sans l'effacer.
lsregister=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
for n in $(seq 1 15); do
  # Copie faite sans le Finder : certaines versions de macOS ne la remarquent pas d'elles-mêmes.
  if [ "$n" = 5 ]; then
    echo "enregistrement demandé à macOS"
    "$lsregister" -f "$app"
  fi
  swift "$here/type_info.swift" "$work/projet-1.plancraft" "$out/icone-plancraft.png" > "$work/type.txt"
  others="$(sed -n 's/^proposees=//p' "$work/type.txt" | tr ',' '\n' | grep '/PlanCraft\.app$' | grep -vx "$app" || true)"
  if [ -n "$others" ]; then
    while IFS= read -r other; do
      echo "autre copie désenregistrée : $other"
      "$lsregister" -u "$other" || true
    done <<< "$others"
  elif grep -q "^defaut=$app\$" "$work/type.txt"; then
    break
  fi
  sleep 2
done
cat "$work/type.txt"
grep -q "^type=org.ptitetete.plancraft.project\$" "$work/type.txt" || fail "type du fichier .plancraft inconnu de macOS"
grep -q "^defaut=$app\$" "$work/type.txt" || fail "PlanCraft n'est pas l'application par défaut des .plancraft"

wait_for() { for _ in $(seq 1 240); do [ -s "$1" ] && return 0; sleep 0.5; done; return 1; }
project() { python3 -c 'import json,sys; print((json.load(open(sys.argv[1])).get("status") or {}).get("project"))' "$1"; }

# 1. Application fermée.
r="$out/double-clic-ferme.json"; rm -f "$r"*
if open --env PLANCRAFT_SMOKE="$r" --env PLANCRAFT_DATA_DIR="$work/d1" "$work/projet-1.plancraft" && wait_for "$r"; then
  [ "$(project "$r")" = "Double-clic 1" ] || fail "application fermée : projet affiché « $(project "$r") »"
else
  fail "application fermée : le double-clic n'ouvre pas PlanCraft"
fi
for _ in $(seq 1 40); do pgrep -x plancraft >/dev/null || break; sleep 0.5; done

# 2. Application déjà ouverte, sans projet : le fichier va dans la même fenêtre.
r="$out/double-clic-ouvert.json"; rm -f "$r"*
open --env PLANCRAFT_SMOKE="$r" --env PLANCRAFT_SMOKE_SCENARIO=1 --env PLANCRAFT_DATA_DIR="$work/d2" -a "$app"
if wait_for "$r.ready"; then
  sleep 3
  open "$work/projet-2.plancraft" || true
  sleep 5
  [ "$(pgrep -x plancraft | wc -l | tr -d ' ')" = 1 ] || fail "application ouverte : plusieurs PlanCraft lancés"
  touch "$r.go"
  if wait_for "$r"; then
    [ "$(project "$r")" = "Double-clic 2" ] || fail "application ouverte : projet affiché « $(project "$r") »"
  else
    fail "application ouverte : aucun rapport"
  fi
else
  fail "PlanCraft ne démarre pas depuis Applications"
fi
[ "$bad" = 0 ] && echo "double-clic : projet ouvert, application fermée puis déjà ouverte"
exit "$bad"
