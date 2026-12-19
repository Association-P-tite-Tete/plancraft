"""Veille réglementaire (S18.8) : règles à revérifier et journal des changements de règles.

Deux usages :

- ``python3 scripts/rules_watch.py alert [--dry] [--today AAAA-MM-JJ]`` : tâche planifiée mensuelle
  (.github/workflows/rules-watch.yml). Liste les versions de règles en vigueur vérifiées depuis plus
  de 12 mois et ouvre ou met à jour UN ticket d'alerte (étiquette ``rules-watch``). Elle n'écrit
  que des tickets, jamais les fichiers de règles.
- ``python3 scripts/rules_watch.py changelog --base SHA [--head SHA]`` : contrôle de PR. Si un
  fichier de règles (``data/rules/<pays>/*.json``) change, la PR doit ajouter une entrée à
  ``docs/rules-changelog.md`` qui cite l'identifiant de chaque règle modifiée.
"""
import argparse
import datetime as dt
import json
import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
RULES_DIR = "data/rules"
CHANGELOG = "docs/rules-changelog.md"
LABEL = "rules-watch"
TITLE = "Veille réglementaire : règles à revérifier"
MARKER = "<!-- plancraft:rules-watch -->"
MAX_MONTHS = 12

# Fichiers de data/rules/ qui ne portent pas de règles.
NOT_RULES = {"schema.json", "pack.schema.json", "pack.json"}


def months_ago(today, months):
    """Même jour, ``months`` mois plus tôt (borné à la fin du mois)."""
    y, m = divmod(today.year * 12 + today.month - 1 - months, 12)
    m += 1
    for day in (today.day, 30, 29, 28):
        try:
            return dt.date(y, m, day)
        except ValueError:
            continue
    raise ValueError(today)


def rule_files(root=ROOT):
    base = pathlib.Path(root) / RULES_DIR
    return sorted(p for p in base.glob("*/*.json") if p.name not in NOT_RULES)


def is_rule_file(path):
    parts = path.split("/")
    return (len(parts) == 4 and path.startswith(RULES_DIR + "/") and path.endswith(".json")
            and parts[-1] not in NOT_RULES)


def in_force(version, today):
    start = dt.date.fromisoformat(version["valid_from"])
    end = version.get("valid_until")
    return start <= today and (end is None or today < dt.date.fromisoformat(end))


def stale_rules(today, root=ROOT, months=MAX_MONTHS):
    """Versions en vigueur, vérifiées, dont la vérification date de plus de ``months`` mois."""
    limit = months_ago(today, months)
    out = []
    for f in rule_files(root):
        rel = f.relative_to(root).as_posix()
        for rule in json.loads(f.read_text(encoding="utf-8")).get("rules", []):
            for v in rule.get("versions", []):
                if v.get("status") != "verified" or not v.get("verified_on") or not in_force(v, today):
                    continue
                on = dt.date.fromisoformat(v["verified_on"])
                if on < limit:
                    src = v.get("source", {})
                    out.append({"file": rel, "id": rule["id"], "valid_from": v["valid_from"],
                                "verified_on": v["verified_on"], "verified_by": v.get("verified_by", ""),
                                "article": src.get("article", ""), "text": src.get("text", ""),
                                "url": src.get("url", "")})
    return sorted(out, key=lambda r: (r["verified_on"], r["id"]))


def render(stale, today):
    lines = [MARKER, f"# {TITLE}", "",
             f"Relevé du {today.isoformat()} : versions en vigueur vérifiées depuis plus de "
             f"{MAX_MONTHS} mois. Les relire sur le texte officiel, puis mettre à jour `verified_on` "
             f"et `verified_by` (et une nouvelle version si le texte a changé), avec une entrée dans "
             f"`{CHANGELOG}`.", ""]
    if not stale:
        lines.append("Aucune règle à revérifier.")
        return "\n".join(lines) + "\n"
    lines += ["| Règle | Version du | Vérifiée le | Par | Source | Fichier |",
              "| --- | --- | --- | --- | --- | --- |"]
    for r in stale:
        src = " ".join(x for x in (r["text"], r["article"]) if x)
        if r["url"]:
            src = f"[{src or 'texte'}]({r['url']})"
        lines.append(f"| `{r['id']}` | {r['valid_from']} | {r['verified_on']} | {r['verified_by']} | "
                     f"{src} | `{r['file']}` |")
    return "\n".join(lines) + "\n"


def _labels(issue):
    return {lb["name"] if isinstance(lb, dict) else lb for lb in issue.get("labels", [])}


def sync_issue(stale, body, issues, api):
    """Ouvre, met à jour ou ferme le ticket d'alerte. Un seul ticket (REQ-04) : le plus ancien
    ticket étiqueté ``rules-watch`` est réutilisé, rouvert si des règles sont à revérifier.
    Renvoie l'action faite (``created``, ``updated``, ``closed``, ``none``)."""
    mine = sorted((i for i in issues if LABEL in _labels(i) and not i.get("pull_request")),
                  key=lambda i: (i.get("state") != "open", i["number"]))
    if mine:
        i = mine[0]
        state = "open" if stale else "closed"
        if i.get("state") == "closed" and not stale:
            return "none"
        if i.get("body") == body and i.get("state") == state:
            return "none"
        api(f"issues/{i['number']}", "PATCH", {"body": body, "state": state, "title": TITLE})
        return "updated" if stale else "closed"
    if not stale:
        return "none"
    api("issues", "POST", {"title": TITLE, "body": body, "labels": [LABEL]})
    return "created"


def gh_api(repo):
    def call(path, method="GET", data=None):
        cmd = ["gh", "api", "-X", method, f"repos/{repo}/{path}"]
        if data is not None:
            cmd += ["--input", "-"]
        r = subprocess.run(cmd, input=json.dumps(data) if data is not None else None,
                           capture_output=True, text=True)
        if r.returncode:
            raise RuntimeError(f"gh api {method} {path} : {r.stderr.strip()}")
        return json.loads(r.stdout) if r.stdout.strip() else None
    return call


def list_issues(api):
    page, out = 1, []
    while True:
        items = api(f"issues?state=all&labels={LABEL}&per_page=100&page={page}") or []
        out += items
        if len(items) < 100:
            return out
        page += 1


# --- Journal des changements de règles (REQ-02) ---

def rule_ids(text):
    try:
        data = json.loads(text) if text else {}
    except json.JSONDecodeError:
        return {}
    return {r["id"]: json.dumps(r, sort_keys=True) for r in data.get("rules", []) if "id" in r}


def changed_rule_ids(old_text, new_text):
    """Identifiants des règles ajoutées, retirées ou modifiées entre deux versions d'un fichier."""
    old, new = rule_ids(old_text), rule_ids(new_text)
    return sorted(k for k in old.keys() | new.keys() if old.get(k) != new.get(k))


def check_changelog(changes, added_lines):
    """``changes`` : {fichier: [ids modifiés]} ; ``added_lines`` : lignes ajoutées au journal.
    Renvoie la liste des erreurs (vide si le journal est à jour)."""
    if not changes:
        return []
    if not any(line.strip() for line in added_lines):
        files = ", ".join(sorted(changes))
        return [f"fichier(s) de règles modifié(s) ({files}) sans entrée dans {CHANGELOG}"]
    added = "\n".join(added_lines)
    missing = sorted({i for ids in changes.values() for i in ids
                      if not re.search(rf"(?<![\w.]){re.escape(i)}(?![\w])", added)})
    if missing:
        return [f"l'entrée de {CHANGELOG} ne cite pas : " + ", ".join(missing)]
    return []


def git(*args, root=ROOT):
    r = subprocess.run(["git", *args], cwd=root, capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else ""


def collect(base, head, root=ROOT):
    names = git("diff", "--name-only", f"{base}...{head}", root=root).split()
    changes = {}
    for path in names:
        if not is_rule_file(path):
            continue
        ids = changed_rule_ids(git("show", f"{base}:{path}", root=root),
                               git("show", f"{head}:{path}", root=root))
        changes[path] = ids
    diff = git("diff", "-U0", f"{base}...{head}", "--", CHANGELOG, root=root)
    added = [line[1:] for line in diff.splitlines() if line.startswith("+") and not line.startswith("+++")]
    return changes, added


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("alert")
    a.add_argument("--dry", action="store_true")
    a.add_argument("--today")
    c = sub.add_parser("changelog")
    c.add_argument("--base", required=True)
    c.add_argument("--head", default="HEAD")
    args = ap.parse_args(argv)

    if args.cmd == "alert":
        today = dt.date.fromisoformat(args.today) if args.today else dt.date.today()
        stale = stale_rules(today)
        body = render(stale, today)
        print(body)
        summary = os.environ.get("GITHUB_STEP_SUMMARY")
        if summary:
            with open(summary, "a", encoding="utf-8") as fh:
                fh.write(body + "\n")
        if args.dry:
            return 0
        api = gh_api(os.environ.get("GITHUB_REPOSITORY", "Association-P-tite-Tete/plancraft"))
        print("ticket :", sync_issue(stale, body, list_issues(api), api))
        return 0

    changes, added = collect(args.base, args.head)
    errors = check_changelog(changes, added)
    for e in errors:
        print(f"::error title=Journal des règles::{e}")
    if not errors:
        print("Journal des règles : à jour" if changes else "Journal des règles : aucun fichier de règles modifié")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
