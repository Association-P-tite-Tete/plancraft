#!/usr/bin/env python3
"""Textures procédurales de la bibliothèque (S06.9/REQ-01).

Chaque texture est dessinée ici, par le projet (aucune image tierce), puis enregistrée en PNG de
256 × 256 pixels raccordable sur ses quatre bords dans `assets/textures/`. Le manifeste
`assets/textures/manifest.json` est réécrit : identifiant, fichier, famille, côté du motif en mm
et licence (CC0, auteur « Projet PlanCraft »).

Usage : `python3 scripts/textures/make_textures.py` (numpy et Pillow). Le résultat est
déterministe : relancer le script ne change aucun octet.
"""
import json
import pathlib

import numpy as np
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "textures"
N = 256


def rng(seed):
    return np.random.default_rng(seed)


def noise(seed, cells, octaves=4):
    """Bruit de valeur périodique (raccordable), dans [0, 1]."""
    r = rng(seed)
    acc = np.zeros((N, N))
    amp, total = 1.0, 0.0
    for o in range(octaves):
        c = cells * (2**o)
        grid = r.random((c, c))
        y = np.arange(N) * c / N
        x0 = np.floor(y).astype(int)
        t = y - x0
        t = t * t * (3 - 2 * t)
        a = x0 % c
        b = (x0 + 1) % c
        rows = grid[a][:, :] * (1 - t)[:, None] + grid[b] * t[:, None]
        layer = rows[:, a] * (1 - t)[None, :] + rows[:, b] * t[None, :]
        acc += amp * layer
        total += amp
        amp *= 0.5
    return acc / total


def save(name, rgb):
    img = Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8), "RGB")
    img.save(OUT / f"{name}.png", optimize=True)


def color(hexa):
    return np.array([int(hexa[i : i + 2], 16) for i in (1, 3, 5)], dtype=float)


def tint(base, shade):
    """Couleur `base` modulée par `shade` (tableau N × N autour de 1)."""
    return base[None, None, :] * shade[:, :, None]


def tiles(seed, cols, rows, base, joint, joint_px=3, vary=0.06, stagger=False):
    """Carreaux ou briques : `cols` × `rows` éléments, joints de `joint_px` pixels."""
    r = rng(seed)
    shade = np.ones((N, N))
    w, h = N / cols, N / rows
    y = np.arange(N)
    x = np.arange(N)
    row = (y // h).astype(int)
    out = np.zeros((N, N, 3))
    for j in range(rows):
        off = (w / 2) if (stagger and j % 2) else 0.0
        col = (((x - off) % N) // w).astype(int)
        k = r.normal(1.0, vary, cols)
        mask_rows = row == j
        shade[mask_rows] = k[col][None, :].repeat(mask_rows.sum(), 0)
    grain = 0.92 + 0.16 * noise(seed + 1, 16, 3)
    out = tint(base, shade * grain)
    # Joints.
    jy = (y % h) < joint_px
    out[jy] = joint
    for j in range(rows):
        off = (w / 2) if (stagger and j % 2) else 0.0
        jx = ((x - off) % w) < joint_px
        sel = (row == j)[:, None] & jx[None, :]
        out[sel] = joint
    return out


def planks(seed, count, base, dark, length_px=None, gap=(0.55, 0.5, 0.45)):
    """Lames de bois parallèles : veinage le long des lames, bouts décalés."""
    r = rng(seed)
    h = N / count
    y = np.arange(N)
    x = np.arange(N)
    lane = (y // h).astype(int)
    vein = noise(seed + 2, 4, 4)
    fine = noise(seed + 3, 32, 2)
    stripes = 0.5 + 0.5 * np.sin((y[:, None] * 0.9 + 20 * vein) * 1.3)
    k = r.normal(1.0, 0.07, count)
    shade = k[lane][:, None] * (0.85 + 0.15 * stripes) * (0.95 + 0.1 * fine)
    out = base[None, None, :] * shade[:, :, None]
    out = out * (1 - 0.25 * (1 - stripes))[:, :, None] + dark[None, None, :] * 0.25 * (
        1 - stripes
    )[:, :, None]
    out[(y % h) < 2] = base * np.array(gap)
    if length_px:
        for j in range(count):
            start = int(r.integers(0, length_px))
            for b in range(start, start + N, length_px):
                xs = np.arange(b, b + 2) % N
                out[int(j * h) : int((j + 1) * h)][:, xs] = base * np.array(gap)
    return out


def speckle(seed, base, amount, cells=64, dots=0.0):
    n = noise(seed, cells, 4)
    out = tint(base, 1 - amount / 2 + amount * n)
    if dots:
        r = rng(seed + 9)
        mask = r.random((N, N)) < dots
        out[mask] *= 0.8
    return out


def stones(seed, base, joint, cells=6):
    """Moellons : cellules de Voronoï périodiques, joints sombres."""
    r = rng(seed)
    pts = r.random((cells * cells, 2)) * N
    y, x = np.mgrid[0:N, 0:N]
    best = np.full((N, N), np.inf)
    second = np.full((N, N), np.inf)
    owner = np.zeros((N, N), dtype=int)
    for i, (px, py) in enumerate(pts):
        dx = np.abs(x - px)
        dy = np.abs(y - py)
        dx = np.minimum(dx, N - dx)
        dy = np.minimum(dy, N - dy)
        d = np.hypot(dx, dy)
        closer = d < best
        second = np.where(closer, best, np.minimum(second, d))
        owner = np.where(closer, i, owner)
        best = np.where(closer, d, best)
    k = r.normal(1.0, 0.09, len(pts))
    grain = 0.9 + 0.2 * noise(seed + 4, 16, 3)
    out = tint(base, k[owner] * grain)
    out[(second - best) < 3.0] = joint
    return out


def roofing(seed, cols, rows, base, vary=0.09, round_=0.0, stagger=True):
    """Couverture : rangs horizontaux, bas de chaque rang (bas de l'image) dans l'ombre du bord ;
    `round_` : galbe des tuiles mécaniques."""
    r = rng(seed)
    w, h = N / cols, N / rows
    y, x = np.mgrid[0:N, 0:N]
    row = (y // h).astype(int)
    off = np.where(stagger & (row % 2 == 1), w / 2, 0.0)
    fx = ((x - off) % N) / w
    col = fx.astype(int) % cols
    fx = fx % 1.0
    fy = (y % h) / h
    k = r.normal(1.0, vary, (rows, cols))
    warm = r.normal(0.0, 0.03, (rows, cols))
    shade = k[row, col] * (0.93 + 0.14 * noise(seed + 1, 16, 3))
    shade = shade * (0.94 + 0.1 * fy)
    # Ombre portée du rang du dessus sur le haut du rang, et chant du bas.
    shade = shade * (1 - 0.42 * np.exp(-(fy * h) / 2.2))
    shade = shade * np.where((fx * w) < 1.6, 0.74, 1.0)
    if round_:
        shade = shade * (1 - round_ / 2 + round_ * np.sin(np.pi * fx))
    out = tint(base, shade)
    out[:, :, 0] *= 1 + warm[row, col]
    return out


def carpet(seed, base):
    n = noise(seed, 128, 2)
    r = rng(seed + 1)
    fibres = r.random((N, N))
    return tint(base, 0.86 + 0.18 * n + 0.08 * fibres)


# Identifiant, famille, côté du motif (mm), matériaux qui l'emploient, dessin.
TEXTURES = [
    ("tile_white_wall", "tile", 600, ["wall_tile_white"],
     lambda: tiles(11, 4, 4, color("#f2f1ec"), color("#cfcbc2"), 2, 0.02)),
    ("tile_grey_floor", "tile", 1200, ["floor_tile_grey"],
     lambda: tiles(12, 2, 2, color("#9a9894"), color("#6f6d69"), 3, 0.05)),
    ("tile_terracotta", "tile", 600, ["terracotta_tile"],
     lambda: tiles(13, 3, 3, color("#b35f3e"), color("#d8cfc0"), 4, 0.1)),
    ("tile_ceramic", "tile", 800, ["tile"],
     lambda: tiles(14, 4, 4, color("#d9d6cf"), color("#a8a49c"), 3, 0.04)),
    ("parquet_oak", "parquet", 1200, ["oak_parquet"],
     lambda: planks(21, 8, color("#c8a271"), color("#8c6239"), 160)),
    ("parquet_walnut", "parquet", 1200, ["walnut_parquet"],
     lambda: planks(22, 8, color("#6e4a30"), color("#3c2616"), 200)),
    ("parquet_planks", "parquet", 1000, ["wood_flooring"],
     lambda: planks(23, 5, color("#b98d5e"), color("#7a5532"), 256)),
    ("brick_red", "brick", 900, ["brick"],
     lambda: tiles(31, 4, 12, color("#a4553a"), color("#cfc6b6"), 4, 0.1, True)),
    ("brick_facing", "brick", 900, ["facing_brick"],
     lambda: tiles(32, 4, 12, color("#9e4b33"), color("#d9d2c4"), 3, 0.12, True)),
    ("block_concrete", "brick", 1000, ["concrete_block"],
     lambda: tiles(33, 2, 5, color("#a3a19b"), color("#c9c6bf"), 3, 0.04, True)),
    ("block_hollow", "brick", 1000, ["hollow_block"],
     lambda: tiles(34, 2, 5, color("#b6633f"), color("#d1c7b5"), 3, 0.06, True)),
    ("stone_rubble", "stone", 1500, ["stone"],
     lambda: stones(41, color("#b0a48c"), color("#7f7766"), 5)),
    ("stone_facing", "stone", 1200, ["natural_stone"],
     lambda: tiles(42, 3, 6, color("#bfae90"), color("#8f8470"), 3, 0.1, True)),
    ("stone_slate", "stone", 1200, ["slate_floor"],
     lambda: tiles(43, 2, 2, color("#4f5559"), color("#2f3336"), 2, 0.08)),
    ("roof_flat_tile", "tile", 1320, ["roof_flat_tile"],
     lambda: roofing(44, 8, 12, color("#9a5340"))),
    ("roof_interlocking_tile", "tile", 1200, ["roof_interlocking_tile"],
     lambda: roofing(45, 6, 4, color("#b3603f"), 0.06, 0.34, False)),
    ("roof_slate", "stone", 1320, ["roof_slate"],
     lambda: roofing(46, 6, 12, color("#565d66"), 0.07)),
    ("render_cement", "render", 1000, ["render"],
     lambda: speckle(51, color("#d8d3c8"), 0.12, 48, 0.02)),
    ("render_lime", "render", 1000, ["lime_render"],
     lambda: speckle(52, color("#e6dcc6"), 0.16, 24, 0.01)),
    ("concrete_raw", "concrete", 1500, ["concrete"],
     lambda: speckle(61, color("#a9a7a1"), 0.22, 16, 0.03)),
    ("concrete_polished", "concrete", 2000, ["polished_concrete"],
     lambda: speckle(62, color("#9a9893"), 0.14, 8)),
    ("concrete_screed", "concrete", 1500, ["screed"],
     lambda: speckle(63, color("#b9b6ae"), 0.1, 32, 0.04)),
    ("wood_osb", "wood", 600, ["osb"],
     lambda: speckle(71, color("#c9a46a"), 0.45, 32, 0.08)),
    ("wood_cladding", "wood", 1200, ["wood_cladding"],
     lambda: planks(72, 6, color("#a77d4f"), color("#6b4a2a"))),
    ("wood_timber", "wood", 1000, ["timber_frame"],
     lambda: planks(73, 2, color("#c19a63"), color("#8a6338"))),
    ("carpet_grey", "carpet", 500, ["carpet_grey"],
     lambda: carpet(81, color("#8a8a88"))),
    ("carpet_beige", "carpet", 500, ["carpet_beige"],
     lambda: carpet(82, color("#c9b99a"))),
]


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    entries = []
    for tid, family, side, materials, draw in TEXTURES:
        save(tid, draw())
        entries.append(
            {
                "id": tid,
                "file": f"{tid}.png",
                "family": family,
                "side_mm": side,
                "materials": materials,
                "license": {
                    "spdx": "CC0-1.0",
                    "author": "Projet PlanCraft",
                    "source_url": "",
                },
                "generator": "scripts/textures/make_textures.py",
            }
        )
    manifest = {
        "comment": "Textures de la bibliothèque (S06.9) : dessinées par le projet "
        "(scripts/textures/make_textures.py), 256 × 256 px raccordables, côté du motif en mm. "
        "Toute texture ajoutée porte une licence CC0 ou CC-BY avec auteur (contrôle "
        "scripts/checks/textures_check.py).",
        "textures": entries,
    }
    (OUT / "manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"{len(entries)} textures écrites dans {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
