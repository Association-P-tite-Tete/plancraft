#!/usr/bin/env python3
"""Contrôle des textures de la bibliothèque (S06.9/REQ-01, REQ-02).

- Chaque entrée de `assets/textures/manifest.json` désigne une image PNG ou JPEG présente, d'au
  plus 4 096 px de côté, avec un côté de motif `side_mm` positif et une famille connue.
- Licence obligatoire : CC0-1.0, ou CC-BY-* (sans NC ni ND) avec un auteur ; un échec nomme la
  texture (INV-4).
- Toute image du dossier figure au manifeste ; toute texture citée par `data/materials.json`
  existe au manifeste.
- Au moins 24 textures, des 8 familles attendues.

Bibliothèque standard seulement. Sortie : une ligne `::error` par défaut, code 1 s'il y en a,
sinon « N textures conformes ».
"""
import json
import pathlib
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
TEXTURES = "assets/textures"
FAMILIES = ("tile", "parquet", "brick", "stone", "render", "concrete", "wood", "carpet")
MIN_COUNT = 24
MAX_SIDE = 4096


def license_ok(lic):
    if not isinstance(lic, dict):
        return False
    spdx = str(lic.get("spdx", "")).strip()
    author = str(lic.get("author", "")).strip()
    if spdx == "CC0-1.0":
        return True
    return spdx.startswith("CC-BY-") and "-NC" not in spdx and "-ND" not in spdx and bool(author)


def image_size(data):
    """(largeur, hauteur) d'un PNG ou d'un JPEG, sinon None."""
    if data[:8] == b"\x89PNG\r\n\x1a\n" and len(data) >= 24:
        return struct.unpack(">II", data[16:24])
    if data[:2] == b"\xff\xd8":
        i = 2
        while i + 9 < len(data):
            if data[i] != 0xFF:
                i += 1
                continue
            marker = data[i + 1]
            length = struct.unpack(">H", data[i + 2 : i + 4])[0]
            if 0xC0 <= marker <= 0xCF and marker not in (0xC4, 0xC8, 0xCC):
                h, w = struct.unpack(">HH", data[i + 5 : i + 9])
                return w, h
            i += 2 + length
    return None


def run(root=ROOT):
    errors = []
    folder = root / TEXTURES
    try:
        manifest = json.loads((folder / "manifest.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        return [f"manifeste illisible ({e})"], 0
    entries = manifest.get("textures", [])
    ids = set()
    files = set()
    families = set()
    for e in entries:
        tid = e.get("id", "?")
        if tid in ids:
            errors.append(f"texture « {tid} » : identifiant en double")
        ids.add(tid)
        if not license_ok(e.get("license")):
            errors.append(
                f"texture « {tid} » : licence absente ou non admise (CC0-1.0, ou CC-BY avec auteur)"
            )
        side = e.get("side_mm")
        if not isinstance(side, (int, float)) or side <= 0:
            errors.append(f"texture « {tid} » : side_mm positif attendu")
        fam = e.get("family")
        if fam not in FAMILIES:
            errors.append(f"texture « {tid} » : famille « {fam} » inconnue")
        else:
            families.add(fam)
        rel = e.get("file", "")
        files.add(rel)
        path = folder / rel
        if not rel or not path.is_file():
            errors.append(f"texture « {tid} » : fichier absent ({rel})")
            continue
        size = image_size(path.read_bytes())
        if size is None:
            errors.append(f"texture « {tid} » : image PNG ou JPEG attendue")
        elif max(size) > MAX_SIDE:
            errors.append(f"texture « {tid} » : {size[0]} × {size[1]} px, {MAX_SIDE} au plus")
    for p in sorted(folder.iterdir()):
        if p.suffix.lower() in (".png", ".jpg", ".jpeg") and p.name not in files:
            errors.append(f"{p.name} : image absente du manifeste")
    if len(entries) < MIN_COUNT:
        errors.append(f"{len(entries)} textures, {MIN_COUNT} au moins")
    missing = [f for f in FAMILIES if f not in families]
    if missing:
        errors.append(f"familles sans texture : {', '.join(missing)}")
    mats = root / "data" / "materials.json"
    if mats.is_file():
        for m in json.loads(mats.read_text(encoding="utf-8")).get("materials", []):
            t = m.get("texture")
            if t and t.get("id") not in ids:
                errors.append(
                    f"matériau « {m.get('id')} » : texture « {t.get('id')} » absente du manifeste"
                )
    return errors, len(entries)


def main():
    errors, count = run()
    for e in errors:
        print(f"::error file={TEXTURES}/manifest.json::{e}")
    if errors:
        print(f"textures : {len(errors)} erreur(s)")
        return 1
    print(f"{count} textures conformes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
