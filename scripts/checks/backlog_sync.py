#!/usr/bin/env python3
"""Rapport de cohérence entre docs/backlog.yaml et les tickets GitHub.

Écrit un ticket de rapport unique (étiquette backlog-report), rouvert s'il y a des écarts, fermé
quand tout est cohérent. Réévalue aussi les tickets ouverts marqués « needs-triage » par le contrôle
des tickets, pour effacer les commentaires devenus faux une fois la story fusionnée.

Usage : python3 scripts/checks/backlog_sync.py [--dry]
"""
import os
import sys

from common import backlog_index, gh_api, gh_paginate, load_backlog, load_config, title_id
from issue_check import apply, stale
from story_ready import check_story_file


def compare(idx, issues, cfg, readiness):
    """Renvoie {rubrique: [écarts]} entre le backlog (idx) et les tickets."""
    report_label = cfg["backlog"]["report_label"]
    ready = cfg["story_ready"]["ready_label"]
    by_id = {}
    for i in issues:
        if i.get("pull_request") or report_label in _labels(i):
            continue
        tid = title_id(i["title"])
        if tid:
            by_id.setdefault(tid, []).append(i)
    out = {"Sans ticket": [], "Tickets orphelins": [], "Doublons": [], "Titres divergents": [],
           "Étiquettes divergentes": [], "Étiquette ready sur une story incomplète": []}
    for key, (epic, story) in idx.items():
        found = by_id.get(key, [])
        if not found:
            out["Sans ticket"].append(f"{key} {(story or epic)['titre']}")
            continue
        opened = [i for i in found if i["state"] == "open"]
        if len(opened) > 1:
            out["Doublons"].append(f"{key} : " + ", ".join(f"#{i['number']}" for i in opened))
        for i in found:
            expected = f"{key} {(story or epic)['titre']}"
            if i["title"].strip() != expected:
                out["Titres divergents"].append(f"#{i['number']} « {i['title']} » ≠ backlog « {expected} »")
            labels = _labels(i)
            want = {"story", story["priorite"]} | ({f"mode-{story['mode']}"} if story["mode"] != "tous" else set()) \
                if story else {"epic"}
            missing = want - labels
            extra = ({"mvp", "v1", "v2"} - want) & labels if story else set()
            if missing or extra:
                parts = []
                if missing:
                    parts.append("manque " + ", ".join(sorted(missing)))
                if extra:
                    parts.append("en trop " + ", ".join(sorted(extra)))
                out["Étiquettes divergentes"].append(f"#{i['number']} {key} : " + " ; ".join(parts))
            if story and ready in labels and i["state"] == "open":
                probs = readiness(key)
                if probs:
                    out["Étiquette ready sur une story incomplète"].append(f"#{i['number']} {key} : " + " ; ".join(probs))
    for tid, found in sorted(by_id.items()):
        if tid not in idx:
            for i in found:
                if i["state"] == "open":
                    out["Tickets orphelins"].append(f"#{i['number']} « {i['title']} » absent du backlog")
    return {k: v for k, v in out.items() if v}


def render(diffs):
    if not diffs:
        return "Backlog et tickets cohérents."
    lines = ["Écarts entre `docs/backlog.yaml` et les tickets. Rapport régénéré chaque nuit ; "
             "corriger le backlog ou le ticket concerné (`scripts/backlog.py github` crée les tickets manquants).", ""]
    for k, items in diffs.items():
        lines.append(f"### {k} ({len(items)})")
        lines += [f"- {x}" for x in items[:200]]
        if len(items) > 200:
            lines.append(f"- … et {len(items) - 200} autres")
        lines.append("")
    return "\n".join(lines)


def _labels(i):
    return {lb["name"] if isinstance(lb, dict) else lb for lb in i.get("labels", [])}


def main(argv):
    cfg = load_config()
    repo = os.environ.get("GITHUB_REPOSITORY", "Association-P-tite-Tete/plancraft")
    idx = backlog_index(load_backlog(cfg))
    issues = gh_paginate(f"repos/{repo}/issues?state=all")
    diffs = compare(idx, issues, cfg, lambda sid: check_story_file(sid, cfg))
    body = render(diffs)
    print(body)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        open(summary, "a", encoding="utf-8").write(body + "\n")
    if "--dry" in argv:
        return 0
    label, title = cfg["backlog"]["report_label"], cfg["backlog"]["report_title"]
    existing = [i for i in issues if label in _labels(i) and not i.get("pull_request")]
    state = "open" if diffs else "closed"
    if existing:
        i = existing[0]
        if i.get("body") != body or i["state"] != state:
            gh_api(f"repos/{repo}/issues/{i['number']}", method="PATCH", data={"body": body, "state": state})
    elif diffs:
        gh_api(f"repos/{repo}/issues", method="POST", data={"title": title, "body": body, "labels": [label]})
    # Un ticket ouvert avant la fusion de sa story garde sinon un commentaire « n'existe pas » périmé.
    open_issues = [i for i in issues if i.get("state") == "open" and not i.get("pull_request")]
    for i in stale(issues):
        apply(repo, i, cfg, idx, open_issues)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
