#!/usr/bin/env bash
# Lance une commande et, si elle échoue, rend la cause lisible sans ouvrir le journal complet :
# une annotation par test en échec (nom et message), ou les dernières lignes de sortie pour toute
# autre erreur, plus le même texte dans le résumé du job.
# Le code de sortie de la commande est toujours rendu tel quel : ce script ne masque aucun échec.
#
#   bash scripts/ci/run_annotated.sh "titre" commande arguments...
set -uo pipefail

title=$1
shift
log=$(mktemp)
"$@" 2>&1 | tee "$log"
code=${PIPESTATUS[0]}
if [ "$code" -eq 0 ]; then
  rm -f "$log"
  exit 0
fi

# Octets quelconques acceptés par les outils de macOS (sinon « Illegal byte sequence »).
export LC_ALL=C

# Couleurs du terminal retirées (CARGO_TERM_COLOR=always).
clean=$(mktemp)
sed $'s/\x1b\\[[0-9;]*[A-Za-z]//g' "$log" | tr -d '\r' > "$clean"

# GitHub garde 10 annotations d'erreur par étape : 8 tests au plus, puis la fin du journal.
awk -v title="$title" '
  function esc(s) { gsub(/%/, "%25", s); return s }
  function flush() {
    if (name != "" && count < 8) { printf "::error title=%s : %s::%s\n", title, name, body; count++ }
    name = ""; body = ""; lines = 0
  }
  /^---- .* ----$/ { flush(); name = $2; for (i = 3; i < NF; i++) if ($i != "stdout") name = name " " $i
                     gsub(/::/, ".", name); gsub(/[,:%]/, " ", name); next }
  /^failures:$/ { flush(); next }
  name != "" && lines < 40 { body = body esc(substr($0, 1, 400)) "%0A"; lines++ }
  END { flush() }
' "$clean"

tail_text=$(grep -v '^::' "$clean" | grep -v '^test .* \.\.\. ok$' | tail -n 40 | cut -c1-400 |
  awk '{ gsub(/%/, "%25"); printf "%s%%0A", $0 }')
printf '::error title=%s : code %s::%s\n' "$title" "$code" "$tail_text"

if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  {
    printf '### %s : échec (code %s)\n\n' "$title" "$code"
    printf '````text\n'
    grep -E '^(test .* FAILED|error(\[|:)|thread .* panicked)' "$clean" | cut -c1-400 | head -n 60
    printf -- '--- fin du journal ---\n'
    grep -v '^test .* \.\.\. ok$' "$clean" | tail -n 60 | cut -c1-400
    printf '````\n'
  } >> "$GITHUB_STEP_SUMMARY"
fi
rm -f "$log" "$clean"
exit "$code"
