#!/bin/bash
# Script de configuration de l'environnement cloud Claude Code « PlanCraft ».
# A coller dans : environnement cloud > Setup script. Rust et cargo sont préinstallés.
# Doit finir en moins de 5 minutes et sortir avec le code 0.
command -v rustup >/dev/null || { curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal; . "$HOME/.cargo/env"; }
rustup component add rustfmt clippy || true
rustup target add wasm32-unknown-unknown || true
exit 0
