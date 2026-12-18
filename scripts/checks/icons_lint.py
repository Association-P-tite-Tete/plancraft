#!/usr/bin/env python3
"""Contrôle du jeu d'icônes (S14.8).

- REQ-03 : chaque entrée de `assets/icons/manifest.json` désigne un fichier présent ; un échec nomme
  l'entrée.
- REQ-04 : chaque SVG est dessiné sur la grille `viewBox="0 0 32 32"`.
- REQ-05 : aucun élément `text` et aucune police dans un SVG.
- REQ-06 : chaque couleur d'un SVG (et chaque accent du manifeste) est une valeur des jetons de
  `design/tokens.json` ; un échec nomme la couleur.

Analyse XML par la bibliothèque standard. Sortie : une ligne `::error` par défaut, code 1 s'il y en a,
sinon « N icônes conformes ».
"""
import json
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import tokens_check  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]
ICONS = "assets/icons"
GRID = "0 0 32 32"
COLOR_ATTRS = ("fill", "stroke", "stop-color", "flood-color", "lighting-color", "color")
FONT_ATTRS = ("font-family", "font", "font-size", "font-weight", "font-style")
TEXT_TAGS = {"text", "tspan", "textPath", "font", "font-face", "glyph"}
HEX = re.compile(r"#[0-9a-fA-F]{3,8}\b")
NAMED_OK = {"none", "currentcolor", "transparent", "inherit"}


def local(tag):
    return tag.rsplit("}", 1)[-1]


def palette(root):
    out = set()
    for v in tokens_check.colors(tokens_check.load(root)).values():
        out.update(c.upper() for c in v.values())
    return out


def style_decls(style):
    for part in style.split(";"):
        if ":" in part:
            k, v = part.split(":", 1)
            yield k.strip(), v.strip()


def check_svg(path, rel, allowed):
    errors = []
    try:
        tree = ET.parse(path)
    except ET.ParseError as e:
        return [f"{rel} : SVG illisible ({e})"]
    svg = tree.getroot()
    vb = " ".join(svg.get("viewBox", "").replace(",", " ").split())
    if vb != GRID:
        errors.append(f"{rel} : viewBox « {vb or 'absent'} » au lieu de « {GRID} »")
    for el in svg.iter():
        tag = local(el.tag)
        if tag in TEXT_TAGS:
            errors.append(f"{rel} : élément « {tag} » interdit (pas de texte dans une icône)")
        attrs = {local(k): v for k, v in el.attrib.items()}
        decls = list(attrs.items()) + list(style_decls(attrs.get("style", "")))
        if tag == "style" and el.text:
            decls += [("css", el.text)]
            if "font" in el.text:
                errors.append(f"{rel} : police déclarée dans un style (interdit)")
        for k, v in decls:
            if k in FONT_ATTRS:
                errors.append(f"{rel} : attribut de police « {k} » interdit")
            if k in COLOR_ATTRS or k == "css":
                for c in HEX.findall(v):
                    if len(c) != 7 or c.upper() not in allowed:
                        errors.append(f"{rel} : couleur {c} absente des jetons (design/tokens.json)")
                if k != "css" and not HEX.fullmatch(v) and v.lower() not in NAMED_OK \
                        and not v.startswith("url("):
                    errors.append(f"{rel} : couleur « {v} » non exprimée par un jeton")
    return errors


def run(root=ROOT):
    root = pathlib.Path(root)
    errors = []
    allowed = palette(root)
    manifest = json.loads((root / ICONS / "manifest.json").read_text(encoding="utf-8"))
    ids = set()
    for entry in manifest.get("icons", []):
        ident = entry.get("id", "?")
        if ident in ids:
            errors.append(f"entrée « {ident} » en double dans le manifeste")
        ids.add(ident)
        accent = entry.get("accent", "")
        if accent and accent.upper() not in allowed:
            errors.append(f"entrée « {ident} » : couleur d'accent {accent} absente des jetons")
        f = root / ICONS / entry.get("file", "")
        if not entry.get("file") or not f.is_file():
            errors.append(f"entrée « {ident} » : fichier absent ({entry.get('file')})")
            continue
        errors += check_svg(f, f"{ICONS}/{entry['file']}", allowed)
    listed = {e.get("file") for e in manifest.get("icons", [])}
    for f in sorted((root / ICONS).rglob("*.svg")):
        rel = f.relative_to(root / ICONS).as_posix()
        if rel not in listed:
            errors.append(f"{ICONS}/{rel} : fichier absent du manifeste")
    return errors, len(manifest.get("icons", []))


def main():
    errors, count = run()
    for e in errors:
        print(f"::error file={ICONS}/manifest.json::{e}")
    if errors:
        print(f"jeu d'icônes : {len(errors)} erreur(s)")
        return 1
    print(f"{count} icônes conformes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
