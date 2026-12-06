#!/usr/bin/env python3
"""Vérifications S00.9 sur les PDF produits (bibliothèque standard seulement).

- REQ-02 : rastérise l'échelle graphique de 5 m à 1270 dpi (50 px/mm) avec poppler et mesure
  sa longueur papier : attendu 100,0 mm à 0,1 mm près.
- REQ-04 : rend la page avec trois lecteurs libres (poppler, MuPDF, Ghostscript), échoue sur
  toute erreur ou tout avertissement, et compare les rendus (part de pixels différents).
- REQ-06 : extrait le texte et vérifie la présence des accents et symboles.

Usage : verifier.py <plan.pdf> [dossier de captures]
"""
import os
import subprocess
import sys
import tempfile

BARRE = (120.0, 720.0)  # mm depuis le coin haut gauche (BARRE_MM dans src/lib.rs)
ATTENDU_MM = 100.0
PX_PAR_MM = 50  # 1270 dpi
# Message de construction de MuPDF (compilé sans lcms2 sur Ubuntu), émis quel que soit le fichier :
# il ne concerne pas le PDF (aucun espace ICC dedans), on l'ignore explicitement.
BRUIT_ENVIRONNEMENT = ["warning: ICC support is not available"]
SYMBOLES = "é è ê à ç ô Œ œ « » ⌀ ² ³ ° ± ×".split()


def pgm(chemin):
    with open(chemin, "rb") as f:
        donnees = f.read()
    champs, pos = [], 0
    while len(champs) < 4:
        while donnees[pos:pos + 1].isspace():
            pos += 1
        if donnees[pos:pos + 1] == b"#":
            pos = donnees.index(b"\n", pos)
            continue
        fin = pos
        while not donnees[fin:fin + 1].isspace():
            fin += 1
        champs.append(donnees[pos:fin])
        pos = fin
    assert champs[0] == b"P5", champs[0]
    l, h = int(champs[1]), int(champs[2])
    return l, h, donnees[pos + 1:]


def lancer(cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    bruit = "\n".join(l for l in (r.stderr + r.stdout).splitlines()
                      if l.strip() and l.strip() not in BRUIT_ENVIRONNEMENT)
    return r.returncode, bruit


def mesurer_barre(pdf, tmp):
    dpi = int(PX_PAR_MM * 25.4)
    x, y = int((BARRE[0] - 5) * PX_PAR_MM), int((BARRE[1] + 1.5) * PX_PAR_MM)
    w = int((ATTENDU_MM + 10) * PX_PAR_MM)
    base = os.path.join(tmp, "barre")
    code, bruit = lancer(["pdftoppm", "-r", str(dpi), "-gray", "-x", str(x), "-y", str(y),
                          "-W", str(w), "-H", "1", "-singlefile", pdf, base])
    assert code == 0, bruit
    l, _, px = pgm(base + ".pgm")
    noirs = [i for i in range(l) if px[i] < 128]
    # Bord gauche de la première case noire ; bord droit de la cinquième (noire).
    return (noirs[-1] - noirs[0] + 1) / PX_PAR_MM


def rendus(pdf, tmp, captures):
    dpi = "50"
    sorties = {
        "poppler": (["pdftoppm", "-r", dpi, "-gray", "-singlefile", pdf, os.path.join(tmp, "poppler")],
                    os.path.join(tmp, "poppler.pgm")),
        "mupdf": (["mutool", "draw", "-q", "-r", dpi, "-c", "gray", "-o", os.path.join(tmp, "mupdf.pgm"), pdf],
                  os.path.join(tmp, "mupdf.pgm")),
        "ghostscript": (["gs", "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=pgmraw", "-r" + dpi,
                         "-o", os.path.join(tmp, "gs.pgm"), pdf], os.path.join(tmp, "gs.pgm")),
    }
    images, ok = {}, True
    for nom, (cmd, fichier) in sorties.items():
        code, bruit = lancer(cmd)
        statut = "ok" if code == 0 and not bruit else "ERREUR"
        ok &= statut == "ok"
        print(f"  {nom:12s} {statut}{(' : ' + bruit[:300]) if bruit else ''}")
        if code == 0:
            images[nom] = pgm(fichier)
            if captures:
                base = os.path.splitext(os.path.basename(pdf))[0]
                lancer(["gs", "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=png16m", "-r40",
                        "-o", os.path.join(captures, f"{base}-ghostscript.png"), pdf]) if nom == "ghostscript" else None
                lancer(["mutool", "draw", "-q", "-r", "40", "-o", os.path.join(captures, f"{base}-mupdf.png"), pdf]) if nom == "mupdf" else None
                lancer(["pdftoppm", "-r", "40", "-png", "-singlefile", pdf, os.path.join(captures, f"{base}-poppler")]) if nom == "poppler" else None
    ref = images.get("poppler")
    for nom, (l, h, px) in images.items():
        if nom == "poppler" or ref is None:
            continue
        if (l, h) != ref[:2]:
            print(f"  {nom} : taille {l}x{h} différente de poppler {ref[0]}x{ref[1]}")
            ok = False
            continue
        diff = sum(1 for a, b in zip(px, ref[2]) if abs(a - b) > 96) / len(px)
        print(f"  {nom} vs poppler : {diff * 100:.3f} % de pixels nettement différents")
        # Les écarts restants sont l'anticrénelage des hachures fines à 50 dpi (voir captures).
        ok &= diff < 0.03
    return ok


def main():
    pdf = sys.argv[1]
    captures = sys.argv[2] if len(sys.argv) > 2 else None
    if captures:
        os.makedirs(captures, exist_ok=True)
    ok = True
    with tempfile.TemporaryDirectory() as tmp:
        print(pdf)
        code, info = lancer(["pdfinfo", pdf])
        a0 = "(A0)" in info
        code, images = lancer(["pdfimages", "-list", pdf])
        vectoriel = len([l for l in images.splitlines() if l.strip()]) <= 2  # en-têtes seulement
        print(f"  REQ-01 format A0 : {'ok' if a0 else 'NON'} ; vectoriel (aucune image) : {'ok' if vectoriel else 'NON'}")
        ok &= a0 and vectoriel
        m = mesurer_barre(pdf, tmp)
        ecart = abs(m - ATTENDU_MM)
        print(f"  REQ-02 échelle graphique 5 m : {m:.2f} mm (attendu {ATTENDU_MM:.1f}, écart {ecart:.2f})")
        ok &= ecart <= 0.1
        print("  REQ-04 lecteurs :")
        ok &= rendus(pdf, tmp, captures)
        code, texte = lancer(["pdftotext", pdf, "-"])
        manquants = [c for c in SYMBOLES if c not in texte]
        print(f"  REQ-06 caractères : {'ok' if not manquants else 'manquants ' + ' '.join(manquants)}")
        ok &= not manquants
    print("  => " + ("OK" if ok else "ÉCHEC"))
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
