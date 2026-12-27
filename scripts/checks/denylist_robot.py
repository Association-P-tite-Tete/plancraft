#!/usr/bin/env python3
"""Noms de produits interdits, sur un commit poussé par le robot de la CI dans une pull request.

Lancé par .github/workflows/denylist-robot.yml à la fin de la CI, avec le code de main. La
vérification est celle de denylist_check.py ; seule la publication diffère : le résultat est un
statut de commit posé sur la tête de la PR, sous le nom du contrôle requis.
Variables d'environnement : GITHUB_REPOSITORY, HEAD_BRANCH, RUN_URL, CLEANROOM_DENYLIST.
"""
import os
import sys
from urllib.parse import parse_qs, quote, urlsplit

from common import gh_api, gh_paginate, load_config
from denylist_check import denylist_from_env, diff_from_api, run

# Même nom que le job de denylist-check.yml : c'est lui que la protection de main exige.
CHECK_NAME = "Noms de produits interdits"
ROBOT = "github-actions[bot]"


def needs_check(repo, sha, api=gh_api, paginate=gh_paginate):
    """Vrai si sha est un commit du robot qui n'a encore ni contrôle ni statut de ce nom."""
    author = (api(f"repos/{repo}/commits/{sha}").get("author") or {}).get("login")
    if author != ROBOT:
        return False
    if api(f"repos/{repo}/commits/{sha}/check-runs?check_name={quote(CHECK_NAME)}")["total_count"]:
        return False
    return all(s["context"] != CHECK_NAME for s in paginate(f"repos/{repo}/commits/{sha}/statuses"))


def read_at(files, sha):
    """Vrai si l'API a lu chaque fichier du diff au commit sha (fichiers supprimés : non contrôlés)."""
    return all(parse_qs(urlsplit(f["contents_url"]).query).get("ref") == [sha]
               for f in files if f["status"] != "removed")


def check_branch(repo, branch, cfg, denylist, api=gh_api, paginate=gh_paginate):
    """Contrôle les PR ouvertes de la branche. Renvoie (sha, rapports), ou None s'il n'y a rien à publier."""
    head = quote(f"{repo.split('/')[0]}:{branch}", safe="")

    def open_pulls():
        return {pr["number"]: pr["head"]["sha"]
                for pr in paginate(f"repos/{repo}/pulls?state=open&head={head}")}

    pulls = open_pulls()
    if len(set(pulls.values())) != 1:
        return None  # aucune PR, ou la branche bouge
    sha = next(iter(pulls.values()))
    if not needs_check(repo, sha, api, paginate):
        return None
    # Un statut appartient au commit, pas à la PR : toutes les PR de cette tête doivent passer.
    files = {n: paginate(f"repos/{repo}/pulls/{n}/files") for n in sorted(pulls)}
    if open_pulls() != pulls or not all(read_at(f, sha) for f in files.values()):
        print("Les PR ou la branche ont changé pendant le contrôle : rien n'est publié")
        return None
    return sha, [run(diff_from_api(f), cfg, denylist) for f in files.values()]


def status(reports, run_url):
    """Statut de commit. Aucun chemin de fichier ici : le détail est dans l'exécution liée."""
    failed = any(rep.failed for rep in reports)
    text = "Nom interdit trouvé : voir le détail" if failed else "Aucun nom interdit trouvé"
    if any(rep.warnings for rep in reports):
        text += ", avec des avertissements"
    return {"state": "failure" if failed else "success", "context": CHECK_NAME,
            "description": text, "target_url": run_url}


def main(api=gh_api, paginate=gh_paginate):
    cfg = load_config()
    repo = os.environ["GITHUB_REPOSITORY"]
    denylist = denylist_from_env(cfg)
    if not denylist:
        # Sans la liste, rien n'est vérifié : la PR reste bloquée plutôt que déclarée conforme.
        print("::warning::Secret CLEANROOM_DENYLIST vide ou absent : rien n'est publié")
        return 0
    result = check_branch(repo, os.environ["HEAD_BRANCH"], cfg, denylist, api, paginate)
    if result is None:
        print("Rien à publier")
        return 0
    sha, reports = result
    for rep in reports:
        rep.publish()  # annotations échappées et résumé de l'exécution
    posted = status(reports, os.environ["RUN_URL"])
    api(f"repos/{repo}/statuses/{sha}", "POST", posted)
    print(f"{sha} : {posted['state']}")
    # Un nom trouvé rend rouge le statut de la PR, pas cette exécution, qui s'affiche sur main.
    return 0


if __name__ == "__main__":
    sys.exit(main())
