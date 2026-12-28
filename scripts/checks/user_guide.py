"""Contrôle du guide utilisateur (S25.5).

- REQ-01 : `docs/user/sommaire.yaml` liste au moins 12 pages, toutes présentes dans `docs/user/fr/`.
- REQ-02 : chaque page française a sa page anglaise de même nom, et inversement.
- REQ-06 : chaque lien interne (`page.md`, `page.md#ancre`) mène à une page du guide et à un titre
  existant de cette page.
- REQ-07 : chaque nom de commande cité entre accents graves existe au catalogue
  `docs/commands.md`.
- REQ-08 : chaque page porte un en-tête `title`, `help_id` et `order` ; `help_id` est unique dans
  une langue et identique entre les deux versions d'une page.
- Interface : chaque balise `{{t:clé}}` existe dans le catalogue de la langue de la page.

Lancer : python3 scripts/checks/user_guide.py [dossier du guide]
"""
import pathlib
import re
import sys

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[2]
LANGS = ("fr", "en")
MIN_PAGES = 12
FRONT = re.compile(r"\A---\n(.*?)\n---\n", re.S)
LINK = re.compile(r"\]\(([^)\s]+)\)")
CODE = re.compile(r"`([a-z][a-z0-9_]*(?:\.[a-z0-9_]+)+)`")
TAG = re.compile(r"\{\{t:([a-z0-9_-]+)\}\}")
HEADING = re.compile(r"^#{1,6}\s+(.+?)\s*$", re.M)
COMMAND_ROW = re.compile(r"^\| `([a-z0-9_.]+)` \|", re.M)
FTL_KEY = re.compile(r"^([a-z][a-z0-9_-]*)\s*=", re.M)
# Noms entre accents graves qui ne sont pas des commandes : fichiers et formats.
NOT_COMMANDS = re.compile(r"\.(plancraft|md|json|yaml|png|pdf|svg|html|dxf|ifc|gltf|glb|obj)$")


def slug(text):
    """Ancre d'un titre, comme la calcule le site (minuscules, tirets)."""
    s = text.strip().lower()
    s = re.sub(r"[^\w\s-]", "", s)
    return re.sub(r"\s+", "-", s)


def commands(root):
    return set(COMMAND_ROW.findall((root / "docs/commands.md").read_text(encoding="utf-8")))


def ftl_keys(root, lang):
    keys = set()
    for f in (root / "crates/plancraft-i18n/locales" / lang).glob("*.ftl"):
        keys |= set(FTL_KEY.findall(f.read_text(encoding="utf-8")))
    return keys


def front(text):
    m = FRONT.match(text)
    if not m:
        return None, text
    return yaml.safe_load(m.group(1)) or {}, text[m.end():]


def check(guide, root=ROOT):
    """Erreurs du guide `guide` (dossier `docs/user`), une chaîne par erreur."""
    errors = []
    known = commands(root)
    toc = yaml.safe_load((guide / "sommaire.yaml").read_text(encoding="utf-8"))["pages"]
    if len(toc) < MIN_PAGES:
        errors.append(f"sommaire.yaml : {len(toc)} pages, au moins {MIN_PAGES} attendues (REQ-01)")
    names = {lang: {p.stem for p in (guide / lang).glob("*.md")} for lang in LANGS}
    for name in toc:
        if name not in names["fr"]:
            errors.append(f"sommaire.yaml : page absente fr/{name}.md (REQ-01)")
    for a, b in (("fr", "en"), ("en", "fr")):
        for name in sorted(names[a] - names[b]):
            errors.append(f"{a}/{name}.md : pas de page {b}/{name}.md (REQ-02)")
    help_ids = {}
    for lang in LANGS:
        keys = ftl_keys(root, lang)
        bodies = {}
        seen = {}
        for path in sorted((guide / lang).glob("*.md")):
            where = f"{lang}/{path.name}"
            meta, body = front(path.read_text(encoding="utf-8"))
            bodies[path.stem] = body
            if meta is None:
                errors.append(f"{where} : en-tête absent (REQ-08)")
                continue
            for field in ("title", "help_id", "order"):
                if field not in meta:
                    errors.append(f"{where} : champ « {field} » absent de l'en-tête (REQ-08)")
            hid = meta.get("help_id")
            if hid:
                if hid in seen:
                    errors.append(f"{where} : help_id « {hid} » déjà pris par {seen[hid]} (REQ-08)")
                seen[hid] = where
                other = help_ids.setdefault(path.stem, hid)
                if other != hid:
                    errors.append(f"{where} : help_id « {hid} » différent de l'autre langue « {other} » (REQ-08)")
            for name in CODE.findall(body):
                if not NOT_COMMANDS.search(name) and name not in known:
                    errors.append(f"{where} : commande inconnue `{name}` (REQ-07)")
            for key in TAG.findall(body):
                if key not in keys:
                    errors.append(f"{where} : clé d'interface inconnue {{{{t:{key}}}}}")
        anchors = {n: {slug(h) for h in HEADING.findall(b)} for n, b in bodies.items()}
        for name, body in bodies.items():
            for target in LINK.findall(body):
                if re.match(r"[a-z]+:", target) or target.startswith("/"):
                    continue
                page, _, anchor = target.partition("#")
                stem = page[:-3] if page.endswith(".md") else page
                if page and stem not in bodies:
                    errors.append(f"{lang}/{name}.md : lien vers une page absente « {target} » (REQ-06)")
                elif anchor and anchor not in anchors.get(stem or name, set()):
                    errors.append(f"{lang}/{name}.md : ancre absente « {target} » (REQ-06)")
    return errors


def main(argv):
    guide = pathlib.Path(argv[1]) if len(argv) > 1 else ROOT / "docs/user"
    errors = check(guide)
    for e in errors:
        print(f"::error::{e}")
    if errors:
        return 1
    print("guide utilisateur : pages appariées, en-têtes, liens et commandes vérifiés")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
