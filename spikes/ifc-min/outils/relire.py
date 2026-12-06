#!/usr/bin/env python3
"""S00.10 : relit le fichier IFC avec IfcOpenShell (outil externe, jamais lié au produit).

- REQ-03 : validation du schéma IFC 4 (types, cardinalités, règles WHERE/EXPRESS) ; échec sur
  toute erreur.
- REQ-01 : les 4 entités sont présentes et rattachées au niveau.
- REQ-05 : la géométrie relue (moteur géométrique d'IfcOpenShell) égale les dimensions écrites
  à 1 mm près.

Usage : python relire.py <fichier.ifc>
"""
import logging
import sys

import ifcopenshell
import ifcopenshell.geom
import ifcopenshell.util.element
import ifcopenshell.util.placement
import ifcopenshell.validate

ATTENDU = {  # dimensions écrites (mm) : X, Y, Z de la boîte englobante
    "IfcWall": (5000, 200, 2500),
    "IfcSlab": (5000, 4000, 200),
    "IfcDoor": (900, 50, 2100),
    "IfcSpace": (4800, 3800, 2500),
}
VOLUME_MUR_MM3 = 5000 * 200 * 2500 - 900 * 200 * 2100  # mur moins la baie


class Collecteur(logging.Handler):
    def __init__(self):
        super().__init__()
        self.messages = []

    def emit(self, record):
        self.messages.append(record)


def volume(verts, faces):
    v = 0.0
    for i in range(0, len(faces), 3):
        a, b, c = (verts[3 * faces[i + k]:3 * faces[i + k] + 3] for k in range(3))
        v += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
              + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0
    return abs(v)


def main():
    chemin = sys.argv[1]
    ok = True
    f = ifcopenshell.open(chemin)
    print(f"IfcOpenShell {ifcopenshell.version}, schéma {f.schema}, {len(list(f))} instances")
    ok &= f.schema == "IFC4"

    # REQ-03 : validation complète, règles EXPRESS comprises.
    log = logging.getLogger("validation")
    log.setLevel(logging.DEBUG)
    col = Collecteur()
    log.addHandler(col)
    # Valider le chemin, pas le fichier ouvert : les erreurs de lecture (énumération inconnue,
    # type faux) ne sont visibles qu'à l'analyse du texte.
    ifcopenshell.validate.validate(chemin, log, express_rules=True)
    erreurs = [m for m in col.messages if m.levelno >= logging.WARNING]
    print(f"REQ-03 validation : {len(erreurs)} erreur(s)")
    for m in erreurs[:20]:
        print("   ", m.getMessage()[:300])
    ok &= not erreurs

    # REQ-01 : entités et rattachement.
    niveau = f.by_type("IfcBuildingStorey")[0]
    for t in ATTENDU:
        el = f.by_type(t)
        if len(el) != 1:
            print(f"REQ-01 {t} : {len(el)} instance(s)")
            ok = False
            continue
        cont = ifcopenshell.util.element.get_container(el[0]) or ifcopenshell.util.element.get_aggregate(el[0])
        print(f"REQ-01 {t} « {el[0].Name} » rattaché à {cont.is_a() if cont else 'rien'}")
        ok &= cont == niveau

    # REQ-05 : géométrie relue, coordonnées monde, unités du fichier (mm).
    reglages = ifcopenshell.geom.settings()
    reglages.set("use-world-coords", True)
    reglages.set("convert-back-units", True)
    for t, dims in ATTENDU.items():
        el = f.by_type(t)[0]
        forme = ifcopenshell.geom.create_shape(reglages, el)
        v = forme.geometry.verts
        mini = [min(v[k::3]) for k in range(3)]
        maxi = [max(v[k::3]) for k in range(3)]
        lu = [maxi[k] - mini[k] for k in range(3)]
        ecart = max(abs(lu[k] - dims[k]) for k in range(3))
        texte = " × ".join(f"{x:.1f}" for x in lu)
        print(f"REQ-05 {t} : {texte} mm (écart max {ecart:.3f} mm)")
        ok &= ecart <= 1.0
        if t == "IfcWall":
            vol = volume(v, forme.geometry.faces)
            print(f"REQ-05 IfcWall volume : {vol / 1e9:.4f} m³ (attendu {VOLUME_MUR_MM3 / 1e9:.4f}, baie soustraite)")
            ok &= abs(vol - VOLUME_MUR_MM3) / VOLUME_MUR_MM3 < 1e-6

    print("=> " + ("OK" if ok else "ÉCHEC"))
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
