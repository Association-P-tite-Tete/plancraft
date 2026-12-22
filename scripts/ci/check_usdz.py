#!/usr/bin/env python3
"""Contrôle d'un USDZ exporté (S12.14) par la bibliothèque USD de référence (paquet `usd-core`).

Outil de CI seulement, jamais lié au produit. Le paquet est ouvert comme une scène USD ; le
script lance tous les validateurs enregistrés par la bibliothèque (UsdValidation, dont ceux
du format de paquet USDZ et des matériaux), puis vérifie que chaque maillage a un matériau lié et
que chaque texture se résout dans le paquet. Sortie : résumé Markdown ; code 1 en cas d'erreur.

Usage : python3 scripts/ci/check_usdz.py target/tmp/plancraft-reference.usdz
"""

import sys

from pxr import Usd, UsdGeom, UsdShade, UsdValidation


def main(path: str) -> int:
    errors: list[str] = []
    stage = Usd.Stage.Open(path)
    if stage is None:
        print(f"- USDZ illisible : {path}")
        return 1
    if not stage.GetDefaultPrim():
        errors.append("pas de prim par défaut")
    if UsdGeom.GetStageUpAxis(stage) != UsdGeom.Tokens.y:
        errors.append("axe vertical différent de Y")
    meshes = 0
    for prim in stage.Traverse():
        if prim.IsA(UsdGeom.Mesh):
            meshes += 1
            mat, _ = UsdShade.MaterialBindingAPI(prim).ComputeBoundMaterial()
            if not mat:
                errors.append(f"{prim.GetPath()} : aucun matériau lié")
        if prim.GetTypeName() == "Shader":
            attr = prim.GetAttribute("inputs:file")
            if attr and attr.Get() is not None and not attr.Get().resolvedPath:
                errors.append(f"{prim.GetPath()} : texture introuvable ({attr.Get().path})")
    if meshes == 0:
        errors.append("aucun maillage")

    # Validateurs de la bibliothèque : tous ceux qui sont enregistrés.
    registry = UsdValidation.ValidationRegistry()
    validators = registry.GetOrLoadAllValidators()
    context = UsdValidation.ValidationContext(validators)
    found = context.Validate(stage)
    issues = [e for e in found if e.GetType() == UsdValidation.ValidationErrorType.Error]
    for e in issues:
        errors.append(f"{e.GetName()} : {e.GetMessage()}")
    warnings = [e for e in found if e.GetType() == UsdValidation.ValidationErrorType.Warn]

    print(f"### USDZ `{path}`\n")
    print(f"- USD {'.'.join(map(str, Usd.GetVersion()))}, {len(validators)} validateurs")
    print(f"- {meshes} maillages, {len(warnings)} avertissements, {len(errors)} erreurs")
    for w in warnings[:20]:
        print(f"  - avertissement : {w.GetName()} : {w.GetMessage()}")
    for e in errors:
        print(f"  - erreur : {e}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
