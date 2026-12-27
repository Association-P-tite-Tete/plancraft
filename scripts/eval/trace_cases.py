#!/usr/bin/env python3
"""Génère les cas du banc d'évaluation du décalque (S13.1/REQ-06) dans tests/eval/trace/.

Trois maisons fictives, décrites ici par leurs murs (axes) et leurs ouvertures, donnent chacune :
- `reference.plancraft` : le projet de référence, construit par `plancraft-cli run` (registre de
  commandes, comme un agent) ;
- un plan à décalquer, dessiné par ce script à partir de la même description :
  - `pdf-vectoriel/plan.pdf` : PDF vectoriel au 1:50 (murs pochés, baies, chaînes de cotes) ;
  - `scan/plan.jpg` : un autre plan, imprimé puis numérisé (rasterisé à 150 dpi par pdftoppm,
    penché, bruité, flouté, JPEG) ;
  - `croquis/plan.jpg` : croquis à main levée, pas à l'échelle, photographié de biais ; seules
    les cotes font foi.
- `case.json` : consignes de l'agent et métadonnées du cas.

Les cotes sont des cotes d'axe (d'axe de mur à axe de mur), en mètres. L'origine du projet est
l'angle sud-ouest des axes des murs extérieurs, x vers l'est, y vers le nord.

Usage : python3 scripts/eval/trace_cases.py [--cli target/release/plancraft-cli]
Dépendances : Pillow, pdftoppm (poppler). Le résultat est déterministe (aléa à graine fixe).
"""
import argparse
import json
import math
import pathlib
import random
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "tests" / "eval" / "trace"
FONT = ROOT / "data" / "fonts" / "DejaVuSans.ttf"

EXT, INT = 250.0, 100.0

# Maison : murs (départ, arrivée, épaisseur) et ouvertures (mur, distance depuis le départ du mur
# jusqu'au tableau, largeur, hauteur, type). Les murs extérieurs forment une polyligne fermée.
HOUSES = {
    "pdf-vectoriel": {
        "outline": [[0, 0], [10000, 0], [10000, 8000], [0, 8000]],
        "inner": [((4000, 0), (4000, 8000)), ((0, 4500), (4000, 4500)), ((4000, 3500), (10000, 3500))],
        "openings": [
            (0, 1500, 900, 2150, "door"),
            (0, 6000, 1800, 1250, "window"),
            (1, 4500, 1200, 1250, "window"),
            (2, 2000, 2400, 2150, "window"),
            (3, 1000, 1000, 1250, "window"),
            (4, 5500, 830, 2040, "door"),
            (5, 2800, 830, 2040, "door"),
            (6, 2600, 830, 2040, "door"),
        ],
    },
    "scan": {
        "outline": [[0, 0], [8500, 0], [8500, 6000], [5000, 6000], [5000, 9000], [0, 9000]],
        "inner": [((0, 4000), (5000, 4000)), ((5000, 0), (5000, 6000))],
        "openings": [
            (0, 1200, 1400, 1250, "window"),
            (0, 5800, 900, 2150, "door"),
            (1, 2500, 1200, 1250, "window"),
            (3, 1000, 800, 1000, "window"),
            (4, 2000, 1800, 2150, "window"),
            (5, 3000, 1200, 1250, "window"),
            (6, 2000, 830, 2040, "door"),
            (7, 1500, 830, 2040, "door"),
        ],
    },
    "croquis": {
        "outline": [[0, 0], [7000, 0], [7000, 5500], [0, 5500]],
        "inner": [((3500, 0), (3500, 5500))],
        "openings": [
            (0, 1000, 900, 2150, "door"),
            (0, 4500, 1400, 1250, "window"),
            (2, 1500, 1200, 1250, "window"),
            (4, 2000, 830, 2040, "door"),
        ],
    },
}

INSTRUCTIONS = (
    "Décalque ce plan dans le document PlanCraft `{doc}` (niveau `{level}`) : murs et ouvertures. "
    "Les cotes sont des cotes d'axe, en mètres. Murs extérieurs : 250 mm ; cloisons : 100 mm. "
    "Place l'angle sud-ouest des axes des murs extérieurs à l'origine (0, 0), x vers l'est (droite "
    "du plan), y vers le nord (haut du plan). Les portes extérieures ont une hauteur de 2 150 mm, les "
    "portes intérieures 2 040 mm, les fenêtres 1 250 mm sauf indication. Le fichier du plan est "
    "`{path}`. Suis la procédure de la ressource plancraft://guides/trace-from-plan. Quand tu as "
    "fini, réponds par un court bilan."
)


def walls(house):
    """Murs `(a, b, épaisseur)` : périmètre fermé puis cloisons."""
    pts = house["outline"]
    out = [(tuple(pts[i]), tuple(pts[(i + 1) % len(pts)]), EXT) for i in range(len(pts))]
    out += [(a, b, INT) for a, b in house["inner"]]
    return out


# --- Projet de référence -------------------------------------------------------------------


def reference_script(house, path):
    n_out = len(house["outline"])
    steps = [
        {"id": "p", "command": "project.new", "input": {"name": "Référence"}},
        {"id": "l", "command": "level.list", "input": {"doc": "$ref:p.doc"}},
        {
            "id": "w",
            "command": "wall.create",
            "input": {
                "doc": "$ref:p.doc",
                "level_id": "$ref:l.levels.0.level_id",
                "points": house["outline"],
                "closed": True,
                "thickness": EXT,
            },
        },
    ]
    for i, (a, b) in enumerate(house["inner"]):
        steps.append(
            {
                "id": f"i{i}",
                "command": "wall.create",
                "input": {
                    "doc": "$ref:p.doc",
                    "level_id": "$ref:l.levels.0.level_id",
                    "points": [list(a), list(b)],
                    "thickness": INT,
                },
            }
        )
    for wi, off, width, height, kind in house["openings"]:
        wall = f"$ref:w.wall_ids.{wi}" if wi < n_out else f"$ref:i{wi - n_out}.wall_ids.0"
        steps.append(
            {
                "command": "door.place" if kind == "door" else "window.place",
                "input": {
                    "doc": "$ref:p.doc",
                    "wall_id": wall,
                    "offset": off,
                    "width": width,
                    "height": height,
                    "kind": "swing"
                    if kind == "door"
                    else "french_door"
                    if height >= 2000
                    else ("double" if width > 1000 else "single"),
                },
            }
        )
    steps.append({"command": "project.save", "input": {"doc": "$ref:p.doc", "path": str(path)}})
    return {"version": 1, "steps": steps}


def build_reference(cli, house, path):
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
        json.dump(reference_script(house, path), f)
    r = subprocess.run([cli, "run", f.name], capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"référence {path} : {r.stdout}\n{r.stderr}")


# --- Dessin --------------------------------------------------------------------------------


def unit(a, b):
    dx, dy = b[0] - a[0], b[1] - a[1]
    n = math.hypot(dx, dy)
    return (dx / n, dy / n), n


def drawing(house):
    """Primitives en mm du projet : polygones pleins (murs), traits fins (baies, cotes) et textes
    `(texte, position, angle en degrés)`."""
    polys, lines, texts = [], [], []
    ws = walls(house)
    cuts = {}
    for wi, off, width, _, kind in house["openings"]:
        cuts.setdefault(wi, []).append((off, off + width, kind))
    for wi, (a, b, t) in enumerate(ws):
        d, length = unit(a, b)
        n = (-d[1], d[0])
        ext = t / 2 if t == EXT else 0.0
        spans, start = [], -ext
        for c0, c1, _ in sorted(cuts.get(wi, [])):
            spans.append((start, c0))
            start = c1
        spans.append((start, length + ext))
        P = lambda s, o: (a[0] + d[0] * s + n[0] * o, a[1] + d[1] * s + n[1] * o)  # noqa: E731
        for s0, s1 in spans:
            polys.append([P(s0, -t / 2), P(s1, -t / 2), P(s1, t / 2), P(s0, t / 2)])
        for c0, c1, kind in cuts.get(wi, []):
            if kind == "window":
                for o in (-t / 2, 0.0, t / 2):
                    lines.append([P(c0, o), P(c1, o)])
            else:
                # Vantail ouvert à 90° et son arc.
                lines.append([P(c0, t / 2), P(c0, t / 2 + (c1 - c0))])
                arc = [
                    P(c0 + (c1 - c0) * math.cos(k * math.pi / 24), t / 2 + (c1 - c0) * math.sin(k * math.pi / 24))
                    for k in range(13)
                ]
                lines.append(arc)
        # Chaîne de cotes d'axe, à l'extérieur (droite du tracé) des murs du périmètre, d'un côté
        # des cloisons.
        marks = [0.0] + [x for c0, c1, _ in sorted(cuts.get(wi, [])) for x in (c0, c1)] + [length]
        o = -(t / 2 + 700) if t == EXT else -(t / 2 + 350)
        lines.append([P(0, o), P(length, o)])
        for m in marks:
            lines.append([P(m - 80, o - 80), P(m + 80, o + 80)])
            lines.append([P(m, o - 150), P(m, o + 150)])
        angle = math.degrees(math.atan2(d[1], d[0]))
        flip = angle <= -90 or angle > 90
        for m0, m1 in zip(marks, marks[1:]):
            if m1 - m0 < 1:
                continue
            label = f"{(m1 - m0) / 1000:.2f}".replace(".", ",")
            off = o - 180 if flip else o + 120
            texts.append((label, P((m0 + m1) / 2, off), angle + (180 if flip else 0)))
    return polys, lines, texts


def bbox(polys, lines):
    pts = [p for poly in polys for p in poly] + [p for ln in lines for p in ln]
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    return min(xs), min(ys), max(xs), max(ys)


def write_pdf(house, path, scale=50.0, note=None, extra=None):
    """PDF vectoriel au 1:`scale`, une page A4 paysage, texte Helvetica.

    `note` : texte du bas de page (murs et cloisons par défaut) ; `extra` : `(traits, textes)`
    ajoutés au dessin de la maison (escaliers, noms des pièces), en mm du projet, sans accent."""
    polys, lines, texts = drawing(house)
    x0, y0, x1, y1 = bbox(polys, lines)
    if extra:
        lines, texts = lines + extra[0], texts + extra[1]
    note = note or f"Murs exterieurs 25 cm, cloisons 10 cm - cotes d'axe en m - 1:{scale:.0f}"
    k = 72.0 / 25.4 / scale  # pt par mm du projet
    W, H = 842.0, 595.0
    mx = (W - (x1 - x0) * k) / 2 - x0 * k
    my = (H - (y1 - y0) * k) / 2 - y0 * k
    T = lambda p: (p[0] * k + mx, p[1] * k + my)  # noqa: E731
    ops = ["0.25 g"]
    for poly in polys:
        q = [T(p) for p in poly]
        ops.append(f"{q[0][0]:.3f} {q[0][1]:.3f} m " + " ".join(f"{x:.3f} {y:.3f} l" for x, y in q[1:]) + " h f")
    ops.append("0 G 0.35 w")
    for ln in lines:
        q = [T(p) for p in ln]
        ops.append(f"{q[0][0]:.3f} {q[0][1]:.3f} m " + " ".join(f"{x:.3f} {y:.3f} l" for x, y in q[1:]) + " S")
    ops.append("0 g")
    for text, p, ang in texts:
        x, y = T(p)
        c, s = math.cos(math.radians(ang)), math.sin(math.radians(ang))
        # Texte centré : largeur Helvetica d'un chiffre 0,556 em, virgule 0,278 em ; corps 7 pt.
        w = sum(0.278 if ch == "," else 0.556 for ch in text) * 7
        x -= c * w / 2
        y -= s * w / 2
        ops.append(f"BT /F1 7 Tf {c:.5f} {s:.5f} {-s:.5f} {c:.5f} {x:.3f} {y:.3f} Tm ({text}) Tj ET")
    ops.append(f"BT /F1 9 Tf 40 40 Td ({note}) Tj ET")
    content = "\n".join(ops)
    objs = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W:.0f} {H:.0f}] /Contents 4 0 R "
        "/Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica "
        "/Encoding /WinAnsiEncoding >> >> >> >>",
        f"<< /Length {len(content.encode())} >>\nstream\n{content}\nendstream",
    ]
    out = bytearray(b"%PDF-1.7\n")
    offsets = []
    for i, o in enumerate(objs):
        offsets.append(len(out))
        out += f"{i + 1} 0 obj\n{o}\nendobj\n".encode()
    xref = len(out)
    out += f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n".encode()
    for off in offsets:
        out += f"{off:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    path.write_bytes(bytes(out))


def scan(pdf, path, rng):
    """Impression numérisée : 150 dpi, gris, penchée de 1,2°, bruit, flou, JPEG."""
    from PIL import Image, ImageFilter

    with tempfile.TemporaryDirectory() as d:
        subprocess.run(["pdftoppm", "-r", "150", "-gray", "-png", "-singlefile", str(pdf), f"{d}/p"], check=True)
        img = Image.open(f"{d}/p.png").convert("L")
    img = img.rotate(1.2, resample=Image.BICUBIC, expand=True, fillcolor=255)
    img = img.filter(ImageFilter.GaussianBlur(0.7))
    px = img.load()
    w, h = img.size
    for y in range(h):
        for x in range(w):
            v = px[x, y] * 0.92 + 12 + rng.gauss(0, 9)
            px[x, y] = max(0, min(255, int(v)))
    img.save(path, "JPEG", quality=70)


def sketch(house, path, rng):
    """Croquis à main levée : traits doubles tremblés, pas à l'échelle (±6 %), cotes écrites,
    photo de biais (perspective), papier grisé, JPEG."""
    from PIL import Image, ImageDraw, ImageFilter, ImageFont

    polys, lines, texts = drawing(house)
    sx, sy = 1.0 + rng.uniform(-0.06, 0.06), 1.0 + rng.uniform(-0.06, 0.06)
    x0, y0, x1, y1 = bbox(polys, lines)
    k = 0.11  # pixels par mm
    W, H = int((x1 - x0) * k * sx) + 240, int((y1 - y0) * k * sy) + 240
    img = Image.new("L", (W, H), 238)
    dr = ImageDraw.Draw(img)
    T = lambda p: ((p[0] - x0) * k * sx + 120, H - ((p[1] - y0) * k * sy + 120))  # noqa: E731

    def wobbly(a, b, width):
        n = max(2, int(math.hypot(b[0] - a[0], b[1] - a[1]) / 25))
        pts = [
            (a[0] + (b[0] - a[0]) * i / n + rng.gauss(0, 0.8), a[1] + (b[1] - a[1]) * i / n + rng.gauss(0, 0.8))
            for i in range(n + 1)
        ]
        dr.line(pts, fill=35, width=width)

    for poly in polys:
        q = [T(p) for p in poly]
        # Faces longues seulement (deux traits par mur), le croquis ne poche pas.
        for i in range(4):
            a, b = q[i], q[(i + 1) % 4]
            wobbly(a, b, 2)
    for ln in lines:
        q = [T(p) for p in ln]
        for a, b in zip(q, q[1:]):
            wobbly(a, b, 1)
    font = ImageFont.truetype(str(FONT), 15)
    for text, p, ang in texts:
        x, y = T(p)
        tw = int(font.getlength(text)) + 4
        tile = Image.new("L", (tw, 20), 0)
        ImageDraw.Draw(tile).text((2, 0), text, fill=255, font=font)
        tile = tile.rotate(ang + rng.uniform(-3, 3), expand=True, resample=Image.BICUBIC)
        img.paste(40, (int(x - tile.width / 2), int(y - tile.height / 2)), tile)
    # Photo de biais : trapèze léger.
    m = 0.04
    coeffs = _perspective(
        [(0, 0), (W, 0), (W, H), (0, H)],
        [(W * m, H * 0.02), (W * (1 - m / 2), 0), (W, H), (0, H * (1 - m))],
    )
    img = img.transform((W, H), Image.PERSPECTIVE, coeffs, Image.BICUBIC, fillcolor=200)
    img = img.filter(ImageFilter.GaussianBlur(0.6))
    img.save(path, "JPEG", quality=75)


def _perspective(src, dst):
    """Coefficients PIL de la perspective qui envoie `dst` sur `src` (8 inconnues)."""
    import itertools

    rows, rhs = [], []
    for (x, y), (u, v) in zip(src, dst):
        rows.append([u, v, 1, 0, 0, 0, -x * u, -x * v])
        rhs.append(x)
        rows.append([0, 0, 0, u, v, 1, -y * u, -y * v])
        rhs.append(y)
    # Élimination de Gauss.
    n = 8
    a = [r + [b] for r, b in zip(rows, rhs)]
    for c, r in itertools.product(range(n), [None]):
        p = max(range(c, n), key=lambda i: abs(a[i][c]))
        a[c], a[p] = a[p], a[c]
        for i in range(n):
            if i != c:
                f = a[i][c] / a[c][c]
                a[i] = [x - f * y for x, y in zip(a[i], a[c])]
    return [a[i][n] / a[i][i] for i in range(n)]


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--cli", default=str(ROOT / "target" / "release" / "plancraft-cli"))
    args = ap.parse_args()
    rng = random.Random(1301)
    for name, house in HOUSES.items():
        d = OUT / name
        d.mkdir(parents=True, exist_ok=True)
        build_reference(args.cli, house, d / "reference.plancraft")
        if name == "pdf-vectoriel":
            plan = d / "plan.pdf"
            write_pdf(house, plan)
            kind, media = "pdf_vector", "application/pdf"
        elif name == "scan":
            with tempfile.TemporaryDirectory() as t:
                pdf = pathlib.Path(t) / "plan.pdf"
                write_pdf(house, pdf)
                plan = d / "plan.jpg"
                scan(pdf, plan, rng)
            kind, media = "scan", "image/jpeg"
        else:
            plan = d / "plan.jpg"
            sketch(house, plan, rng)
            kind, media = "sketch_photo", "image/jpeg"
        case = {
            "name": name,
            "kind": kind,
            "plan": plan.name,
            "media_type": media,
            "reference": "reference.plancraft",
            "walls": len(walls(house)),
            "openings": len(house["openings"]),
            "scale": 50 if kind != "sketch_photo" else None,
            "instructions": INSTRUCTIONS,
        }
        (d / "case.json").write_text(json.dumps(case, ensure_ascii=False, indent=2) + "\n")
        print(f"{name} : {plan.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
