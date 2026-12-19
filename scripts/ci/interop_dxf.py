#!/usr/bin/env python3
"""Validation des DXF exportés par les allers-retours (S12.9/REQ-06) par ezdxf.

Le DXF n'a pas de validateur officiel : ezdxf (MIT), bibliothèque indépendante installée par pip
en CI et jamais liée au produit, relit chaque fichier et l'audite. Échec si la lecture échoue,
si l'audit trouve une erreur ou doit corriger le fichier.

Usage : python3 scripts/ci/interop_dxf.py [DOSSIER]   (par défaut target/tmp/interop)
"""

import sys
from pathlib import Path

import ezdxf


def main() -> int:
    folder = Path(sys.argv[1] if len(sys.argv) > 1 else "target/tmp/interop")
    files = sorted(folder.glob("*.dxf"))
    if not files:
        print(f"Aucun DXF dans {folder}")
        return 1
    failed = 0
    print(f"### DXF exportés audités par ezdxf {ezdxf.__version__}\n")
    print("| Fichier | Version | Entités | Erreurs | Corrections |")
    print("| --- | --- | --- | --- | --- |")
    for f in files:
        try:
            doc = ezdxf.readfile(f)
        except Exception as e:  # noqa: BLE001 (message de l'outil rapporté tel quel)
            print(f"| {f.name} | illisible : {e} | | | |")
            failed += 1
            continue
        auditor = doc.audit()
        n = len(doc.modelspace())
        errors, fixes = len(auditor.errors), len(auditor.fixes)
        print(f"| {f.name} | {doc.dxfversion} | {n} | {errors} | {fixes} |")
        for e in auditor.errors + auditor.fixes:
            print(f"- {f.name} : {e.message}")
        failed += bool(errors or fixes or n == 0)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
