#!/usr/bin/env python3
"""Fichiers .sh3d d'essai écrits par l'équipe (S12.6) : archive ZIP avec `Home.xml` seulement,
d'après la description XML publique du format (centimètres, axe Y vers le bas de l'écran).

Usage : python3 tests/corpus/tools/make_sh3d.py tests/corpus/sh3d
"""

import sys
import zipfile
from pathlib import Path


def wall(i, lvl, x0, y0, x1, y1, t=20, extra=""):
    lv = f' level="{lvl}"' if lvl else ""
    return (f'  <wall id="w{i}"{lv} xStart="{x0}" yStart="{y0}" xEnd="{x1}" yEnd="{y1}" '
            f'thickness="{t}"{extra}/>')


def room(lvl, name, pts):
    lv = f' level="{lvl}"' if lvl else ""
    p = "".join(f'<point x="{x}" y="{y}"/>' for x, y in pts)
    return f'  <room{lv} name="{name}" areaVisible="true">{p}</room>'


def door(lvl, name, x, y, w, h, elev=0, angle=0, d=20):
    return (f'  <doorOrWindow level="{lvl}" name="{name}" x="{x}" y="{y}" elevation="{elev}" '
            f'width="{w}" depth="{d}" height="{h}" angle="{angle}"/>')


def piece(lvl, name, x, y, w, d, h, angle=0, elev=0):
    lv = f' level="{lvl}"' if lvl else ""
    return (f'  <pieceOfFurniture{lv} name="{name}" x="{x}" y="{y}" elevation="{elev}" '
            f'width="{w}" depth="{d}" height="{h}" angle="{angle}"/>')


def maison():
    """2 niveaux, 12 murs, 5 pièces nommées, 6 portes, 4 fenêtres, lit 160 × 200."""
    L0, L1 = "level0", "level1"
    out = ['<?xml version="1.0" encoding="UTF-8"?>',
           '<home version="7000" name="maison-deux-niveaux.sh3d" wallHeight="250">',
           f'  <level id="{L0}" name="Rez-de-chaussée" elevation="0" floorThickness="12" height="250" elevationIndex="0"/>',
           f'  <level id="{L1}" name="Étage" elevation="262" floorThickness="12" height="240" elevationIndex="0"/>']
    # Portes (6) et fenêtres (4).
    out += [door(L0, "Porte d'entrée", 250, 800, 90, 215),
            door(L0, "Porte", 500, 200, 80, 204, angle=1.5707963),
            door(L0, "Porte", 500, 600, 80, 204, angle=1.5707963),
            door(L0, "Porte", 250, 400, 80, 204),
            door(L0, "Porte", 750, 400, 80, 204),
            door(L1, "Porte", 500, 150, 80, 204, angle=1.5707963),
            door(L0, "Fenêtre", 250, 0, 120, 125, elev=100),
            door(L0, "Fenêtre", 750, 0, 120, 125, elev=100),
            door(L1, "Fenêtre", 250, 0, 100, 115, elev=105),
            door(L1, "Fenêtre", 1000, 400, 100, 115, elev=105, angle=1.5707963)]
    out += [piece(L0, "Canapé 3 places", 750, 250, 210, 90, 85),
            piece(L0, "Sculpture", 900, 600, 40, 40, 120),
            piece(L1, "Lit double", 250, 500, 160, 200, 50)]
    w = [(L0, 0, 0, 1000, 0), (L0, 1000, 0, 1000, 800), (L0, 1000, 800, 0, 800), (L0, 0, 800, 0, 0),
         (L0, 500, 0, 500, 800), (L0, 0, 400, 500, 400), (L0, 500, 400, 1000, 400),
         (L1, 0, 0, 1000, 0), (L1, 1000, 0, 1000, 800), (L1, 1000, 800, 0, 800), (L1, 0, 800, 0, 0),
         (L1, 500, 0, 500, 300)]
    out += [wall(i, *a) for i, a in enumerate(w)]
    out += [room(L0, "Cuisine", [(0, 0), (500, 0), (500, 400), (0, 400)]),
            room(L0, "Salon", [(500, 0), (1000, 0), (1000, 400), (500, 400)]),
            room(L0, "Chambre", [(0, 400), (500, 400), (500, 800), (0, 800)]),
            room(L0, "Salle d'eau", [(500, 400), (1000, 400), (1000, 800), (500, 800)]),
            room(L1, "Combles", [(0, 0), (1000, 0), (1000, 800), (0, 800)])]
    out += ['  <label text="Plan" x="0" y="-50"/>', "</home>"]
    return "\n".join(out)


def studio():
    """Sans niveau : hauteur des murs par défaut, un groupe de meubles."""
    out = ['<?xml version="1.0" encoding="UTF-8"?>', '<home version="6400" wallHeight="260">']
    out += ['  <furnitureGroup name="Coin repas" x="200" y="200" width="160" depth="160" height="90">',
            piece(None, "Table", 200, 200, 120, 80, 74),
            piece(None, "Chaise", 200, 140, 45, 50, 90, angle=3.1415927),
            "  </furnitureGroup>",
            piece(None, "Lit simple", 450, 300, 90, 190, 50)]
    w = [(None, 0, 0, 600, 0), (None, 600, 0, 600, 400), (None, 600, 400, 0, 400), (None, 0, 400, 0, 0)]
    out += [wall(i, *a, t=25) for i, a in enumerate(w)]
    out += [room(None, "Studio", [(0, 0), (600, 0), (600, 400), (0, 400)]), "</home>"]
    return "\n".join(out)


def atelier():
    """Mur courbe, mur en pente, cotes et textes ignorés."""
    out = ['<?xml version="1.0" encoding="UTF-8"?>', '<home version="7000" name="Atelier" wallHeight="300">',
           '  <level id="l" name="Atelier" elevation="0" floorThickness="20" height="300"/>']
    out += [wall(0, "l", 0, 0, 800, 0), wall(1, "l", 800, 0, 800, 500, extra=' height="300" heightAtEnd="400"'),
            wall(2, "l", 800, 500, 0, 500, extra=' arcExtent="0.5"'), wall(3, "l", 0, 500, 0, 0),
            wall(4, "l", 10, 10, 10, 10)]
    out += [door("l", "Porte de garage", 400, 0, 240, 200),
            door("l", "Fenêtre perdue", 400, 250, 100, 100, elev=100)]
    out += [room("l", "Atelier", [(0, 0), (800, 0), (800, 500), (0, 500)]),
            '  <dimensionLine xStart="0" yStart="-40" xEnd="800" yEnd="-40" offset="20"/>',
            '  <label text="Atelier" x="400" y="250"/>', "</home>"]
    return "\n".join(out)


def write(path: Path, xml: str) -> None:
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        zi = zipfile.ZipInfo("Home.xml", date_time=(2026, 12, 19, 0, 0, 0))
        zi.compress_type = zipfile.ZIP_DEFLATED
        z.writestr(zi, xml.encode("utf-8"))


def main() -> None:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "tests/corpus/sh3d")
    out.mkdir(parents=True, exist_ok=True)
    write(out / "maison-deux-niveaux.sh3d", maison())
    write(out / "studio-sans-niveau.sh3d", studio())
    write(out / "atelier-mur-courbe.sh3d", atelier())


if __name__ == "__main__":
    main()
