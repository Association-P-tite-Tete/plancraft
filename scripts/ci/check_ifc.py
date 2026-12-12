#!/usr/bin/env python3
"""Validation de l'export IFC du projet de référence (S12.2/REQ-09, REQ-10).

Outil de CI seulement : IfcOpenShell et ifctester (LGPL) sont installés à part par pip, jamais
liés au produit. Vérifie, sur le fichier donné :
- le schéma et les règles EXPRESS d'IFC4 (ifcopenshell.validate) ;
- la spécification IDS du dépôt (data/ids/export-ifc.ids) ;
- que chaque forme se calcule (ouverture dans un moteur de géométrie libre).

Usage : python3 scripts/ci/check_ifc.py FICHIER.ifc [SPEC.ids]
"""

import sys
from pathlib import Path

import ifcopenshell
import ifcopenshell.geom
import ifcopenshell.validate
from ifctester import ids, reporter


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    path = sys.argv[1]
    spec = sys.argv[2] if len(sys.argv) > 2 else str(
        Path(__file__).resolve().parents[2] / "data" / "ids" / "export-ifc.ids"
    )
    model = ifcopenshell.open(path)
    errors = 0

    log = ifcopenshell.validate.json_logger()
    ifcopenshell.validate.validate(model, log, express_rules=True)
    for s in log.statements:
        print(f"schéma : {s}")
    errors += len(log.statements)
    print(f"Schéma {model.schema} : {len(log.statements)} erreur(s)")

    specs = ids.open(spec)
    specs.validate(model)
    reporter.Console(specs).report()
    failed = [s for s in specs.specifications if not s.status]
    errors += len(failed)
    print(f"IDS : {len(specs.specifications) - len(failed)}/{len(specs.specifications)} spécifications respectées")

    settings = ifcopenshell.geom.settings()
    shapes = 0
    for product in model.by_type("IfcProduct"):
        if product.Representation is None:
            continue
        try:
            ifcopenshell.geom.create_shape(settings, product)
            shapes += 1
        except Exception as e:  # noqa: BLE001 (message de l'outil rapporté tel quel)
            print(f"géométrie : {product.is_a()} {product.GlobalId} : {e}")
            errors += 1
    print(f"Géométrie : {shapes} forme(s) calculée(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
