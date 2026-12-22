#!/usr/bin/env bash
# Télécharge la suite publique des cas de test IDS 1.0 de buildingSMART (S12.12/REQ-06) à un
# commit fixé, dans le dossier donné. Les cas sont sous licence CC BY-ND 4.0 : ils ne sont pas
# copiés dans le dépôt, la CI les lit tels quels.
set -euo pipefail
dest="${1:?dossier de destination}"
commit=870f9c4e6e8f414e737b4d84ca1aa9b46fc6c8f3
rm -rf "$dest.git"
git init -q "$dest.git"
cd "$dest.git"
git remote add origin https://github.com/buildingSMART/IDS.git
git sparse-checkout set --no-cone Documentation/ImplementersDocumentation/TestCases Schema/ids.xsd
git fetch -q --depth 1 origin "$commit"
git checkout -q FETCH_HEAD
cd - >/dev/null
rm -rf "$dest"
mv "$dest.git/Documentation/ImplementersDocumentation/TestCases" "$dest"
mv "$dest.git/Schema/ids.xsd" "$dest/ids.xsd"
rm -rf "$dest.git"
echo "suite IDS $commit : $(find "$dest" -name '*.ids' | wc -l) cas"
