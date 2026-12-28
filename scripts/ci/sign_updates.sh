#!/usr/bin/env bash
# Signe les paquets de mise à jour de l'application (S25.8/REQ-08), dans un job qui ne construit rien.
#   sign_updates.sh [--trial] <étiquette> <dossier des paquets> <dossier des signatures>
# Clé : TAURI_SIGNING_PRIVATE_KEY et TAURI_SIGNING_PRIVATE_KEY_PASSWORD. Sans clé : avertissement,
# aucune signature. --trial : clé fabriquée ici, sa partie publique dans <signatures>/essai.pub.
set -euo pipefail
trial=false
if [ "$1" = --trial ]; then trial=true; shift; fi
tag="$1" dist="$2" sigs="$3"
tauri="$(cd "$(dirname "$0")/../.." && pwd)/apps/desktop/ui/node_modules/.bin/tauri"
mkdir -p "$sigs"

if $trial; then
  dir=$(mktemp -d)
  trap 'rm -rf "$dir"' EXIT
  export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="essai"
  "$tauri" signer generate --ci -p "$TAURI_SIGNING_PRIVATE_KEY_PASSWORD" -w "$dir/essai.key" >/dev/null
  TAURI_SIGNING_PRIVATE_KEY=$(cat "$dir/essai.key")
  cp "$dir/essai.key.pub" "$sigs/essai.pub"
elif [ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  echo "::warning title=Mises à jour non signées::le secret TAURI_SIGNING_PRIVATE_KEY manque dans l'environnement mises-a-jour. Cette version ne sera pas annoncée aux applications installées."
  exit 0
elif [ -z "${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}" ]; then
  echo "::error::le secret TAURI_SIGNING_PRIVATE_KEY_PASSWORD manque : la clé doit avoir un mot de passe (SECURITY.md)"
  exit 1
fi
# Un retour à la ligne collé avec le secret ferait refuser la clé.
TAURI_SIGNING_PRIVATE_KEY=$(printf '%s' "$TAURI_SIGNING_PRIVATE_KEY" | tr -d '[:space:]')
export TAURI_SIGNING_PRIVATE_KEY

shopt -s nullglob
packages=("$dist"/*.AppImage "$dist"/*-setup.exe "$dist"/*.msi "$dist"/*_universal.app.tar.gz)
if [ ${#packages[@]} -ne 4 ]; then
  echo "::error::quatre paquets attendus dans $dist, ${#packages[@]} trouvé(s)"
  exit 1
fi
for f in "${packages[@]}"; do
  # La version signée avec le paquet empêche d'annoncer un ancien paquet sous un numéro plus récent.
  "$tauri" signer sign --app-version "${tag#v}" "$f" >/dev/null
  mv "$f.sig" "$sigs/"
done
ls "$sigs"
