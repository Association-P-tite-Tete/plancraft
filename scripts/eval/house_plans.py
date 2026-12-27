#!/usr/bin/env python3
"""Dessine les plans existants du cas de référence R+1 avec cave (S13.5/REQ-01).

Les murs et les ouvertures viennent du projet de référence du corpus (S12.9), lu par le serveur
MCP ; les escaliers, les noms des pièces et les notes viennent de `releve.json`. Un PDF vectoriel
au 1:50 par niveau, dessiné par `trace_cases.write_pdf` (S13.1). Le résultat est déterministe.

Usage : python3 scripts/eval/house_plans.py [--cli target/release/plancraft-cli]
"""
import argparse
import json
import pathlib
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import trace_cases  # noqa: E402
from mcp_agent import Mcp  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]
CASE = ROOT / "tests" / "eval" / "maison-r1"


def kind(opening):
    """Famille d'une ouverture pour `trace_cases.drawing` : seules les fenêtres ont une pose."""
    return "window" if "setting" in opening else "door"


def heights(walls, openings):
    """Hauteur et allège de chaque baie, écrites du côté intérieur du mur."""
    by_id = {w["wall_id"]: w for w in walls}
    texts = []
    for o in openings:
        w = by_id[o["host_wall_id"]]
        d, _ = trace_cases.unit(w["start"], w["end"])
        s = o["offset"] + o["width"] / 2
        n = w["thickness"] / 2 + 130
        p = (w["start"][0] + d[0] * s - d[1] * n, w["start"][1] + d[1] * s + d[0] * n)
        label = f"H {o['height'] / 1000:.2f}" + (f" all. {o['sill'] / 1000:.2f}" if kind(o) == "window" else "")
        angle = 0.0 if abs(d[0]) > abs(d[1]) else 90.0
        texts.append((label.replace(".", ",").replace("all,", "all."), p, angle))
    return texts


def house(walls, openings):
    """Description de `trace_cases` (périmètre, cloisons, ouvertures) d'un niveau du projet."""
    outer = [w for w in walls if w["thickness"] >= trace_cases.EXT]
    inner = [w for w in walls if w["thickness"] < trace_cases.EXT]
    rank = {w["wall_id"]: i for i, w in enumerate(outer + inner)}
    return {
        "outline": [w["start"] for w in outer],
        "inner": [(tuple(w["start"]), tuple(w["end"])) for w in inner],
        "openings": [
            (rank[o["host_wall_id"]], o["offset"], o["width"], o["height"], kind(o)) for o in openings
        ],
    }


def extra(level):
    """Traits et textes ajoutés : escalier ou trémie, cotes de position, noms des pièces."""
    lines, texts = [], []
    stair = level.get("escalier")
    box = stair["emprise"] if stair else level.get("tremie")
    if box:
        (x0, y0), (x1, y1) = box
        lines.append([(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)])
        if stair:
            xm = (x0 + x1) / 2
            lines.append([(xm, y1), (xm, y0 + (x1 - x0) / 2)])
            texts.append((f"{stair['marches']} h", ((x0 + xm) / 2, y1 - 300), 0.0))
        else:
            lines += [[(x0, y0), (x1, y1)], [(x1, y0), (x0, y1)]]
            texts.append(("Vide", ((x0 + x1) / 2, y1 + 120), 0.0))
        for a, b, p, angle in (
            (x0, x1, ((x0 + x1) / 2, y0 - 250), 0.0),
            (y0, y1, (x0 - 250, (y0 + y1) / 2), 90.0),
        ):
            texts.append((f"{(b - a) / 1000:.2f}".replace(".", ","), p, angle))
    for a, b in level.get("cotes", []):
        d, length = trace_cases.unit(a, b)
        lines.append([tuple(a), tuple(b)])
        for x, y in (a, b):
            lines.append([(x - 80, y - 80), (x + 80, y + 80)])
        p = ((a[0] + b[0]) / 2 - d[1] * 120, (a[1] + b[1]) / 2 + d[0] * 120)
        texts.append((f"{length / 1000:.2f}".replace(".", ","), p, 90.0 if abs(d[1]) > 0.5 else 0.0))
    texts += [(r["nom"], tuple(r["point"]), 0.0) for r in level["pieces"]]
    return lines, texts


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--cli", default=str(ROOT / "target" / "release" / "plancraft-cli"))
    ap.add_argument("--out", default=str(CASE), help="dossier du cas")
    args = ap.parse_args()
    survey = json.loads((CASE / "releve.json").read_text(encoding="utf-8"))
    with tempfile.TemporaryDirectory() as tmp:
        mcp = Mcp(args.cli, tmp, "plancraft-plans-maison")
        try:
            doc = mcp.ok("project.open", {"path": str((CASE / survey["reference"]).resolve())})["doc"]
            ids = {x["name"]: x["level_id"] for x in mcp.ok("level.list", {"doc": doc})["levels"]}
            for level in survey["niveaux"]:
                q = {"doc": doc, "level_id": ids[level["nom"]]}
                walls = mcp.ok("wall.list", q)["walls"]
                openings = mcp.ok("opening.list", q)["openings"]
                lines, texts = extra(level)
                path = pathlib.Path(args.out) / level["plan"]
                path.parent.mkdir(parents=True, exist_ok=True)
                trace_cases.write_pdf(
                    house(walls, openings),
                    path,
                    float(survey["echelle"]),
                    level["note"],
                    (lines, texts + heights(walls, openings)),
                )
                print(f"{level['nom']} : {path}")
        finally:
            mcp.close()


if __name__ == "__main__":
    main()
