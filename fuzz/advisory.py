#!/usr/bin/env python3
"""Corps d'un avis de sécurité privé brouillon pour un plantage trouvé par le fuzzing (S26.2/REQ-07).

Usage : advisory.py <cible> <entrée minimisée> <journal> <url du run> > avis.json
L'API des avis n'accepte pas de pièce jointe : l'entrée minimisée (64 Kio au plus) est jointe
en base64 dans la description, avec la fin du journal (pile d'appels).
"""
import base64
import hashlib
import json
import sys

MAX_INPUT = 64 * 1024
MAX_LOG = 12_000


def body(target, data, log, run_url):
    digest = hashlib.sha256(data).hexdigest()
    shown = data[:MAX_INPUT]
    lines = [
        f"Plantage du lecteur `{target}` trouvé par le fuzzing nocturne.",
        "",
        f"- Run : {run_url}",
        f"- Entrée minimisée : {len(data)} octets, SHA-256 `{digest}`",
        "- Rejouer : enregistrer l'entrée sous `crash`, puis "
        f"`cd fuzz && cargo +nightly fuzz run {target} crash`",
        "- Après correctif : ajouter l'entrée sous `tests/fuzz-regressions/"
        f"{target}/` (REQ-08), une fois l'avis publié.",
        "",
        "Entrée (base64" + (", tronquée" if len(data) > MAX_INPUT else "") + ") :",
        "",
        "```",
        base64.b64encode(shown).decode(),
        "```",
        "",
        "Fin du journal :",
        "",
        "```",
        log[-MAX_LOG:],
        "```",
    ]
    return {
        "summary": f"Fuzzing : plantage du lecteur {target} ({digest[:12]})",
        "description": "\n".join(lines),
        "severity": "medium",
        "vulnerabilities": [
            {"package": {"ecosystem": "rust", "name": "plancraft"}, "vulnerable_version_range": "<= main"}
        ],
    }


if __name__ == "__main__":
    target, path, log_path, run_url = sys.argv[1:5]
    data = open(path, "rb").read()
    log = open(log_path, encoding="utf-8", errors="replace").read()
    json.dump(body(target, data, log, run_url), sys.stdout)
