#!/usr/bin/env python3
"""Contrôle d'un ticket à l'ouverture, à la modification et à la pose d'étiquette.

Lancé par .github/workflows/issue-checks.yml (événement `issues`, payload dans GITHUB_EVENT_PATH).
Ne modifie que les étiquettes du ticket et un commentaire unique du robot. `apply` est aussi
appelé par backlog_sync.py pour réévaluer les tickets « needs-triage » après un push sur main.
"""
import json
import os
import sys

from common import backlog_index, gh_api, gh_paginate, load_backlog, load_config, title_id
from story_ready import check_story_file

MARKER = "<!-- plancraft-issue-check -->"


def evaluate(issue, action, label, cfg, idx, others, readiness):
    """Renvoie (problèmes, étiquettes à ajouter, étiquettes à retirer)."""
    labels = {lb["name"] for lb in issue.get("labels", [])}
    if cfg["backlog"]["report_label"] in labels:
        return [], set(), set()
    tid = title_id(issue["title"])
    is_backlog_item = tid or labels & {"story", "epic"}
    if not is_backlog_item:
        return [], set(), set()  # bug, question… : pas concerné

    problems, add, remove = [], set(), set()
    if not tid:
        problems.append("le titre doit commencer par l'id de la story ou de l'épique (ex. « S03.1 Tracer des murs »)")
    elif tid not in idx:
        problems.append(f"{tid} n'existe pas dans docs/backlog.yaml : ajouter la story au backlog d'abord")
    else:
        epic, story = idx[tid]
        expected = "story" if story else "epic"
        if expected not in labels:
            problems.append(f"étiquette « {expected} » manquante")
            add.add(expected)
        if story:
            for lb in (story["priorite"],) + ((f"mode-{story['mode']}",) if story["mode"] != "tous" else ()):
                if lb not in labels:
                    add.add(lb)
        dups = sorted(o["number"] for o in others
                      if o["number"] != issue["number"] and not o.get("pull_request")
                      and title_id(o["title"]) == tid and o.get("state") == "open")
        if dups and issue.get("state") == "open":
            problems.append(f"doublon : {tid} est déjà suivi par " + ", ".join(f"#{n}" for n in dups))
            add.add("duplicate")

    ready = cfg["story_ready"]["ready_label"]
    if ready in labels and tid in idx and idx[tid][1]:
        probs = readiness(tid)
        if probs:
            problems.append(f"étiquette « {ready} » retirée : docs/stories/{tid}.md n'est pas prête ("
                            + " ; ".join(probs) + ")")
            remove.add(ready)

    if problems:
        add.add("needs-triage")
    elif "needs-triage" in labels:
        remove.add("needs-triage")
    return problems, add - labels, remove & labels


def comment_body(problems):
    if not problems:
        return f"{MARKER}\nContrôles du ticket : tout est en ordre."
    return (f"{MARKER}\n**Contrôles du ticket** (règles : `.github/plancraft-checks.yml`)\n\n"
            + "\n".join(f"- {p}" for p in problems))


def apply(repo, issue, cfg, idx, others, action="edited", label=None):
    """Évalue un ticket, puis met à jour ses étiquettes et le commentaire unique du robot."""
    problems, add, remove = evaluate(issue, action, label, cfg, idx, others,
                                     lambda sid: check_story_file(sid, cfg))
    n = issue["number"]
    for lb in sorted(remove):
        try:
            gh_api(f"repos/{repo}/issues/{n}/labels/{lb}", method="DELETE")
        except RuntimeError as exc:
            print(f"::warning::{exc}")
    if add:
        gh_api(f"repos/{repo}/issues/{n}/labels", method="POST", data={"labels": sorted(add)})

    mine = [c for c in gh_paginate(f"repos/{repo}/issues/{n}/comments") if MARKER in (c.get("body") or "")]
    body = comment_body(problems)
    if mine:
        if mine[-1]["body"] != body:
            gh_api(f"repos/{repo}/issues/comments/{mine[-1]['id']}", method="PATCH", data={"body": body})
    elif problems:
        gh_api(f"repos/{repo}/issues/{n}/comments", method="POST", data={"body": body})
    for p in problems:
        print(f"#{n} : {p}")
    return problems


def stale(issues):
    """Tickets ouverts signalés « needs-triage » par le robot : à réévaluer après un push sur main."""
    return [i for i in issues if i.get("state") == "open" and not i.get("pull_request")
            and title_id(i["title"]) and "needs-triage" in {lb["name"] for lb in i.get("labels", [])}]


def main():
    cfg = load_config()
    repo = os.environ["GITHUB_REPOSITORY"]
    event = json.load(open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8"))
    issue, action = event["issue"], event["action"]
    label = (event.get("label") or {}).get("name")
    idx = backlog_index(load_backlog(cfg))
    others = gh_paginate(f"repos/{repo}/issues?state=open") if title_id(issue["title"]) else []
    apply(repo, issue, cfg, idx, others, action, label)
    return 0


if __name__ == "__main__":
    sys.exit(main())
