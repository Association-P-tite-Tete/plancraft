#!/usr/bin/env python3
"""Contrôle de l'export DXF du projet de référence (S12.4) par une bibliothèque indépendante.

Outil de CI seulement : ezdxf (MIT) est installé à part par pip, jamais lié au produit. Vérifie,
sur le fichier donné :
- lecture stricte et audit sans erreur ni correction (REQ-01) ;
- version R2013, AC1027 (REQ-11), unités en millimètres (REQ-03) ;
- calques « Murs » et « Cotes » déclarés avec couleur et type de ligne (REQ-02) ;
- un segment de 5000 unités sur le calque des murs (REQ-03) ;
- des textes, des cotes (dont une de 400) et des hachures (REQ-04, REQ-05).

Usage : python3 scripts/ci/check_dxf.py FICHIER.dxf
"""

import math
import sys

import ezdxf


def segments(e):
    """Segments d'une ligne ou d'une polyligne légère."""
    if e.dxftype() == "LINE":
        yield (e.dxf.start.x, e.dxf.start.y), (e.dxf.end.x, e.dxf.end.y)
    elif e.dxftype() == "LWPOLYLINE":
        pts = [(p[0], p[1]) for p in e.get_points("xy")]
        if e.closed and pts:
            pts.append(pts[0])
        yield from zip(pts, pts[1:])


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    doc = ezdxf.readfile(sys.argv[1])
    errors = []
    auditor = doc.audit()
    for e in auditor.errors:
        errors.append(f"audit : {e.message}")
    for f in auditor.fixes:
        errors.append(f"audit (correction) : {f.message}")
    if doc.dxfversion != "AC1027":
        errors.append(f"version {doc.dxfversion}, AC1027 attendue")
    if doc.header.get("$INSUNITS") != 4:
        errors.append(f"$INSUNITS {doc.header.get('$INSUNITS')}, 4 (mm) attendu")
    for name in ("Murs", "Cotes"):
        if name not in doc.layers:
            errors.append(f"calque {name} absent")
        else:
            layer = doc.layers.get(name)
            if not layer.dxf.hasattr("color") or not layer.dxf.linetype:
                errors.append(f"calque {name} sans couleur ni type de ligne")
    msp = doc.modelspace()
    counts = {}
    for e in msp:
        counts[e.dxftype()] = counts.get(e.dxftype(), 0) + 1
    print("Entités :", dict(sorted(counts.items())))
    walls = [
        s
        for e in msp.query('LINE LWPOLYLINE[layer=="Murs"]')
        for s in segments(e)
    ]
    if not any(abs(math.dist(a, b) - 5000.0) < 1e-6 for a, b in walls):
        errors.append("aucun segment de 5000 sur le calque Murs")
    for kind in ("TEXT", "DIMENSION", "HATCH"):
        if counts.get(kind, 0) == 0:
            errors.append(f"aucune entité {kind}")
    dims = list(msp.query("DIMENSION"))
    if not any(abs(d.get_measurement() - 400.0) < 1e-6 for d in dims):
        errors.append("aucune cote de 400")
    for d in dims:
        block = d.get_geometry_block()
        if block is None or len(block) == 0:
            errors.append(f"cote {d.dxf.handle} sans dessin")
    for e in errors:
        print(f"ERREUR {e}")
    print(f"DXF {doc.dxfversion} : {len(errors)} erreur(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
