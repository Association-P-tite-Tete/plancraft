#!/usr/bin/env python3
"""Contrôle des panneaux déclarés (S24.2).

- REQ-01 : `data/ui/panels.json` suit son schéma (champs, emplacement, mode, identifiants
  uniques) ; chaque icône existe dans `assets/icons/manifest.json` ; chaque panneau a son nom
  traduit (`panel-<id>-name`) en français et en anglais.
- REQ-03 : chaque composant déclaré a son entrée dans `apps/shared/ui/panels/registry.js`, et le
  fichier importé existe.
- S25.4/REQ-05 : chaque panneau porte un `help_id` qui existe dans le guide utilisateur
  (`docs/user/<langue>/*.md`, en-tête `help_id`), en français et en anglais.

Sortie : une ligne `::error` par défaut (annotation GitHub), code 1 s'il y en a.
"""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
PANELS = "data/ui/panels.json"
REGISTRY = "apps/shared/ui/panels/registry.js"
MANIFEST = "assets/icons/manifest.json"
LOCALES = ("fr", "en")
SLOTS = {"left", "right", "bottom"}
MODES = {"simple", "advanced"}
FIELDS = {"id", "component", "icon", "slot", "mode", "open", "refresh", "help_id"}
GUIDE = "docs/user"
HELP_ID = re.compile(r"^help_id:\s*(\S+)\s*$", re.M)
REQUIRED = FIELDS - {"open"}
ENTRY = re.compile(r"^\s*([a-z][a-z0-9_]*)\s*:\s*\(\)\s*=>\s*import\(\s*\"([^\"]+)\"\s*\)", re.M)
ID = re.compile(r"^[a-z][a-z0-9_]*$")


def guide_ids(root, lang):
    """`help_id` des pages du guide d'une langue."""
    ids = set()
    for f in (root / GUIDE / lang).glob("*.md"):
        ids.update(HELP_ID.findall(f.read_text(encoding="utf-8")))
    return ids


def registry(root):
    """Composants enregistrés : clé → chemin importé, relatif au registre."""
    text = (root / REGISTRY).read_text(encoding="utf-8")
    return dict(ENTRY.findall(text))


def ftl_keys(root, lang):
    keys = set()
    for f in (root / "crates/plancraft-i18n/locales" / lang).glob("*.ftl"):
        for line in f.read_text(encoding="utf-8").splitlines():
            m = re.match(r"^([a-z][a-z0-9-]*) = ", line)
            if m:
                keys.add(m.group(1))
    return keys


def check(root):
    errors = []
    try:
        data = json.loads((root / PANELS).read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        return [f"{PANELS} : illisible ({e})"]
    panels = data.get("panels")
    if not isinstance(panels, list):
        return [f"{PANELS} : tableau `panels` attendu"]
    icons = {i["id"] for i in json.loads((root / MANIFEST).read_text(encoding="utf-8"))["icons"]}
    components = registry(root)
    keys = {lang: ftl_keys(root, lang) for lang in LOCALES}
    guides = {lang: guide_ids(root, lang) for lang in LOCALES}
    seen = set()
    for i, p in enumerate(panels):
        where = f"{PANELS} : panneau {p.get('id', i)}"
        if not isinstance(p, dict):
            errors.append(f"{where} : objet attendu")
            continue
        for f in sorted(REQUIRED - p.keys()):
            errors.append(f"{where} : champ `{f}` manquant")
        for f in sorted(p.keys() - FIELDS):
            errors.append(f"{where} : champ `{f}` inconnu")
        pid = p.get("id", "")
        if not ID.match(str(pid)):
            errors.append(f"{where} : identifiant invalide")
        if pid in seen:
            errors.append(f"{where} : identifiant en double")
        seen.add(pid)
        if p.get("slot") not in SLOTS:
            errors.append(f"{where} : emplacement `{p.get('slot')}` inconnu ({', '.join(sorted(SLOTS))})")
        if p.get("mode") not in MODES:
            errors.append(f"{where} : mode `{p.get('mode')}` inconnu")
        if "icon" in p and p["icon"] not in icons:
            errors.append(f"{where} : icône `{p['icon']}` absente de {MANIFEST}")
        refresh = p.get("refresh", [])
        if not isinstance(refresh, list) or not all(isinstance(c, str) for c in refresh):
            errors.append(f"{where} : `refresh` doit lister des commandes")
        component = p.get("component")
        if component is not None:
            path = components.get(component)
            if path is None:
                errors.append(f"{where} : composant `{component}` absent de {REGISTRY}")
            elif not ((root / REGISTRY).parent / path).resolve().is_file():
                errors.append(f"{where} : fichier {path} du composant `{component}` introuvable")
        help_id = p.get("help_id")
        if help_id is not None:
            for lang in LOCALES:
                if help_id not in guides[lang]:
                    errors.append(f"{where} : help_id `{help_id}` absent du guide `{lang}` ({GUIDE})")
        key = f"panel-{str(pid).replace('_', '-')}-name"
        for lang in LOCALES:
            if key not in keys[lang]:
                errors.append(f"{where} : clé `{key}` absente des textes `{lang}`")
    for component in sorted(set(components) - {p.get("component") for p in panels if isinstance(p, dict)}):
        errors.append(f"{REGISTRY} : composant `{component}` enregistré sans panneau déclaré")
    return errors


def main():
    errors = check(ROOT)
    for e in errors:
        print(f"::error ::{e}")
    if not errors:
        print("panneaux déclarés : cohérents avec le registre des composants")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
