#!/usr/bin/env python3
"""Tables de schéma IFC pour le contrôle IDS (S12.12).

Extrait des schémas EXPRESS publiés par buildingSMART (IFC2X3, IFC4, IFC4X3_ADD2) la hiérarchie
des entités, l'ordre et la nature de leurs attributs et la base des types définis. Les schémas sont
lus par ifcopenshell (outil de développement seulement, jamais lié au logiciel).

Format, une ligne par déclaration :
  E <Nom> <Parent|-> <0|1 abstraite> <attr>:<nature>[?] ...
  T <Nom> <nature>
  N <Nom> <valeur>,<valeur>,...   (énumération)
Natures : s texte, r réel, i entier, b booléen, l logique, e énumération, n entité ou choix, a liste.
"""
import sys
import ifcopenshell.ifcopenshell_wrapper as w

SIMPLE = {"string": "s", "real": "r", "number": "r", "integer": "i", "boolean": "b",
          "logical": "l", "binary": "s"}


def kind(t):
    if isinstance(t, w.simple_type):
        return SIMPLE.get(t.declared_type(), "s")
    if isinstance(t, w.aggregation_type):
        return "a"
    if isinstance(t, w.named_type):
        d = t.declared_type()
        if isinstance(d, w.type_declaration):
            return kind(d.declared_type())
        if isinstance(d, w.enumeration_type):
            return "e"
        return "n"
    return "n"


def main(name, out):
    s = w.schema_by_name(name)
    lines = []
    for d in sorted(s.declarations(), key=lambda d: d.name()):
        if isinstance(d, w.entity):
            sup = d.supertype().name() if d.supertype() else "-"
            attrs = " ".join(
                f"{a.name()}:{kind(a.type_of_attribute())}{'?' if a.optional() else ''}"
                for a in d.all_attributes())
            lines.append(f"E {d.name().upper()} {sup.upper()} {int(d.is_abstract())} {attrs}".rstrip())
        elif isinstance(d, w.type_declaration):
            lines.append(f"T {d.name().upper()} {kind(d.declared_type())}")
        elif isinstance(d, w.enumeration_type):
            lines.append(f"N {d.name().upper()} {','.join(d.enumeration_items())}")
    with open(out, "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
