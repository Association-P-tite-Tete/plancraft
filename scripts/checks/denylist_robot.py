#!/usr/bin/env python3
"""Noms de produits interdits, sur un commit poussé par le robot de la CI dans une pull request.

Lancé par .github/workflows/denylist-robot.yml à la fin de la CI, avec le code de main. La
vérification est celle de denylist_check.py ; seule la publication diffère : le résultat est posé
sur la tête de la PR, sous le nom du contrôle requis.
Variables d'environnement : GITHUB_REPOSITORY, HEAD_BRANCH, RUN_URL, CLEANROOM_DENYLIST.
"""
import os
import sys
from urllib.parse import quote

from common import gh_api, load_config
from denylist_check import denylist_from_env, diff_of_pr, run

# Même nom que le job de denylist-check.yml : c'est lui que la protection de main exige.
CHECK_NAME = "Noms de produits interdits"
ROBOT = "github-actions[bot]"


def needs_check(repo, sha, api=gh_api):
    """Vrai si sha est un commit du robot qui n'a pas encore le contrôle."""
    author = (api(f"repos/{repo}/commits/{sha}").get("author") or {}).get("login")
    if author != ROBOT:
        return False
    found = api(f"repos/{repo}/commits/{sha}/check-runs?check_name={quote(CHECK_NAME)}")
    return found["total_count"] == 0


def check_branch(repo, branch, cfg, denylist, run_url="", api=gh_api, diff_of=diff_of_pr):
    """Contrôle les PR ouvertes de la branche. Renvoie la liste des contrôles publiés."""
    head = quote(f"{repo.split('/')[0]}:{branch}", safe="")
    path = f"repos/{repo}/pulls?state=open&head={head}&per_page=100"
    pulls = api(path)
    if not pulls:
        return []
    sha = pulls[0]["head"]["sha"]
    if not needs_check(repo, sha, api):
        return []
    # Un contrôle appartient au commit, pas à la PR : toutes les PR de cette tête doivent passer.
    reports = [run(diff_of(repo, pr["number"]), cfg, denylist) for pr in pulls]
    # Le diff lu est celui de la tête du moment : si elle a bougé, il ne vaut plus pour sha.
    if any(pr["head"]["sha"] != sha for pr in pulls + api(path)):
        print("La branche a bougé pendant le contrôle : rien n'est publié")
        return []
    failed = any(rep.failed for rep in reports)
    check = {
        "name": CHECK_NAME,
        "head_sha": sha,
        "status": "completed",
        "conclusion": "failure" if failed else "success",
        "output": {"title": "Nom interdit trouvé" if failed else "Aucun nom interdit trouvé",
                   "summary": "\n".join(rep.markdown() for rep in reports)[:60000]},
    }
    if run_url:
        check["details_url"] = run_url
    api(f"repos/{repo}/check-runs", "POST", check)
    return [check]


def main():
    cfg = load_config()
    denylist = denylist_from_env(cfg)
    if not denylist:
        # Sans la liste, rien n'est vérifié : la PR reste bloquée plutôt que déclarée conforme.
        print("::warning::Secret CLEANROOM_DENYLIST vide ou absent : rien n'est publié")
        return 0
    published = check_branch(os.environ["GITHUB_REPOSITORY"], os.environ["HEAD_BRANCH"], cfg,
                             denylist, os.environ.get("RUN_URL", ""))
    if not published:
        print("Rien à publier")
    for check in published:
        print(f"{check['head_sha']} : {check['conclusion']}\n{check['output']['summary']}")
    # Un nom trouvé rend rouge le contrôle de la PR, pas cette exécution, qui s'affiche sur main.
    return 0


if __name__ == "__main__":
    sys.exit(main())
