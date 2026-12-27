#!/usr/bin/env bash
# Essai du .dmg (macOS) : image montée, signature de l'application contrôlée, puis démarrage réel
# depuis le paquet, donc avec sa signature et son « hardened runtime » (lancer le programme hors du
# paquet ne prouve rien de tout cela). Ne couvre ni la quarantaine d'un fichier téléchargé ni le
# message de macOS à la première ouverture.
#
# Usage : PLANCRAFT_CLI=<plancraft-cli> smoke_dmg.sh <image.dmg> [dossier de sortie]
set -euo pipefail
dmg="${1:?chemin du .dmg}"
out="${2:-sortie-desktop}"
here="$(cd "$(dirname "$0")" && pwd)"
mnt="$(mktemp -d)"
hdiutil attach "$dmg" -nobrowse -readonly -mountpoint "$mnt" >/dev/null
trap 'hdiutil detach "$mnt" -force >/dev/null || true' EXIT
codesign --verify --deep --strict --verbose=2 "$mnt/PlanCraft.app"
codesign --display --verbose=2 "$mnt/PlanCraft.app"
PLANCRAFT_APP="$mnt/PlanCraft.app/Contents/MacOS/plancraft" "$here/../../apps/desktop/tests/smoke.sh" "$out"
