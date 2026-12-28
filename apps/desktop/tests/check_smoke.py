#!/usr/bin/env python3
"""Vérifie le rapport de l'essai de démarrage (S14.1/REQ-02, REQ-03, REQ-09, REQ-14).

Usage : python3 check_smoke.py smoke.json
"""
import json
import sys


def problems(r):
    out = []
    if r.get("panels") != ["toolbar", "views", "rail", "side", "commandbar", "status"]:
        out.append(f"panneaux : {r.get('panels')}")
    log = r.get("log", [])
    if "project.open" not in log and "file.open_any" not in log:
        out.append(f"project.open absent du journal : {log}")
    status = r.get("status") or {}
    if status.get("project") != "Maison d'essai":
        out.append(f"projet ouvert : {status.get('project')}")
    if status.get("modified") and not r.get("scenario"):
        out.append("projet marqué modifié juste après l'ouverture")
    frame = r.get("frame")
    if not frame or frame[0] < 100 or frame[1] < 100:
        out.append(f"image de la vue : {frame}")
    # macOS : contenu étendu sous la barre de titre, donc haut de la fenêtre couvert.
    if r.get("os") == "macos":
        bars = r.get("title_bars") or {}
        for window in ("main", "preferences", "compare", "export"):
            if not (bars.get(window) or 0) > 0:
                out.append(f"fenêtre {window} : contenu sous la barre de titre ({bars.get(window)})")
    if not (r.get("levels") or {}).get("levels"):
        out.append("sélecteur de niveau vide")
    if r.get("scenario"):
        log = r.get("log", [])
        for command in ("wall.create", "selection.set"):
            if command not in log:
                out.append(f"{command} absent du journal après le scénario : {log}")
        # Deux pas de 300 mm depuis le milieu de la pièce de 8 × 6 m : une flèche après le bouton
        # Visiter, une après un clic dans la 3D (S24.24/REQ-05).
        walk = r.get("view3d") or {}
        x, y = (walk.get("position") or [0, 0])[:2]
        steps = ((x - 4000) ** 2 + (y - 3000) ** 2) ** 0.5
        if walk.get("mode") != "walk" or abs(steps - 600) > 5:
            out.append(f"visite de la 3D : 600 mm attendus, {steps:.0f} parcourus ({walk.get('mode')})")
        # F tapé juste après le clic sur l'outil Porte : la porte s'ouvre de l'autre côté.
        doors = (r.get("openings") or {}).get("openings", [])
        if [d.get("opens_to") for d in doors] != ["right"]:
            out.append(f"porte inversée par F attendue : {doors}")
        # Suppr et une lettre d'outil ont été tapés dans la fenêtre Préférences.
        if "edit.delete" in log:
            out.append("Suppr tapé dans les Préférences a supprimé la sélection du plan")
        tool = (r.get("status") or {}).get("tool")
        if tool != "select":
            out.append(f"outil après une lettre tapée dans les Préférences : {tool}")
        form = r.get("inspector") or {}
        if form.get("command") != "wall.update":
            out.append(f"inspecteur du mur attendu : {form.get('command')}")
        names = [f.get("name") for f in form.get("fields", [])]
        for name in ("thickness", "height", "alignment"):
            if name not in names:
                out.append(f"champ {name} absent de l'inspecteur : {names}")
    return out


def main():
    r = json.load(open(sys.argv[1], encoding="utf-8"))
    bad = problems(r)
    print(f"démarrage : première image après {r.get('startup_ms')} ms ; vue {r.get('frame')}")
    for b in bad:
        print(f"::error::{b}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
