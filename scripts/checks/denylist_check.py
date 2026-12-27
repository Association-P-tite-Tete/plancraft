#!/usr/bin/env python3
"""Noms de produits interdits dans une pull request, forks compris.

Lancé par .github/workflows/denylist-check.yml (événement pull_request_target) : le code exécuté est
celui de main, jamais celui de la PR. Les lignes ajoutées sont lues par l'API GitHub
(pulls/N/files), sans récupérer ni exécuter les fichiers de la PR.
Variables d'environnement : GITHUB_REPOSITORY, PR_NUMBER, CLEANROOM_DENYLIST.

Option --all : analyse tous les fichiers suivis par git du dépôt courant (S00.3/REQ-06), lancée sur
main et chaque semaine, pour vérifier qu'aucun nom de la liste n'est présent dans le dépôt.
"""
import os
import re
import subprocess
import sys

from common import Report, gh_paginate, load_config
from pr_check import check_denylist, parse_denylist


HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@")


def added_lines(patch):
    """Lignes ajoutées d'un patch unifié et leur numéro dans le nouveau fichier."""
    added, numbers, no = [], [], 0
    for ln in (patch or "").splitlines():
        m = HUNK.match(ln)
        if m:
            no = int(m.group(1))
        elif ln.startswith("+") and not ln.startswith("+++"):
            added.append(ln[1:])
            numbers.append(no)
            no += 1
        elif not ln.startswith("-") and not ln.startswith("\\"):
            no += 1
    return added, numbers


def diff_from_api(files):
    """Convertit la réponse de pulls/N/files en [{path, status, binary, added, lines}]."""
    out = []
    for f in files:
        patch = f.get("patch")
        added, numbers = added_lines(patch)
        out.append({"path": f["filename"], "status": "D" if f.get("status") == "removed" else "M",
                    "binary": patch is None and f.get("changes", 0) == 0, "added": added, "lines": numbers,
                    "truncated": patch is None and f.get("changes", 0) > 0})
    return out


def diff_from_tree(root="."):
    """Tous les fichiers texte suivis par git, chaque ligne comptée comme ajoutée (mode --all)."""
    paths = subprocess.run(["git", "ls-files", "-z"], cwd=root, check=True, capture_output=True).stdout
    out = []
    for p in filter(None, paths.decode("utf-8").split("\0")):
        try:
            data = open(os.path.join(root, p), "rb").read()
        except OSError:
            continue  # lien symbolique cassé ou sous-module
        if b"\0" in data[:8192]:
            continue  # binaire
        lines = data.decode("utf-8", errors="replace").splitlines()
        out.append({"path": p, "status": "M", "binary": False, "added": lines,
                    "lines": list(range(1, len(lines) + 1))})
    return out


def run(diff, cfg, denylist):
    rep = Report("Noms de produits interdits")
    if not check_denylist(diff, cfg, denylist, rep) and denylist:
        rep.ok("Aucun nom de produit interdit")
    for f in diff:
        if f.get("truncated"):
            rep.warn("Clean-room", f"{f['path']} : diff trop gros pour l'API, noms non contrôlés (relire à la main)")
    return rep


def diff_of_pr(repo, number):
    return diff_from_api(gh_paginate(f"repos/{repo}/pulls/{number}/files"))


def denylist_from_env(cfg):
    return parse_denylist(os.environ.get(cfg["cleanroom"]["denylist_env"], ""))


def main():
    cfg = load_config()
    if "--all" in sys.argv[1:]:
        diff = diff_from_tree()
    else:
        diff = diff_of_pr(os.environ["GITHUB_REPOSITORY"], os.environ["PR_NUMBER"])
    return run(diff, cfg, denylist_from_env(cfg)).publish()


if __name__ == "__main__":
    sys.exit(main())
