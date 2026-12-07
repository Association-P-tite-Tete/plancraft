#!/usr/bin/env python3
"""Backlog PlanCraft : docs/backlog.yaml -> docs/epics/, docs/stories/, contrôle des stories, tickets GitHub.

Usage :
  python3 scripts/backlog.py docs                  # régénère épiques et ébauches de stories
  python3 scripts/backlog.py check [ID ...]        # contrôle les stories affinées (DoR), code de sortie 1 si erreur
  python3 scripts/backlog.py github [--dry]        # crée étiquettes, épiques et stories manquants (via gh api)
  python3 scripts/backlog.py github --sync-ready [--dry]  # pose ou retire l'étiquette `ready` selon les fichiers
  python3 scripts/backlog.py github --update [--dry]      # met à jour titre et corps des tickets dont le backlog a changé

Une story affinée est un fichier docs/stories/<id>.md qui commence par un en-tête YAML (---) :
`docs` ne la réécrit jamais. Gabarit et règles : docs/stories/README.md.
Tous les appels à GitHub passent par gh() : les tests (scripts/tests/test_backlog.py) la remplacent.
"""
import json, pathlib, re, subprocess, sys, yaml

ROOT = pathlib.Path(__file__).resolve().parent.parent
REPO = "Association-P-tite-Tete/plancraft"
B = yaml.safe_load((ROOT / "docs/backlog.yaml").read_text())
LABELS = {"epic": "5319e7", "story": "0e8a16", "mvp": "d93f0b", "v1": "fbca04", "v2": "c5def5",
          "mode-simple": "bfd4f2", "mode-avance": "1d76db", "ready": "0e8a16", "clean-room": "000000",
          "needs-triage": "e99695", "duplicate": "cfd3d7", "backlog-report": "006b75"}
STORIES = ROOT / "docs/stories"

REQUIRED_KEYS = ["id", "type", "title", "parent", "priority", "mode", "ticket", "risk", "after",
                 "invariants", "commands", "context", "refined", "arch_validated", "hitl"]
REQUIRED_SECTIONS = ["Récit", "Critères d'acceptation", "Invariants et limites", "Contrat des commandes",
                     "Vérification", "Règles et normes", "Interface", "Guide d'implémentation",
                     "Références", "Notes"]
REQ_RE = re.compile(r"^- \*\*(REQ-\d{2})\b[^*]*\*\*\s*(.*)$")
MAX_WORDS = 30  # EARS : viser 25 mots ; au-delà de 30 c'est une erreur


def all_stories():
    return {s["id"]: (e, s) for e in B["epics"] for s in e["stories"]}


def read_story(sid):
    """Renvoie (en-tête, corps) ou (None, texte) pour une ébauche générée."""
    p = STORIES / f"{sid}.md"
    if not p.exists():
        return None, ""
    text = p.read_text()
    if not text.startswith("---\n"):
        return None, text
    _, head, body = text.split("---\n", 2)
    return yaml.safe_load(head) or {}, body


def state(sid):
    fm, body = read_story(sid)
    if fm is None:
        return "ébauche"
    if fm.get("refined") and not re.search(r"^- Inconnu\s?:", body, re.M):
        return "prête"
    return "à affiner"


def story_body(e, s, epic_ref="") -> str:
    ca = "\n".join(f"- [ ] {c}" for c in s.get("ca", []))
    return (f"**Épique** : {epic_ref or e['id']} — {e['titre']}\n\n"
            f"**Priorité** : {s['priorite']} · **Mode** : {s['mode']}\n\n"
            f"### Critères d'acceptation\n{ca}\n\n"
            f"### Exigences communes\n- [ ] Exposé en commande (CLI + MCP), annulable, testé\n"
            f"- [ ] Clean-room : sources publiques uniquement, citées dans la PR\n\n"
            f"Spécification : `docs/stories/{s['id']}.md`")


def docs():
    (ROOT / "docs/epics").mkdir(exist_ok=True); STORIES.mkdir(exist_ok=True)
    idx = ["# Épiques\n"]
    for e in B["epics"]:
        lines = [f"# {e['id']} — {e['titre']}\n", e["but"] + "\n",
                 "| Story | Titre | Priorité | Mode | État |", "|---|---|---|---|---|"]
        for s in e["stories"]:
            fm, _ = read_story(s["id"])
            if fm is None:  # ébauche : régénérée ; story affinée : jamais touchée
                (STORIES / f"{s['id']}.md").write_text(f"# {s['id']} — {s['titre']}\n\n" + story_body(e, s) + "\n")
            lines.append(f"| [{s['id']}](../stories/{s['id']}.md) | {s['titre']} | {s['priorite']} | {s['mode']} | {state(s['id'])} |")
        (ROOT / f"docs/epics/{e['id']}.md").write_text("\n".join(lines) + "\n")
        idx.append(f"- [{e['id']} — {e['titre']}]({e['id']}.md) ({len(e['stories'])} stories)")
    (ROOT / "docs/epics/README.md").write_text("\n".join(idx) + "\n")
    print("docs générés")


def sections(body):
    """Titres ## et leur contenu (sans commentaires HTML)."""
    out, cur = {}, None
    for line in re.sub(r"<!--.*?-->", "", body, flags=re.S).splitlines():
        m = re.match(r"^## (.+?)\s*$", line)
        if m:
            cur = m.group(1); out[cur] = []
        elif cur:
            out[cur].append(line)
    return {k: "\n".join(v).strip() for k, v in out.items()}


def check_story(sid, known, invariants):
    errs, warns = [], []
    fm, body = read_story(sid)
    if fm is None:
        return [], []  # ébauche : rien à contrôler
    e, s = known[sid]
    for k in REQUIRED_KEYS:
        if k not in fm:
            errs.append(f"clé d'en-tête manquante : {k}")
    if fm.get("id") != sid: errs.append(f"id {fm.get('id')} différent du nom de fichier")
    if fm.get("parent") != e["id"]: errs.append(f"parent {fm.get('parent')} ≠ épique {e['id']} du backlog")
    if fm.get("priority") != s["priorite"]: errs.append(f"priority {fm.get('priority')} ≠ backlog {s['priorite']}")
    if fm.get("mode") != s["mode"]: errs.append(f"mode {fm.get('mode')} ≠ backlog {s['mode']}")
    if fm.get("title") != s["titre"]: warns.append("titre différent du backlog")
    if fm.get("risk") not in ("low", "medium", "high"): errs.append("risk doit valoir low, medium ou high")
    for a in fm.get("after") or []:
        if a not in known: errs.append(f"prérequis inconnu du backlog : {a}")
        if a == sid: errs.append("une story ne peut pas dépendre d'elle-même")
    for i in fm.get("invariants") or []:
        if i not in invariants: errs.append(f"invariant inconnu : {i}")
    for c in fm.get("context") or []:
        if not (ROOT / c).exists(): errs.append(f"chemin de context introuvable : {c}")
    secs = sections(body)
    for name in REQUIRED_SECTIONS:
        if name not in secs: errs.append(f"section manquante : ## {name}")
        elif not secs[name]: errs.append(f"section vide : ## {name}")
    reqs = []
    for line in secs.get("Critères d'acceptation", "").splitlines():
        m = REQ_RE.match(line)
        if not m:
            continue
        rid, text = m.groups(); reqs.append(rid)
        n = len(re.findall(r"\bdoit\b", text))
        if n != 1: errs.append(f"{rid} : {n} « doit » (une seule obligation par ligne)")
        if len(text.split()) > MAX_WORDS: warns.append(f"{rid} : {len(text.split())} mots (viser 25)")
    if not reqs: errs.append("aucun critère REQ-nn")
    if len(reqs) != len(set(reqs)): errs.append("identifiants REQ en double")
    verif = secs.get("Vérification", "")
    for rid in reqs:
        if rid not in verif: errs.append(f"{rid} absent du tableau de Vérification")
    if fm.get("refined"):
        if re.search(r"^- Inconnu\s?:", secs.get("Notes", ""), re.M):
            errs.append("refined: true alors qu'un « Inconnu : » reste dans Notes")
        if not re.search(r"^Vérifier\s?:", verif, re.M):
            errs.append("refined: true sans ligne « Vérifier : »")
    if re.search(r"\b(TODO|TBD)\b|À compléter", body): errs.append("texte provisoire (TODO, TBD, À compléter)")
    return errs, warns


def check(ids):
    known = all_stories()
    invariants = set(re.findall(r"\*\*(INV-\d+)\b", (ROOT / "docs/invariants.md").read_text()))
    targets = ids or sorted(known)
    bad = 0
    for sid in targets:
        if sid not in known:
            print(f"{sid} : absente de docs/backlog.yaml"); bad += 1; continue
        errs, warns = check_story(sid, known, invariants)
        for w in warns: print(f"{sid} : avertissement : {w}")
        for x in errs: print(f"{sid} : ERREUR : {x}")
        bad += bool(errs)
    refined = [s for s in targets if s in known and read_story(s)[0] is not None]
    print(f"{len(refined)} stories affinées contrôlées, {bad} en erreur")
    sys.exit(1 if bad else 0)


def gh(*args, data=None):
    """Appel REST `gh api` ; data est envoyé en JSON sur l'entrée standard (avec « --input - »)."""
    cmd = ["gh", "api", *args]
    r = subprocess.run(cmd, input=json.dumps(data) if data else None, capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(r.stderr)
    return json.loads(r.stdout or "null")


def issue_title(item):
    return f"{item['id']} {item['titre']}"


def checked(body):
    """Textes des cases cochées d'un corps de ticket (« - [x] texte »)."""
    return {m.group(1).strip() for m in re.finditer(r"^- \[[xX]\] (.+)$", body or "", re.M)}


def keep_checked(body, old_body):
    """Recoche dans le nouveau corps les cases déjà cochées sur GitHub (même texte)."""
    done = checked(old_body)
    return re.sub(r"^- \[ \] (.+)$", lambda m: f"- [x] {m.group(1)}" if m.group(1).strip() in done else m.group(0),
                  body, flags=re.M)


def split_footer(body):
    """Sépare la partie générée d'un corps de ticket d'un pied ajouté ensuite (après une ligne « --- »)."""
    body = (body or "").replace("\r\n", "\n")
    m = re.search(r"\n---\n", body)
    return (body[:m.start()], body[m.start():]) if m else (body, "")


def unchecked(body):
    return re.sub(r"^- \[[xX]\] ", "- [ ] ", split_footer(body)[0], flags=re.M).strip()


def existing_issues():
    existing, page = {}, 1
    while True:
        items = gh(f"repos/{REPO}/issues?state=all&per_page=100&page={page}")
        if not items: break
        for i in items:
            if "pull_request" not in i:
                existing[i["title"].split(" ")[0]] = i
        page += 1
    return existing


def sync_ready(dry=False):
    """Étiquette `ready` = story affinée sans « Inconnu : ». Ne touche ni titre ni corps."""
    existing = existing_issues()
    for sid in sorted(all_stories()):
        issue = existing.get(sid)
        if not issue or issue["state"] != "open":
            continue
        has = any(l["name"] == "ready" for l in issue["labels"])
        want = state(sid) == "prête"
        if want and not has:
            print("ready +", sid, f"#{issue['number']}")
            if not dry: gh(f"repos/{REPO}/issues/{issue['number']}/labels", "--input", "-", data={"labels": ["ready"]})
        elif has and not want:
            print("ready -", sid, f"#{issue['number']}")
            if not dry: gh("-X", "DELETE", f"repos/{REPO}/issues/{issue['number']}/labels/ready")


def update(dry=False):
    """Met à jour titre et corps des tickets ouverts dont le backlog a changé (cases cochées conservées)."""
    issues = existing_issues()
    for e in B["epics"]:
        epic = issues.get(e["id"])
        if epic and epic["state"] == "open" and epic["title"] != issue_title(e):
            print("titre épique", f"#{epic['number']}", issue_title(e))
            if not dry:
                gh("-X", "PATCH", f"repos/{REPO}/issues/{epic['number']}", "--input", "-",
                   data={"title": issue_title(e)})
        ref = f"#{epic['number']}" if epic else ""
        for s in e["stories"]:
            issue = issues.get(s["id"])
            if not issue or issue["state"] != "open":
                continue
            body = story_body(e, s, ref)
            patch = {}
            if issue["title"] != issue_title(s):
                patch["title"] = issue_title(s)
            if unchecked(issue.get("body")) != unchecked(body):
                patch["body"] = keep_checked(body, issue.get("body")) + split_footer(issue.get("body"))[1]
            if patch:
                print("mise à jour", s["id"], f"#{issue['number']}", "+".join(sorted(patch)))
                if not dry:
                    gh("-X", "PATCH", f"repos/{REPO}/issues/{issue['number']}", "--input", "-", data=patch)


def github(dry=False):
    existing = {k: v["number"] for k, v in existing_issues().items()}
    labels = {l["name"] for l in gh(f"repos/{REPO}/labels?per_page=100")} if not dry else set(LABELS)
    for name, color in LABELS.items():
        if name not in labels:
            print("étiquette", name)
            if not dry:
                gh(f"repos/{REPO}/labels", "--input", "-", data={"name": name, "color": color})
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
    args = [a for a in sys.argv[2:] if not a.startswith("--")]
    if cmd == "docs":
        docs()
    elif cmd == "check":
        check(args)
    elif cmd == "github" and "--sync-ready" in sys.argv:
        sync_ready("--dry" in sys.argv)
    elif cmd == "github" and "--update" in sys.argv:
        update("--dry" in sys.argv)
    elif cmd == "github":
        github("--dry" in sys.argv)
    else:
        sys.exit(__doc__)
