#!/bin/bash
# Préparation d'une session Claude Code cloud (ou d'un poste Linux / macOS) pour PlanCraft (S00.2).
#
# À coller dans : environnement cloud > Setup script (ou lancer `bash scripts/cloud-setup.sh`).
# - installe la version de Rust de rust-toolchain.toml avec rustfmt, clippy et la cible wasm32 ;
# - rend disponible Python 3 avec PyYAML (scripts/backlog.py, scripts/checks/) ;
# - idempotent : relancé sur une session prête, il ne réinstalle rien ;
# - une étape qui échoue affiche un avertissement et le script continue : il sort toujours avec 0.
# Doit finir en moins de 5 minutes sur une session neuve. rustup est préinstallé dans le cloud.

set -u
debut=$(date +%s)
avert() { echo "cloud-setup : AVERTISSEMENT : $*" >&2; }
info() { echo "cloud-setup : $*"; }

# 1. Dossier du dépôt : celui du script s'il est dans le dépôt, sinon le dossier courant,
#    sinon un clone sous /workspace ou $HOME (script collé dans les réglages de l'environnement).
trouver_depot() {
  local d
  for d in "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." 2>/dev/null && pwd)" "$PWD" \
           /workspace/plancraft "$HOME/plancraft" /workspace/* "$HOME"/*; do
    if [ -f "$d/rust-toolchain.toml" ] && grep -q 'name = "plancraft' "$d"/crates/*/Cargo.toml 2>/dev/null; then
      echo "$d"; return 0
    fi
  done
  return 1
}
DEPOT=$(trouver_depot) || DEPOT=""

# 2. rustup (préinstallé dans le cloud ; installé seulement s'il manque)
if ! command -v rustup >/dev/null 2>&1; then
  [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
fi
if ! command -v rustup >/dev/null 2>&1; then
  info "installation de rustup"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none \
    && . "$HOME/.cargo/env" || avert "installation de rustup impossible"
fi

# 3. Toolchain fixée par rust-toolchain.toml (canal, composants, cibles)
if command -v rustup >/dev/null 2>&1; then
  if [ -n "$DEPOT" ]; then
    canal=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$DEPOT/rust-toolchain.toml")
    info "toolchain $canal (rust-toolchain.toml de $DEPOT)"
    # Lancé depuis le dépôt, rustup lit le fichier : version, rustfmt, clippy et wasm32 en une fois.
    # Déjà installée, la commande ne télécharge rien.
    (cd "$DEPOT" && rustup toolchain install) \
      || rustup toolchain install "$canal" --profile minimal -c rustfmt -c clippy -t wasm32-unknown-unknown \
      || avert "installation de la toolchain $canal impossible"
    # Toolchain par défaut aussi hors du dépôt (spikes/, autres dossiers)
    rustup default "$canal" >/dev/null 2>&1 || avert "rustup default $canal impossible"
  else
    avert "dépôt plancraft introuvable : installation de stable avec rustfmt, clippy et wasm32"
    rustup toolchain install stable --profile minimal -c rustfmt -c clippy -t wasm32-unknown-unknown \
      || avert "installation de stable impossible"
  fi
else
  avert "rustup absent : Rust non installé"
fi

# 4. Python 3 et PyYAML
if command -v python3 >/dev/null 2>&1; then
  if python3 -c "import yaml" 2>/dev/null; then
    info "PyYAML déjà présent"
  else
    info "installation de PyYAML"
    python3 -m pip install --quiet --user pyyaml 2>/dev/null \
      || python3 -m pip install --quiet --break-system-packages pyyaml 2>/dev/null \
      || { command -v apt-get >/dev/null 2>&1 && apt-get install -y -qq python3-yaml >/dev/null 2>&1; } \
      || avert "PyYAML non installé : scripts/backlog.py ne fonctionnera pas"
  fi
else
  avert "python3 absent : scripts/backlog.py et les contrôles ne fonctionneront pas"
fi

# 5. Préchargement des dépendances Cargo (facultatif : accélère le premier cargo test)
if [ -n "$DEPOT" ] && command -v cargo >/dev/null 2>&1; then
  (cd "$DEPOT" && cargo fetch --quiet) || avert "cargo fetch impossible (réseau ?) : les dépendances seront téléchargées au premier build"
fi

info "terminé en $(( $(date +%s) - debut )) s"
exit 0
