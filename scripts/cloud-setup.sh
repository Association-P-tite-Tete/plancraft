#!/usr/bin/env bash
# Configuration d'une session Claude Code cloud pour PlanCraft.
set -euo pipefail
if ! command -v cargo >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  . "$HOME/.cargo/env"
fi
rustup component add rustfmt clippy
rustup target add wasm32-unknown-unknown
cargo fetch || true
echo "PlanCraft : environnement prêt"
