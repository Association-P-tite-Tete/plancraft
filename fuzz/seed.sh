#!/usr/bin/env bash
# Corpus de départ de chaque cible (S26.2/REQ-03) : fichiers de tests/corpus/<format>, plus les
# entrées de régression de tests/fuzz-regressions/<cible>. Usage : fuzz/seed.sh [cible…]
set -euo pipefail
cd "$(dirname "$0")"
source_of() {
  case "$1" in
    archive) echo "../tests/corpus/reference" ;;
    project_json) echo "../tests/corpus/project_json" ;;
    dxf) echo "../tests/corpus/dxf" ;;
    gltf) echo "../tests/corpus/gltf" ;;
    obj) echo "../tests/corpus/obj" ;;
    underlay) echo "../tests/corpus/pdf_underlay" ;;
    block) echo "../tests/corpus/plancraft_block" ;;
    *) echo "" ;;
  esac
}
# Copie un fichier (sauf LISEZMOI) dans le corpus de la cible, sans écraser.
copy() {
  case "$1" in *.md) return ;; esac
  [ -f "$1" ] || return 0
  [ -e "corpus/$2/$(basename "$1")" ] || cp "$1" "corpus/$2/"
}
targets=("$@")
[ ${#targets[@]} -eq 0 ] && targets=(archive project_json dxf gltf obj underlay block)
for t in "${targets[@]}"; do
  mkdir -p "corpus/$t"
  src=$(source_of "$t")
  if [ -n "$src" ] && [ -d "$src" ]; then
    for f in "$src"/*; do copy "$f" "$t"; done
  fi
  if [ -d "../tests/fuzz-regressions/$t" ]; then
    for f in "../tests/fuzz-regressions/$t"/*; do copy "$f" "$t"; done
  fi
  echo "$t : $(ls "corpus/$t" | wc -l) fichier(s)"
done
