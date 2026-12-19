#!/usr/bin/env bash
# Application navigateur (S14.2) : compile le cœur en WebAssembly puis génère le lien JavaScript
# dans apps/web/pkg (non versionné). wasm-bindgen-cli doit avoir la version de wasm-bindgen du
# Cargo.lock (`cargo install wasm-bindgen-cli --version <x.y.z> --locked`).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
cargo build --manifest-path "$root/Cargo.toml" -p plancraft-web --target wasm32-unknown-unknown --profile web
wasm-bindgen --target web --no-typescript --remove-name-section --out-dir "$here/pkg" \
  "$target/wasm32-unknown-unknown/web/plancraft_web.wasm"
if command -v wasm-opt >/dev/null; then
  wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    "$here/pkg/plancraft_web_bg.wasm" -o "$here/pkg/plancraft_web_bg.wasm"
fi
ls -l "$here/pkg"
