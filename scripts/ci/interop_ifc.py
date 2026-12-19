#!/usr/bin/env python3
"""Aller-retour IFC des projets de référence (S12.9/REQ-03 à REQ-05), relu par IfcOpenShell.

PlanCraft ne lit pas encore l'IFC (S12.3) : le test Rust `req03_ifc_attendus` dépose chaque
export dans `target/tmp/interop/<projet>.ifc` avec ses mesures attendues
(`<projet>.ifc.expected.json`). Ce script relit le fichier avec IfcOpenShell (LGPL, outil de CI
installé par pip, jamais lié au produit) et mesure sur la géométrie calculée :
- murs : longueur hors tout le long de leur axe et hauteur ;
- portes et fenêtres : largeur et hauteur hors tout ;
- pièces (IfcSpace) : surface au sol de leur volume.
Les éléments sont rapprochés par leur GlobalId, qui encode l'identifiant PlanCraft. Tolérances :
1 mm sur les longueurs, 0,01 m² sur les surfaces (REQ-04). Le rapport Markdown liste chaque
élément différent avec son identifiant, la valeur attendue et la valeur obtenue (REQ-05).

Usage : python3 scripts/ci/interop_ifc.py [DOSSIER]   (par défaut target/tmp/interop)
        python3 scripts/ci/interop_ifc.py --self-test
"""

import json
import sys
import uuid
from pathlib import Path

TOLERANCE = {"mm": 1.0, "m2": 0.01, "count": 0.0}


def compare(expected, got):
    """Éléments différents : (genre, id, grandeur, attendu, obtenu, unité)."""
    e = {(m["kind"], m["id"], m["field"]): m for m in expected}
    g = {(m["kind"], m["id"], m["field"]): m for m in got}
    diffs = []
    for k, m in e.items():
        o = g.get(k)
        if o is None:
            diffs.append((*k, m["value"], None, m["unit"]))
        elif abs(m["value"] - o["value"]) > TOLERANCE[m["unit"]] + 1e-9:
            diffs.append((*k, m["value"], o["value"], m["unit"]))
    for k, m in g.items():
        if k not in e:
            diffs.append((*k, None, m["value"], m["unit"]))
    return diffs


def fmt(v, unit):
    if v is None:
        return "absent"
    return {"mm": f"{v:.1f} mm", "m2": f"{v:.3f} m²"}.get(unit, f"{v}")


def report(case, compared, diffs):
    if not diffs:
        return f"- **{case}** : {compared} mesures identiques (tolérances 1 mm, 0,01 m²)\n"
    out = [f"#### Échec : {case} ({len(diffs)} élément(s) différent(s))", "",
           "| Élément | Identifiant | Grandeur | Attendu | Obtenu |", "| --- | --- | --- | --- | --- |"]
    for kind, id_, field, exp, got, unit in diffs:
        out.append(f"| {kind} | {id_} | {field} | {fmt(exp, unit)} | {fmt(got, unit)} |")
    return "\n".join(out) + "\n"


def measure(kind, id_, field, value, unit):
    return {"kind": kind, "id": id_, "field": field, "value": float(value), "unit": unit}


def plancraft_id(global_id):
    import ifcopenshell.guid

    return str(uuid.UUID(hex=ifcopenshell.guid.expand(global_id)))


def measures(path, axes):
    import ifcopenshell
    import ifcopenshell.geom
    import ifcopenshell.util.shape
    import ifcopenshell.util.unit

    model = ifcopenshell.open(str(path))
    scale = ifcopenshell.util.unit.calculate_unit_scale(model)  # unités du fichier -> m
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    out = []

    def verts(product):
        shape = ifcopenshell.geom.create_shape(settings, product)
        v = shape.geometry.verts
        return shape, [(v[i] * 1000, v[i + 1] * 1000, v[i + 2] * 1000) for i in range(0, len(v), 3)]

    for wall in model.by_type("IfcWall"):
        id_ = plancraft_id(wall.GlobalId)
        if id_ not in axes:
            out.append(measure("wall", id_, "length", 0, "mm"))
            continue
        ux, uy = axes[id_]
        _, pts = verts(wall)
        along = [x * ux + y * uy for x, y, _ in pts]
        zs = [z for _, _, z in pts]
        out.append(measure("wall", id_, "length", max(along) - min(along), "mm"))
        out.append(measure("wall", id_, "height", max(zs) - min(zs), "mm"))
    for el in model.by_type("IfcDoor") + model.by_type("IfcWindow"):
        id_ = plancraft_id(el.GlobalId)
        out.append(measure("opening", id_, "width", el.OverallWidth * scale * 1000, "mm"))
        out.append(measure("opening", id_, "height", el.OverallHeight * scale * 1000, "mm"))
    for space in model.by_type("IfcSpace"):
        shape, _ = verts(space)
        area = ifcopenshell.util.shape.get_footprint_area(shape.geometry)
        out.append(measure("room", plancraft_id(space.GlobalId), "area", area, "m2"))
    return out


def self_test():
    """REQ-04 et REQ-05 : 1 mm accepté, 2 mm refusé, mur perdu rapporté."""
    e = [measure("wall", "m1", "length", 5000, "mm"), measure("room", "p1", "area", 12, "m2")]
    assert not compare(e, [measure("wall", "m1", "length", 5001, "mm"), measure("room", "p1", "area", 12.01, "m2")])
    assert len(compare(e, [measure("wall", "m1", "length", 4998, "mm"), measure("room", "p1", "area", 12, "m2")])) == 1
    d = compare(e, [measure("room", "p1", "area", 12, "m2")])
    assert "| wall | m1 | length | 5000.0 mm | absent |" in report("x", 2, d)
    print("Comparateur : tolérances et rapport conformes.")
    return 0


def main():
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    folder = Path(sys.argv[1] if len(sys.argv) > 1 else "target/tmp/interop")
    cases = sorted(folder.glob("*.ifc.expected.json"))
    if not cases:
        print(f"Aucun attendu IFC dans {folder} : lancer d'abord cargo test -p plancraft-io --test roundtrip")
        return 1
    failed = 0
    print("### Aller-retour IFC (IfcOpenShell)\n")
    for exp_path in cases:
        expected = json.loads(exp_path.read_text())
        ifc = exp_path.with_name(exp_path.name.removesuffix(".expected.json"))
        got = measures(ifc, expected["axes"])
        diffs = compare(expected["measures"], got)
        failed += bool(diffs)
        print(report(expected["case"], len(expected["measures"]), diffs))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
