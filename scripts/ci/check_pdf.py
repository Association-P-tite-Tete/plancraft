#!/usr/bin/env python3
"""Contrôle de l'export PDF du projet de référence (S11.3/REQ-02, REQ-03, REQ-05, REQ-10).

Outil de CI seulement : poppler (pdfinfo, pdffonts, pdfimages, pdftotext) est installé à part,
jamais lié au produit. Vérifie, sur le fichier donné :
- une page A0 paysage (1189 × 841 mm) ;
- aucune image (plan entièrement vectoriel, sans logo dans le projet de référence) ;
- toutes les polices intégrées, avec table Unicode ;
- le texte du cartouche extractible (libellés et valeurs) ;
- moins de 20 Mo.

Usage : python3 scripts/ci/check_pdf.py FICHIER.pdf
"""

import os
import subprocess
import sys

PT_PER_MM = 72 / 25.4


def run(*args: str) -> str:
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    path = sys.argv[1]
    errors = []
    info = run("pdfinfo", path)
    size = next(l for l in info.splitlines() if l.startswith("Page size:"))
    w, h = (float(v) / PT_PER_MM for v in size.split(":")[1].split("pts")[0].split(" x "))
    print(f"page : {w:.2f} × {h:.2f} mm")
    if abs(w - 1189) > 0.05 or abs(h - 841) > 0.05:
        errors.append(f"page {w:.2f} × {h:.2f} mm au lieu de 1189 × 841")
    images = run("pdfimages", "-list", path).splitlines()[2:]
    print(f"images : {len(images)}")
    if images:
        errors.append("le plan contient des images")
    fonts = run("pdffonts", path).splitlines()[2:]
    for line in fonts:
        cols = line.split()
        # nom, type…, encodage, emb, sub, uni, objet, génération
        emb, uni = cols[-5], cols[-3]
        print(f"police : {cols[0]} (intégrée : {emb}, Unicode : {uni})")
        if emb != "yes" or uni != "yes":
            errors.append(f"police {cols[0]} non intégrée ou sans Unicode")
    if not fonts:
        errors.append("aucune police")
    text = run("pdftotext", "-layout", path, "-")
    for expected in ["Société", "Adresse du chantier", "Maison Martin", "1:20, 1:50"]:
        if expected not in text:
            errors.append(f"texte « {expected} » introuvable")
    weight = os.path.getsize(path)
    print(f"taille : {weight} octets")
    if weight >= 20 * 1024 * 1024:
        errors.append("fichier de 20 Mo ou plus")
    for e in errors:
        print(f"ERREUR : {e}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
