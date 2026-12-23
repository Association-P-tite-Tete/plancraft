#!/usr/bin/env python3
"""Témoins du format de projet (S26.4).

    python3 scripts/checks/format_corpus.py check    # un témoin et un attendu par version
    python3 scripts/checks/format_corpus.py fields   # régénère tests/corpus/format/fields.json

`fields` lit, dans l'historique git (premiers parents), le schéma `docs/format/project.schema.json`
du dernier commit de chaque version et note les chemins JSON apparus avec elle. Seules les racines
sont gardées (un champ dont le parent apparaît dans la même version est couvert par ce parent).
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORPUS = ROOT / "tests" / "corpus" / "format"
VERSION_RE = re.compile(r"SCHEMA_VERSION: u32 = (\d+)")


def git(*args):
    return subprocess.run(
        ["git", "-C", str(ROOT), *args], check=True, capture_output=True, text=True
    ).stdout


def current_version():
    src = (ROOT / "crates" / "plancraft-model" / "src" / "format.rs").read_text(encoding="utf-8")
    return int(VERSION_RE.search(src).group(1))


def version_at(commit):
    try:
        out = git("grep", "-h", "SCHEMA_VERSION: u32 =", commit, "--", "crates/plancraft-model/src")
    except subprocess.CalledProcessError:
        return None
    m = VERSION_RE.search(out)
    return int(m.group(1)) if m else None


def last_commits():
    """Dernier commit de chaque version : sur origin/main pour les versions que main a dépassées
    ou que HEAD a dépassées depuis main (une branche a pu porter ce numéro avant d'être
    renumérotée), sinon sur HEAD (même règle que `dev corpus-format`)."""
    found = {}
    main = version_at("origin/main")
    head = version_at("HEAD")
    for ref, keep in (("origin/main", lambda v: v < main or v == main < head), ("HEAD", lambda v: True)):
        if main is None and ref != "HEAD":
            continue
        for c in git("rev-list", "--first-parent", ref).split():
            v = version_at(c)
            if v is not None and keep(v) and v not in found:
                found[v] = c
            if v == 1:
                break
    return found


def schema_paths(schema):
    defs = schema.get("$defs", {}) or schema.get("definitions", {})
    out = set()

    def walk(node, path, seen):
        if not isinstance(node, dict):
            return
        if "$ref" in node:
            name = node["$ref"].split("/")[-1]
            if name not in seen:
                walk(defs.get(name, {}), path, seen | {name})
        for key in ("anyOf", "oneOf", "allOf"):
            for sub in node.get(key, []):
                walk(sub, path, seen)
        for key, sub in node.get("properties", {}).items():
            p = f"{path}.{key}" if path else key
            out.add(p)
            walk(sub, p, seen)
        if isinstance(node.get("items"), dict):
            walk(node["items"], path + "[]", seen)
        if isinstance(node.get("additionalProperties"), dict):
            walk(node["additionalProperties"], path + "{}", seen)

    walk(schema, "", frozenset())
    return out


def parent(path):
    cut = max(path.rfind("."), 0)
    head = path[:cut]
    while head.endswith("[]") or head.endswith("{}"):
        head = head[:-2]
    return head


def fields():
    commits = last_commits()
    result = {}
    previous = set()
    for v in sorted(commits):
        raw = git("show", f"{commits[v]}:docs/format/project.schema.json")
        paths = schema_paths(json.loads(raw))
        added = paths - previous
        roots = sorted(p for p in added if parent(p) not in added)
        result[f"v{v:02d}"] = roots
        previous = paths
    path = CORPUS / "fields.json"
    exempt = json.loads(path.read_text(encoding="utf-8")).get("exempt", {}) if path.exists() else {}
    doc = {
        "description": "Chemins JSON apparus avec chaque version du format (racines seulement), "
        "lus dans le schéma publié du dernier commit de la version. Généré par "
        "scripts/checks/format_corpus.py fields ; `exempt` (écrit à la main, gardé) liste les "
        "champs qu'aucune commande n'écrit, avec la raison.",
        "versions": result,
        "exempt": exempt,
    }
    path.write_text(
        json.dumps(doc, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
    )
    print(f"fields.json : {len(result)} versions")


def check():
    current = current_version()
    missing = [
        f"témoin v{v:02d} manquant ({name})"
        for v in range(1, current + 1)
        for name in (f"v{v:02d}.plancraft", f"v{v:02d}.expected.json")
        if not (CORPUS / name).exists()
    ]
    for m in missing:
        print(m, file=sys.stderr)
    if not missing:
        print(f"{current} versions du format ont leur témoin")
    return 1 if missing else 0


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "check"
    if cmd == "fields":
        fields()
        sys.exit(0)
    sys.exit(check())
