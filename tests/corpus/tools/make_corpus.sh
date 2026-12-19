#!/usr/bin/env bash
# Produit les fichiers tiers et convertis du corpus d'interopérabilité (S12.9). Les fichiers
# écrits par PlanCraft lui-même sont produits par le test Rust :
#   PLANCRAFT_UPDATE_CORPUS=1 cargo test -p plancraft-io --test corpus --test roundtrip
#
# Ce script :
# - télécharge les modèles glTF d'exemple de Khronos (CC0-1.0 ou CC-BY-4.0) et vérifie leur
#   empreinte ;
# - extrait quelques DXF du jeu d'essai d'ezdxf (MIT) de son archive source PyPI, empreinte
#   vérifiée ;
# - convertit le plan SVG exporté par PlanCraft (tools/plan-maison-plain-pied.svg) avec des
#   outils indépendants : LibreOffice (PDF, image) puis ImageMagick (PNG, JPEG, TIFF, WebP).
# Puis relancer le test Rust ci-dessus pour mettre à jour expected.json, et compléter
# LICENSES.md pour tout nouveau fichier.
#
# Usage : bash tests/corpus/tools/make_corpus.sh   (depuis la racine du dépôt)
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

fetch() { # url fichier sha256
  curl -sSfL -m 60 -o "$2" "$1"
  echo "$3  $2" | sha256sum -c --quiet -
}

# --- glTF : modèles d'exemple de Khronos -------------------------------------------------------
K=https://raw.githubusercontent.com/KhronosGroup/glTF-Sample-Assets/main/Models
mkdir -p gltf
fetch $K/Box/glTF-Binary/Box.glb gltf/khronos-box.glb \
  ed52f7192b8311d700ac0ce80644e3852cd01537e4d62241b9acba023da3d54e
fetch $K/BoxVertexColors/glTF-Binary/BoxVertexColors.glb gltf/khronos-box-vertex-colors.glb \
  9c48227f33b0ba2fbcf23b98ebf60d1c8ae0c6e6c5281e0aa3cc58affee10382
fetch $K/Triangle/glTF/Triangle.gltf gltf/Triangle.gltf \
  6f4a8a1fbefbac2d0adde0800864279fd98c3f119077380e6840810ed62b6cfc
fetch $K/Triangle/glTF/Triangle.bin gltf/Triangle.bin \
  898ed7f560dca9907a80c98be57fbbc0f3a092d2e3683b964ffcfa75c549ac62
fetch $K/Triangle/glTF-Embedded/Triangle.gltf gltf/khronos-triangle-embedded.gltf \
  6bf10f2d1e07643cbda968fc6941929d52d4dfd4250182c852103668997f706a
fetch $K/SimpleMeshes/glTF/SimpleMeshes.gltf gltf/SimpleMeshes.gltf \
  9c750a9e6a9ed3ba782b99c733a8280e57e45299b37627c16e9270705aa58342
fetch $K/SimpleMeshes/glTF/SimpleMeshes.bin gltf/SimpleMeshes.bin \
  63b006e58bdbc47206ea303ef2f630139e39a0c52a8454745ff6eb4f32df8365

# --- DXF : jeu d'essai d'ezdxf 1.4.5 (MIT) ------------------------------------------------------
fetch https://files.pythonhosted.org/packages/source/e/ezdxf/ezdxf-1.4.5.tar.gz "$tmp/ezdxf.tgz" \
  a6c3bbc1a65ce764d97c5beafe6ae693d8ed14c6cdae366b50e1974a79d4a00a
tar xzf "$tmp/ezdxf.tgz" -C "$tmp"
D="$tmp/ezdxf-1.4.5/integration_tests/data"
mkdir -p dxf
cp "$D/ASCII_R12.dxf" dxf/ezdxf-ascii-r12.dxf
cp "$D/small_r14.dxf" dxf/ezdxf-small-r14.dxf
cp "$D/Leica_Disto_S910.dxf" dxf/ezdxf-telemetre-disto-s910.dxf
cp "$D/cc_dxflib.dxf" dxf/ezdxf-dxflib.dxf

# --- Décalque : plan SVG de PlanCraft converti par des outils indépendants ----------------------
mkdir -p pdf_underlay
soffice --headless --convert-to pdf --outdir "$tmp" tools/plan-maison-plain-pied.svg >/dev/null
cp "$tmp/plan-maison-plain-pied.pdf" pdf_underlay/libreoffice-plan.pdf
soffice --headless --convert-to png --outdir "$tmp" tools/plan-maison-plain-pied.svg >/dev/null
convert "$tmp/plan-maison-plain-pied.png" -background white -flatten "$tmp/plan.png"
convert "$tmp/plan.png" -strip pdf_underlay/imagemagick-plan.png
convert "$tmp/plan.png" -strip -quality 85 pdf_underlay/imagemagick-plan.jpg
convert "$tmp/plan.png" -strip -compress lzw pdf_underlay/imagemagick-plan.tif
convert "$tmp/plan.png" -strip -quality 80 pdf_underlay/imagemagick-plan.webp
# Projets .sh3d écrits par l'équipe (S12.6).
python3 tools/make_sh3d.py sh3d
echo "Corpus mis à jour : relancer le test Rust avec PLANCRAFT_UPDATE_CORPUS=1."
