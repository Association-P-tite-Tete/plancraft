#!/usr/bin/env python3
"""Contrôles d'une pull request : branche, ticket fermé, story prête, clean-room, MCP, catalogue.

Lancé par .github/workflows/pr-checks.yml. Variables d'environnement :
  PR_TITLE, PR_BODY, PR_HEAD_REF, PR_NUMBER, BASE_SHA, HEAD_SHA, GITHUB_REPOSITORY
Les noms de produits interdits sont contrôlés à part (denylist_check.py), seul à recevoir le secret.
"""
import os
import re
import subprocess
import sys

from common import ROOT, Report, backlog_index, gh_api, load_backlog, load_config, title_id
from story_ready import check_story_file


# ---------------------------------------------------------------- diff

def read_diff(base, head):
    """Renvoie [{path, status, binary, added: [lignes ajoutées]}] entre base et head."""
    def git(*a):
        # Fichiers non UTF-8 (ex. DXF en Latin-1 du corpus S12.9) : octets invalides remplacés.
        return subprocess.run(
            ["git", *a], cwd=ROOT, capture_output=True, text=True, errors="replace", check=True
        ).stdout

    files = {}
    for line in git("diff", "--numstat", "--no-renames", f"{base}...{head}").splitlines():
        add, _, path = line.split("\t", 2)
        files[path] = {"path": path, "binary": add == "-", "added": [], "status": "M"}
    for line in git("diff", "--name-status", "--no-renames", f"{base}...{head}").splitlines():
        st, path = line.split("\t", 1)
        if path in files:
            files[path]["status"] = st[0]
    current = None
    for line in git("diff", "-U0", "--no-renames", "--no-color", f"{base}...{head}").splitlines():
        if line.startswith("+++ "):
            current = line[6:] if line.startswith("+++ b/") else None
        elif line.startswith("+") and current in files:
            files[current]["added"].append(line[1:])
    return list(files.values())


# ---------------------------------------------------------------- règles

def closing_refs(body, cfg):
    kw = "|".join(cfg["pull_request"]["closing_keywords"])
    return sorted({int(n) for n in re.findall(rf"(?i)\b(?:{kw})\b:?\s+#(\d+)", body or "")})


def check_branch_and_ticket(pr, cfg, idx, fetch_issue, rep, root=ROOT):
    ref, title, body = pr["head_ref"], pr["title"], pr["body"] or ""
    refs = closing_refs(body, cfg)
    m = re.match(cfg["branches"]["story"], ref)
    if not m:
        if ref.startswith(tuple(cfg["branches"]["other_prefixes"])):
            rep.ok("Branche hors story", ref)
            for n in refs:
                issue = fetch_issue(n)
                if issue and "story" in _labels(issue):
                    rep.error("Branche", f"la PR ferme la story #{n} mais la branche « {ref} » n'est pas "
                              "une branche story/<id>-<slug>")
        else:
            rep.error("Branche", f"« {ref} » ne suit pas story/<id>-<slug> (ex. story/S03.1-murs) ni un préfixe "
                      f"hors story autorisé ({', '.join(cfg['branches']['other_prefixes'])})")
        return None

    sid = m.group("id")
    if sid not in idx or idx[sid][1] is None:
        rep.error("Branche", f"la story {sid} n'existe pas dans docs/backlog.yaml")
        return None
    rep.ok("Branche story", ref)

    if title_id(title) != sid:
        rep.error("Titre", f"le titre doit commencer par {sid} (ex. « {sid} {idx[sid][1]['titre']} »)")
    else:
        rep.ok("Titre", sid)

    if not refs:
        rep.error("Ticket", "aucun ticket fermé : ajouter « Closes #N » dans la description "
                  "(GitHub ne reconnaît que les mots-clés anglais)")
        return sid
    story_issues = []
    for n in refs:
        issue = fetch_issue(n)
        if issue is None:
            rep.error("Ticket", f"#{n} introuvable")
        elif issue.get("pull_request"):
            rep.error("Ticket", f"#{n} est une pull request, pas un ticket")
        elif "story" in _labels(issue):
            story_issues.append(issue)
    if len(story_issues) != 1:
        rep.error("Ticket", f"la PR doit fermer exactement un ticket story ({len(story_issues)} trouvé(s))")
        return sid
    issue = story_issues[0]
    if title_id(issue["title"]) != sid:
        rep.error("Ticket", f"#{issue['number']} porte « {title_id(issue['title'])} », la branche porte {sid}")
    elif issue.get("state") != "open" and pr.get("merged"):
        # Contrôle relancé (prête pour relecture, modification) pendant la fusion : le ticket vient
        # d'être fermé par cette PR elle-même, ce n'est pas une erreur.
        rep.ok("Ticket", f"#{issue['number']} fermé par la fusion de cette PR ({sid})")
    elif issue.get("state") != "open":
        rep.error("Ticket", f"#{issue['number']} est déjà fermé")
    else:
        rep.ok("Ticket", f"ferme #{issue['number']} ({sid})")

    ready = cfg["story_ready"]["ready_label"]
    if ready not in _labels(issue):
        rep.error("Story prête", f"#{issue['number']} n'a pas l'étiquette « {ready} » : la story doit être "
                  "complète (BMAD) avant implémentation")
    probs = check_story_file(sid, cfg, root)
    if probs:
        rep.error("Story prête", f"docs/stories/{sid}.md : " + " ; ".join(probs))
    elif ready in _labels(issue):
        rep.ok("Story prête", sid)
    return sid


def check_template(pr, cfg, rep):
    body = pr["body"] or ""
    box = cfg["pull_request"]["cleanroom_checkbox"]
    if re.search(rf"(?im)^\s*[-*]\s+\[[xX]\].*{re.escape(box)}", body):
        rep.ok("Case clean-room cochée")
    else:
        rep.error("Clean-room", f"la case « {box} » du modèle de PR n'est pas cochée")
    head = cfg["pull_request"]["sources_heading"]
    m = re.search(rf"(?ims)^#+\s*{re.escape(head)}\s*$(.*?)(?=^#+\s|\Z)", body)
    content = re.sub(r"<!--.*?-->", "", m.group(1), flags=re.S).strip() if m else ""
    if not m:
        rep.error("Sources", f"section « {head} » absente de la description")
    elif not content or content in ("-", "…"):
        rep.error("Sources", f"section « {head} » vide : citer les sources ou écrire « aucune »")
    else:
        rep.ok("Sources publiques citées")


def check_denylist(diff, cfg, denylist, rep):
    """Noms de produits interdits dans les lignes ajoutées. Renvoie True si l'un est trouvé."""
    skip = tuple(cfg["cleanroom"]["skip_paths"])
    names = [n.lower() for n in denylist]
    found = False
    for f in diff:
        p = f["path"]
        if p.startswith(skip) or f["status"] == "D":
            continue
        numbers = f.get("lines") or [None] * len(f["added"])
        for line, no in zip(f["added"], numbers):
            low = line.lower()
            for n in names:
                if re.search(rf"(?<![\w]){re.escape(n)}(?![\w])", low):
                    # On ne répète pas le nom dans le rapport (règle CLAUDE.md) : fichier et ligne seulement
                    where = f"{p}:{no}" if no else p
                    rep.error("Clean-room", f"{where} : nom de produit interdit (liste CLEANROOM_DENYLIST)")
                    found = True
    if not names:
        rep.warn("Clean-room", "secret CLEANROOM_DENYLIST vide ou absent : noms de produits non contrôlés")
    return found


def check_cleanroom(diff, cfg, denylist, rep):
    """denylist=None : noms de produits contrôlés par un autre job (denylist_check.py)."""
    c = cfg["cleanroom"]
    skip = tuple(c["skip_paths"])
    markers = [m.lower() for m in c["forbidden_markers"]]
    found = check_denylist(diff, cfg, denylist, rep) if denylist is not None else False
    for f in diff:
        p = f["path"]
        if p.startswith(skip) or f["status"] == "D":
            continue
        if p.lower().endswith(tuple(c["forbidden_extensions"])):
            rep.error("Clean-room", f"{p} : type de fichier interdit (binaire exécutable ou bibliothèque)")
            found = True
        elif f["binary"] and not p.startswith(tuple(c["binary_allowed_dirs"])):
            rep.warn("Clean-room", f"{p} : fichier binaire ajouté hors de {c['binary_allowed_dirs']}, "
                     "vérifier sa provenance et sa licence")
        for line in f["added"]:
            low = line.lower()
            for mk in markers:
                if mk in low:
                    rep.error("Clean-room", f"{p} : trace de décompilation ou de désassemblage (« {mk} »)")
                    found = True
    if not found:
        rep.ok("Analyse clean-room du diff")


def check_mcp(diff, cfg, rep):
    m = cfg["mcp"]
    skip = tuple(cfg["cleanroom"]["skip_paths"])
    pats = [(re.compile(x["pattern"]), x["reason"]) for x in m["forbidden_patterns"]]
    found = False
    for f in diff:
        p = f["path"]
        if p.startswith(skip) or not p.endswith(tuple(m["code_extensions"])):
            continue
        for line in f["added"]:
            for rx, reason in pats:
                if rx.search(line):
                    rep.error("MCP 2026-07-28", f"{p} : {reason} (`{line.strip()[:80]}`)")
                    found = True
    if not found:
        rep.ok("MCP : rien hors spécification 2026-07-28")


def check_commands_catalog(diff, cfg, rep):
    c = cfg["commands"]
    paths = {f["path"] for f in diff}
    touched = [p for p in paths if p.startswith(tuple(c["watched_paths"]))]
    if touched and c["catalog"] not in paths:
        rep.error("Catalogue des commandes", f"{len(touched)} fichier(s) du registre modifié(s) sans mise à jour "
                  f"de {c['catalog']}")
    elif touched:
        rep.ok("Catalogue des commandes mis à jour")


def _labels(issue):
    return {lb["name"] if isinstance(lb, dict) else lb for lb in issue.get("labels", [])}


def run(pr, diff, cfg, backlog, fetch_issue, denylist, root=ROOT):
    rep = Report("Contrôles PlanCraft de la PR")
    idx = backlog_index(backlog)
    sid = check_branch_and_ticket(pr, cfg, idx, fetch_issue, rep, root)
    if sid and any(f["path"] == f"docs/stories/{sid}.md" for f in diff):
        rep.warn("Story prête", f"la PR modifie la spécification de sa propre story (docs/stories/{sid}.md) : "
                 "la story doit être validée avant l'implémentation")
    check_template(pr, cfg, rep)
    check_cleanroom(diff, cfg, denylist, rep)
    check_mcp(diff, cfg, rep)
    check_commands_catalog(diff, cfg, rep)
    return rep


def parse_denylist(raw):
    return [x.strip() for x in re.split(r"[,\n]", raw or "") if x.strip()]


def main():
    cfg = load_config()
    repo = os.environ["GITHUB_REPOSITORY"]
    pr = {"title": os.environ.get("PR_TITLE", ""), "body": os.environ.get("PR_BODY", ""),
          "head_ref": os.environ.get("PR_HEAD_REF", "")}
    if os.environ.get("PR_NUMBER"):
        # État relu au moment du contrôle : la PR a pu être fusionnée depuis l'événement.
        try:
            pr["merged"] = bool(gh_api(f"repos/{repo}/pulls/{os.environ['PR_NUMBER']}").get("merged"))
        except RuntimeError:
            pr["merged"] = False

    def fetch_issue(n):
        try:
            return gh_api(f"repos/{repo}/issues/{n}")
        except RuntimeError:
            return None

    diff = read_diff(os.environ["BASE_SHA"], os.environ.get("HEAD_SHA", "HEAD"))
    rep = run(pr, diff, cfg, load_backlog(cfg), fetch_issue, None)
    return rep.publish()


if __name__ == "__main__":
    sys.exit(main())
