#!/usr/bin/env python3
"""Noms de produits interdits dans une pull request, forks compris.

Lancé par .github/workflows/denylist-check.yml (événement pull_request_target) : le code exécuté est
celui de main, jamais celui de la PR. Les lignes ajoutées sont lues par l'API GitHub
(pulls/N/files), sans récupérer ni exécuter les fichiers de la PR.
Variables d'environnement : GITHUB_REPOSITORY, PR_NUMBER, CLEANROOM_DENYLIST.
"""
import os
import sys

from common import Report, gh_paginate, load_config
from pr_check import check_denylist, parse_denylist


def diff_from_api(files):
    """Convertit la réponse de pulls/N/files en [{path, status, binary, added}]."""
    out = []
    for f in files:
        patch = f.get("patch")
        added = [ln[1:] for ln in (patch or "").splitlines() if ln.startswith("+") and not ln.startswith("+++")]
        out.append({"path": f["filename"], "status": "D" if f.get("status") == "removed" else "M",
                    "binary": patch is None and f.get("changes", 0) == 0, "added": added,
                    "truncated": patch is None and f.get("changes", 0) > 0})
    return out


def run(diff, cfg, denylist):
    rep = Report("Noms de produits interdits")
    if not check_denylist(diff, cfg, denylist, rep) and denylist:
        rep.ok("Aucun nom de produit interdit")
    for f in diff:
        if f.get("truncated"):
            rep.warn("Clean-room", f"{f['path']} : diff trop gros pour l'API, noms non contrôlés (relire à la main)")
    return rep


def main():
    cfg = load_config()
    repo, n = os.environ["GITHUB_REPOSITORY"], os.environ["PR_NUMBER"]
    diff = diff_from_api(gh_paginate(f"repos/{repo}/pulls/{n}/files"))
    rep = run(diff, cfg, parse_denylist(os.environ.get(cfg["cleanroom"]["denylist_env"], "")))
    return rep.publish()


if __name__ == "__main__":
    sys.exit(main())
