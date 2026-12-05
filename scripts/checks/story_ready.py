#!/usr/bin/env python3
"""Vérifie qu'une story est « prête » (Definition of Ready BMAD) selon .github/plancraft-checks.yml.

Usage : python3 scripts/checks/story_ready.py S03.1 [S03.2 …]   (ou --all)
"""
import re
import sys

from common import ROOT, backlog_index, load_backlog, load_config


def sections(markdown):
    """Découpe un Markdown en {titre de section: contenu} (titres ## à ####)."""
    out, current, buf = {}, None, []
    for line in markdown.splitlines():
        m = re.match(r"^#{2,4}\s+(.*?)\s*#*\s*$", line)
        if m:
            if current is not None:
                out[current] = "\n".join(buf).strip()
            current, buf = m.group(1).strip(), []
        elif current is not None:
            buf.append(line)
    if current is not None:
        out[current] = "\n".join(buf).strip()
    return out


def _norm(s):
    return re.sub(r"\s+", " ", s.replace("’", "'")).strip().lower()


def readiness_problems(markdown, cfg):
    """Liste des manques qui empêchent la story d'être prête (vide = prête)."""
    rules = cfg["story_ready"]
    secs = {_norm(k): v for k, v in sections(markdown).items()}
    problems = []
    for name in rules.get("required_sections", []):
        body = secs.get(_norm(name))
        if body is None:
            problems.append(f"section « {name} » absente")
        elif not body:
            problems.append(f"section « {name} » vide")
    ca = secs.get(_norm("Critères d'acceptation"), "")
    n = len(re.findall(r"^\s*[-*]\s+\[[ xX]\]\s+\S", ca, re.M))
    if n < rules.get("min_acceptance_criteria", 0):
        problems.append(f"{n} critère(s) d'acceptation, {rules['min_acceptance_criteria']} attendu(s) au minimum")
    low = markdown.lower()
    for p in rules.get("placeholders", []):
        if p.lower() in low:
            problems.append(f"texte à compléter (« {p} »)")
    return problems


def check_story_file(story_id, cfg, root=ROOT):
    path = root / f"docs/stories/{story_id}.md"
    if not path.exists():
        return [f"fichier docs/stories/{story_id}.md absent"]
    return readiness_problems(path.read_text(encoding="utf-8"), cfg)


def main(argv):
    cfg = load_config()
    ids = argv[1:]
    if ids == ["--all"]:
        ids = [k for k, (_, s) in backlog_index(load_backlog(cfg)).items() if s]
    bad = 0
    for sid in ids:
        probs = check_story_file(sid, cfg)
        print(f"{sid} : " + ("prête" if not probs else "NON prête : " + " ; ".join(probs)))
        bad += bool(probs)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
