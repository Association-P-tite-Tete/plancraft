#!/usr/bin/env python3
"""Contrôle des jetons de design (S14.7).

- REQ-01 : un seul fichier de jetons, `design/tokens.json` ; aucune couleur de métier écrite en dur
  dans `apps/` (les interfaces lisent les variables générées).
- REQ-03 : les couleurs claires des métiers et de la sélection sont celles publiées dans
  `assets/icons/README.md`.
- REQ-04 : chaque paire texte / fond déclarée dans `contrast` tient son contraste minimal (WCAG
  2.x), en thème clair et en thème sombre ; un échec nomme le jeton.
- S24.25/REQ-09 : les styles de l'interface tirent couleurs et arrondis des variables générées.
- REQ-05 : chaque police est embarquée avec sa licence ; aucune adresse réseau dans les styles.

Sortie : une ligne `::error` par défaut (annotation GitHub), code 1 s'il y en a.
"""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
TOKENS = "design/tokens.json"
THEMES = ("light", "dark")
# Libellés du tableau « Couleurs des métiers » de assets/icons/README.md → jetons.
README_NAMES = {
    "Structure": "trade.structure",
    "Ouvertures": "trade.openings",
    "Pièces et surfaces": "trade.rooms",
    "Électricité": "trade.electricity",
    "Eau": "trade.water",
    "Chauffage et ventilation": "trade.hvac",
    "Cuisine et bains": "trade.kitchen_bath",
    "Toiture": "trade.roof",
    "Cotation et vues": "trade.dimensions",
    "Mise en page": "trade.layout",
    "Terrain": "trade.site",
    "Sélection (réservée à l'application)": "selection",
}
SKIP_DIRS = {"node_modules", "dist", "target", "target-desktop", "gen"}
STYLE_SUFFIXES = {".svelte", ".css", ".js", ".html", ".rs", ".ts"}
HEX = re.compile(r"#[0-9a-fA-F]{6}\b")


def load(root):
    return json.loads((root / TOKENS).read_text(encoding="utf-8"))


def colors(tokens):
    """Jetons de couleur à plat : `trade.water` → {light, dark}."""
    out = {}

    def walk(node, path):
        if isinstance(node, dict) and set(node) == set(THEMES):
            out[".".join(path)] = node
            return
        if isinstance(node, dict):
            for k, v in node.items():
                if k in ("contrast", "font", "radius", "space", "version") or k.startswith("$"):
                    continue
                walk(v, path + [k])

    walk(tokens, [])
    return out


def luminance(hex_color):
    h = hex_color.lstrip("#")
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    c = [x / 12.92 if x <= 0.03928 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def contrast(a, b):
    hi, lo = sorted((luminance(a), luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def check_contrast(tokens):
    errors = []
    cs = colors(tokens)
    for rule in tokens.get("contrast", []):
        pattern = rule["text"]
        if pattern.endswith(".*"):
            names = sorted(n for n in cs if n.startswith(pattern[:-1]))
        else:
            names = [pattern]
        for name in names:
            for bg in rule["on"]:
                for theme in THEMES:
                    if name not in cs or bg not in cs:
                        errors.append(f"jeton inconnu dans contrast : {name if name not in cs else bg}")
                        continue
                    r = contrast(cs[name][theme], cs[bg][theme])
                    if r < rule["min"]:
                        errors.append(
                            f"contraste insuffisant : jeton « {name} » sur « {bg} » en thème "
                            f"{theme} : {r:.2f}:1, minimum {rule['min']}:1"
                        )
    return errors


def check_readme(root, tokens):
    errors = []
    cs = colors(tokens)
    text = (root / "assets/icons/README.md").read_text(encoding="utf-8")
    seen = set()
    for line in text.splitlines():
        m = re.match(r"\|\s*(.+?)\s*\|\s*`(#[0-9A-Fa-f]{6})`\s*\|", line)
        if not m or m.group(1) not in README_NAMES:
            continue
        name = README_NAMES[m.group(1)]
        seen.add(name)
        want = m.group(2).upper()
        got = cs.get(name, {}).get("light", "").upper()
        if got != want:
            errors.append(f"jeton « {name} » : {got or 'absent'} au lieu de {want} (assets/icons/README.md)")
    for name in sorted(set(README_NAMES.values()) - seen):
        errors.append(f"couleur de « {name} » absente du tableau de assets/icons/README.md")
    return errors


def check_single_source(root, tokens):
    """REQ-01 : aucune couleur de métier ni de sélection écrite en dur dans `apps/`."""
    errors = []
    others = [p for p in root.rglob("tokens.json") if not set(p.parts) & SKIP_DIRS
              and p.relative_to(root).as_posix() != TOKENS]
    for p in others:
        errors.append(f"second fichier de jetons : {p.relative_to(root).as_posix()}")
    cs = colors(tokens)
    reserved = {
        v[t].upper(): n for n, v in cs.items() if n.startswith("trade.") or n == "selection" for t in THEMES
    }
    apps = root / "apps"
    if not apps.exists():
        return errors
    for p in sorted(apps.rglob("*")):
        rel = p.relative_to(root)
        if not p.is_file() or set(rel.parts) & SKIP_DIRS or p.suffix not in STYLE_SUFFIXES:
            continue
        # Les tests comparent les variables générées aux valeurs attendues.
        if p.name.endswith((".test.js", ".test.ts")):
            continue
        for i, line in enumerate(p.read_text(encoding="utf-8", errors="ignore").splitlines(), 1):
            for h in HEX.findall(line):
                if h.upper() in reserved:
                    errors.append(
                        f"{rel.as_posix()}:{i} : couleur « {reserved[h.upper()]} » écrite en dur ({h}) : "
                        "utiliser la variable générée"
                    )
    return errors


def check_fonts(root, tokens):
    errors = []
    for role, f in tokens.get("font", {}).items():
        for key in ("file", "license"):
            if not (root / f.get(key, "")).is_file():
                errors.append(f"police « {role} » ({f.get('family')}) : {key} absent ({f.get(key)})")
        lic = root / f.get("license", "")
        if lic.is_file() and "SIL Open Font License" not in lic.read_text(encoding="utf-8"):
            errors.append(f"police « {role} » : licence SIL OFL attendue ({f['license']})")
    for p in sorted((root / "apps").rglob("*.css")) if (root / "apps").exists() else []:
        rel = p.relative_to(root)
        if set(rel.parts) & SKIP_DIRS:
            continue
        if re.search(r"url\(\s*['\"]?(https?:)?//", p.read_text(encoding="utf-8")):
            errors.append(f"{rel.as_posix()} : chargement réseau interdit (polices et styles embarqués)")
    return errors


# S24.25/REQ-09 : styles de l'interface, sans couleur ni arrondi écrits en dur.
UI_DIRS = ("apps/shared/ui", "apps/desktop/ui/src", "apps/web/src")
HARD_STYLE = re.compile(r"#[0-9a-fA-F]{3,8}\b|border-radius:[^;}]*\d+(?:px|r?em)")
STYLE_BLOCK = re.compile(r"<style[^>]*>(.*?)</style>", re.S)


def check_hard_styles(root):
    errors = []
    for folder in UI_DIRS:
        for p in sorted((root / folder).rglob("*")):
            rel = p.relative_to(root)
            if set(rel.parts) & SKIP_DIRS or p.suffix not in (".svelte", ".css"):
                continue
            text = p.read_text(encoding="utf-8")
            blocks = [(0, text)] if p.suffix == ".css" else [(m.start(1), m.group(1)) for m in STYLE_BLOCK.finditer(text)]
            for start, css in blocks:
                css = re.sub(r"/\*.*?\*/", lambda m: re.sub(r"[^\n]", " ", m.group()), css, flags=re.S)
                for m in HARD_STYLE.finditer(css):
                    line = text.count("\n", 0, start + m.start()) + 1
                    errors.append(f"{rel.as_posix()}:{line} : « {m.group()} » écrit en dur : utiliser un jeton")
    return errors


def run(root=ROOT):
    tokens = load(root)
    return (
        check_single_source(root, tokens)
        + check_readme(root, tokens)
        + check_contrast(tokens)
        + check_fonts(root, tokens)
        + check_hard_styles(root)
    )


def main():
    errors = run()
    for e in errors:
        print(f"::error file={TOKENS}::{e}")
    print(f"jetons de design : {len(errors)} erreur(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
