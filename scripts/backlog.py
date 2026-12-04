#!/usr/bin/env python3
"""Génère docs/epics/, docs/stories/ et (option --github) les tickets GitHub depuis docs/backlog.yaml.

Usage :
  python3 scripts/backlog.py docs            # régénère les fichiers Markdown
  python3 scripts/backlog.py github [--dry]  # crée étiquettes, épiques et stories (idempotent, via gh api)
"""
import json, pathlib, subprocess, sys, yaml

ROOT = pathlib.Path(__file__).resolve().parent.parent
REPO = "Association-P-tite-Tete/plancraft"
B = yaml.safe_load((ROOT / "docs/backlog.yaml").read_text())
LABELS = {"epic": "5319e7", "story": "0e8a16", "mvp": "d93f0b", "v1": "fbca04", "v2": "c5def5",
          "mode-simple": "bfd4f2", "mode-avance": "1d76db", "ready": "0e8a16", "clean-room": "000000",
          "needs-triage": "e99695", "duplicate": "cfd3d7", "backlog-report": "006b75"}


def story_body(e, s, epic_ref="") -> str:
    ca = "\n".join(f"- [ ] {c}" for c in s.get("ca", []))
    return (f"**Épique** : {epic_ref or e['id']} — {e['titre']}\n\n"
            f"**Priorité** : {s['priorite']} · **Mode** : {s['mode']}\n\n"
            f"### Critères d'acceptation\n{ca}\n\n"
            f"### Exigences communes\n- [ ] Exposé en commande (CLI + MCP), annulable, testé\n"
            f"- [ ] Clean-room : sources publiques uniquement, citées dans la PR\n\n"
            f"Spécification : `docs/stories/{s['id']}.md`")


def docs():
    (ROOT / "docs/epics").mkdir(exist_ok=True); (ROOT / "docs/stories").mkdir(exist_ok=True)
    idx = ["# Épiques\n"]
    for e in B["epics"]:
        lines = [f"# {e['id']} — {e['titre']}\n", e["but"] + "\n", "| Story | Titre | Priorité | Mode |", "|---|---|---|---|"]
        for s in e["stories"]:
            lines.append(f"| [{s['id']}](../stories/{s['id']}.md) | {s['titre']} | {s['priorite']} | {s['mode']} |")
            (ROOT / f"docs/stories/{s['id']}.md").write_text(f"# {s['id']} — {s['titre']}\n\n" + story_body(e, s) + "\n")
        (ROOT / f"docs/epics/{e['id']}.md").write_text("\n".join(lines) + "\n")
        idx.append(f"- [{e['id']} — {e['titre']}]({e['id']}.md) ({len(e['stories'])} stories)")
    (ROOT / "docs/epics/README.md").write_text("\n".join(idx) + "\n")
    print("docs générés")


def gh(*args, data=None):
    cmd = ["gh", "api", *args]
    r = subprocess.run(cmd, input=json.dumps(data) if data else None, capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(r.stderr)
    return json.loads(r.stdout or "null")


def github(dry=False):
    existing = {}
    page = 1
    while True:
        items = gh(f"repos/{REPO}/issues?state=all&per_page=100&page={page}")
        if not items: break
        for i in items: existing[i["title"].split(" ")[0]] = i["number"]
        page += 1
    for name, color in LABELS.items():
        if not dry:
            subprocess.run(["gh", "api", f"repos/{REPO}/labels", "-f", f"name={name}", "-f", f"color={color}"], capture_output=True)
    for e in B["epics"]:
        title = f"{e['id']} {e['titre']}"
        if e["id"] in existing:
            num = existing[e["id"]]
        else:
            body = e["but"] + "\n\n" + "\n".join(f"- [ ] {s['id']} {s['titre']}" for s in e["stories"])
            print("épique", title)
            num = None if dry else gh(f"repos/{REPO}/issues", "--input", "-", data={"title": title, "body": body, "labels": ["epic"]})["number"]
        for s in e["stories"]:
            if s["id"] in existing: continue
            labels = ["story", s["priorite"]] + ([f"mode-{s['mode']}"] if s["mode"] != "tous" else [])
            print("  story", s["id"], s["titre"])
            if not dry:
                gh(f"repos/{REPO}/issues", "--input", "-", data={"title": f"{s['id']} {s['titre']}", "body": story_body(e, s, f"#{num}"), "labels": labels})


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "docs"
    docs() if cmd == "docs" else github("--dry" in sys.argv)
