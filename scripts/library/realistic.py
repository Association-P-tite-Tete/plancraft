#!/usr/bin/env python3
"""Modèles réalistes de la bibliothèque (S14.23), lus par `render.realistic` seulement.

    python3.13 -m venv /tmp/v && /tmp/v/bin/pip install bpy==5.3.1 pillow
    /tmp/v/bin/python scripts/library/realistic.py CACHE [id…]

Deux origines, jamais d'autre :
- Poly Haven (CC0-1.0, https://polyhaven.com/license) : modèles téléchargés dans CACHE, allégés ;
- modèles construits ici par le projet (licence du projet), habillés de textures Poly Haven (CC0).

Sortie : `assets/library/realistic/<id>.glb`, au plus 1 Mio chacun, et le champ `realistic` du
manifeste. Repère de Blender : x = largeur, -y = devant, z = hauteur, en mètres, objet centré sur
son emprise au sol ; un objet mural a son dos contre +y. L'emprise finale est celle du catalogue.
Une matière dont le nom commence par `tint` prend la couleur choisie pour l'objet.
"""
import json, math, random, subprocess, sys
from pathlib import Path

import bpy  # avant bmesh, qu'il fournit
import bmesh
from mathutils import Matrix, Vector as V
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
LIB = ROOT / "assets/library"
OUT = LIB / "realistic"
CACHE = Path(sys.argv[1]).resolve()
TEX = 512
API = "https://api.polyhaven.com/files/"
PH = "https://polyhaven.com/a/"
PROJECT = {"license": "MIT OR Apache-2.0", "author": "Contributeurs PlanCraft",
           "source": "https://github.com/Association-P-tite-Tete/plancraft"}


# --- Téléchargement -------------------------------------------------------------------------------
def get(url, path):
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["curl", "-sfL", "--retry", "3", "-o", str(path), url], check=True)
    return path


def listing(key):
    return json.loads(get(API + key, CACHE / "listing" / f"{key}.json").read_text())


def fetch_model(key):
    entry = listing(key)["gltf"]["1k"]["gltf"]
    folder = CACHE / "models" / key
    get(entry["url"], folder / f"{key}.gltf")
    for name, inc in entry["include"].items():
        get(inc["url"], folder / name)
    return folder / f"{key}.gltf"


def fetch_texture(key):
    return get(listing(key)["Diffuse"]["1k"]["jpg"]["url"], CACHE / "textures" / f"{key}.jpg")


# --- Matières ---------------------------------------------------------------------------------
IMAGES = CACHE / "work"
IMAGES.mkdir(parents=True, exist_ok=True)


def new_material(name, color=(1, 1, 1), rough=0.6, metal=0.0, image=None):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    if image:
        t = m.node_tree.nodes.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(str(image), check_existing=True)
        m.node_tree.links.new(t.outputs["Color"], b.inputs["Base Color"])
    return m


def tinted(key, tint, mix):
    """Texture rapprochée de la couleur `tint` (sRGB, 0 à 1) ; `mix` = 1 ne garde que le relief."""
    path = IMAGES / f"{key}-{'-'.join(str(round(c * 99)) for c in tint)}-{mix}.jpg"
    if not path.exists():
        im = Image.open(fetch_texture(key)).convert("RGB").resize((TEX, TEX), Image.LANCZOS)
        px = im.resize((1, 1), Image.BOX).getpixel((0, 0))
        mean = sum(px) / 3
        grey = im.convert("L")
        bands = []
        for band, c, m in zip(im.split(), tint, px):
            own = band.point(lambda v, c=c, m=m: min(255, v * c * 255 / max(m, 1)))
            flat = grey.point(lambda v, c=c: min(255, v * c * 255 / mean))
            bands.append(Image.blend(own, flat, mix))
        Image.merge("RGB", bands).save(path, quality=82)
    return path


# nom : (texture, côté du motif en m, couleur, part de couleur unie, rugosité, métal)
SPEC = {
    "tint-linen": ("rough_linen", 0.5, (0.80, 0.77, 0.71), 0.9, 0.95, 0),
    "tint-grey": ("rough_linen", 0.5, (0.47, 0.50, 0.52), 0.9, 0.95, 0),
    "tint-boucle": ("curly_teddy_natural", 0.5, (0.87, 0.84, 0.78), 0.7, 1.0, 0),
    "green": ("rough_linen", 0.5, (0.30, 0.38, 0.32), 0.9, 0.95, 0),
    "ochre": ("rough_linen", 0.5, (0.68, 0.45, 0.27), 0.9, 0.95, 0),
    "sheet": ("stretch_poplin", 0.6, (0.93, 0.92, 0.90), 0.9, 0.9, 0),
    "tint-wool": ("curly_teddy_natural", 1.0, (0.86, 0.82, 0.75), 0.6, 1.0, 0),
    "oak": ("oak_veneer_01", 1.2, (0.74, 0.60, 0.44), 0.2, 0.5, 0),
    "walnut": ("oak_veneer_01", 1.2, (0.42, 0.29, 0.20), 0.3, 0.45, 0),
    "marble": (None, 1, (0.89, 0.88, 0.86), 1, 0.14, 0),
    "terracotta": ("painted_plaster_wall", 0.8, (0.70, 0.45, 0.33), 0.8, 0.9, 0),
    "concrete": ("concrete_floor_02", 1.0, (0.62, 0.61, 0.58), 0.6, 0.85, 0),
    "bark": (None, 1, (0.37, 0.30, 0.24), 1, 1.0, 0),
    "soil": ("brown_mud_leaves_01", 1.0, (0.26, 0.20, 0.15), 0.3, 1.0, 0),
    "tint-front": (None, 1, (0.33, 0.40, 0.36), 1, 0.45, 0),
    "tint-white": (None, 1, (0.90, 0.89, 0.86), 1, 0.45, 0),
    "white": (None, 1, (0.92, 0.91, 0.89), 1, 0.5, 0),
    "ceramic": (None, 1, (0.95, 0.95, 0.94), 1, 0.08, 0),
    "leather": ("rough_linen", 0.25, (0.45, 0.28, 0.18), 0.95, 0.42, 0),
    "black": (None, 1, (0.09, 0.09, 0.10), 1, 0.45, 0),
    "gloss": (None, 1, (0.05, 0.05, 0.06), 1, 0.06, 0),
    "steel": (None, 1, (0.80, 0.81, 0.82), 1, 0.3, 1),
    "chrome": (None, 1, (0.92, 0.92, 0.93), 1, 0.08, 1),
    "brass": (None, 1, (0.82, 0.66, 0.40), 1, 0.25, 1),
    "mirror": (None, 1, (0.96, 0.96, 0.96), 1, 0.02, 1),
    "glass": (None, 1, (0.95, 0.98, 0.97), 1, 0.0, 0),
    "shade": (None, 1, (0.93, 0.89, 0.81), 1, 0.9, 0),
    "leaf-a": (None, 1, (0.33, 0.44, 0.20), 1, 0.6, 0),
    "leaf-b": (None, 1, (0.41, 0.52, 0.25), 1, 0.6, 0),
    "leaf-c": (None, 1, (0.25, 0.35, 0.17), 1, 0.6, 0),
    "conifer": (None, 1, (0.20, 0.31, 0.21), 1, 0.7, 0),
}
MATS = {}


def linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def mat(name):
    if name not in MATS:
        key, _, tint, mix, rough, metal = SPEC[name]
        if key:
            MATS[name] = new_material(name, rough=rough, metal=metal, image=tinted(key, tint, mix))
        else:
            MATS[name] = new_material(name, [linear(c) for c in tint], rough, metal)
    return MATS[name]


# --- Formes -----------------------------------------------------------------------------------
def link(name, me, material, smooth=False):
    o = bpy.data.objects.new(name, me)
    if material:
        me.materials.append(mat(material))
    bpy.context.collection.objects.link(o)
    for f in me.polygons:
        f.use_smooth = smooth
    return o


def from_bm(name, bm, material, smooth=False):
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    return link(name, me, material, smooth)


def box(a, b, m, bevel=0.0, seg=2):
    a, b = V(a), V(b)
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1)
    bm.transform(Matrix.Translation((a + b) / 2) @ Matrix.Diagonal((*(b - a), 1)))
    if bevel:
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=bevel, segments=seg, affect="EDGES", profile=0.5)
    return from_bm("box", bm, m, bool(bevel))


def cyl(c, r, h, m, seg=32, r2=None, axis="z", caps=True):
    """Cylindre ou tronc de cône : `c` = centre du bas."""
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=caps, segments=seg, radius1=r, radius2=r if r2 is None else r2, depth=h)
    bm.transform(Matrix.Translation((0, 0, h / 2)))
    if axis == "x":
        bm.transform(Matrix.Rotation(math.pi / 2, 4, "Y"))
    if axis == "y":
        bm.transform(Matrix.Rotation(-math.pi / 2, 4, "X"))
    bm.transform(Matrix.Translation(V(c)))
    o = from_bm("cyl", bm, m)
    for f in o.data.polygons:
        f.use_smooth = len(f.vertices) == 4
    return o


def lathe(profile, m, c=(0, 0, 0), seg=40, scale=(1, 1), power=2.0):
    """Solide de révolution : `profile` = [(rayon, hauteur)…] ; `power` > 2 rend le tour carré."""
    bm = bmesh.new()
    rows = []
    for r, z in profile:
        row = []
        for i in range(seg):
            a = 2 * math.pi * i / seg
            x, y = math.cos(a), math.sin(a)
            k = (abs(x) ** power + abs(y) ** power) ** (-1 / power)
            row.append(bm.verts.new((c[0] + r * x * k * scale[0], c[1] + r * y * k * scale[1], c[2] + z)))
        rows.append(row)
    for a, b in zip(rows, rows[1:]):
        for i in range(seg):
            j = (i + 1) % seg
            bm.faces.new((a[i], a[j], b[j], b[i]))
    for row, flip in ((rows[0], True), (rows[-1], False)):
        bm.faces.new(row[::-1] if flip else row)
    return from_bm("lathe", bm, m, True)


def tube(points, r, m, seg=6):
    c = bpy.data.curves.new("tube", "CURVE")
    c.dimensions = "3D"
    c.bevel_depth, c.bevel_resolution, c.resolution_u, c.use_fill_caps = r, 2, seg, True
    s = c.splines.new("BEZIER")
    s.bezier_points.add(len(points) - 1)
    for q, p in zip(s.bezier_points, points):
        q.co = p
        q.handle_left_type = q.handle_right_type = "AUTO"
    c.materials.append(mat(m))
    o = bpy.data.objects.new("tube", c)
    bpy.context.collection.objects.link(o)
    return o


def soft(c, size, m, rot=0, puff=0.35, tilt=0, cuts=7):
    """Coussin : boîte gonflée au milieu, coins pincés."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=2)
    bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=cuts, use_grid_fill=True)
    for v in bm.verts:
        x, y, z = v.co
        k = max(0, (1 - abs(x) ** 3.2) * (1 - abs(y) ** 3.2))
        v.co.z = z * (1 - puff + puff * k ** 0.5)
        e = 0.06 * puff
        v.co.x *= 1 - e * abs(y) ** 4
        v.co.y *= 1 - e * abs(x) ** 4
    bm.transform(Matrix.Translation(V(c)) @ Matrix.Rotation(math.radians(rot), 4, "Z")
                 @ Matrix.Rotation(math.radians(tilt), 4, "X")
                 @ Matrix.Diagonal((size[0] / 2, size[1] / 2, size[2] / 2, 1)))
    o = from_bm("soft", bm, m, True)
    s = o.modifiers.new("s", "SUBSURF")
    s.levels = s.render_levels = 1
    return o


# --- Salon, repas ---------------------------------------------------------------------------------
def sofa(w, d, h, m="tint-linen", seats=None):
    seats = seats or (2 if w < 2.3 else 3)
    arm = 0.17
    box((-w / 2, -d / 2 + 0.02, 0.10), (w / 2, d / 2, 0.29), m, 0.03)
    box((-w / 2, d / 2 - 0.22, 0.12), (w / 2, d / 2, h - 0.10), m, 0.07, 4)
    for s in (-1, 1):
        x = s * (w / 2 - arm / 2)
        box((x - arm / 2, -d / 2, 0.12), (x + arm / 2, d / 2, 0.58), m, 0.06, 4)
    iw = (w - 2 * arm) / seats
    for i in range(seats):
        x = -w / 2 + arm + iw * (i + 0.5)
        soft((x, -0.09, 0.37), (iw - 0.006, d - 0.22, 0.19), m, puff=0.28)
        soft((x, d / 2 - 0.27, 0.66), (iw - 0.02, 0.50, 0.21), m, puff=0.45, tilt=78)
    soft((-w / 2 + arm + 0.22, d / 2 - 0.44, 0.63), (0.44, 0.44, 0.16), "green", 8, 0.8, 66)
    soft((w / 2 - arm - 0.22, d / 2 - 0.43, 0.63), (0.44, 0.44, 0.16), "ochre", -10, 0.8, 66)
    legs(w - 0.16, d - 0.16, 0.12, "oak", 0.02)


def legs(w, d, h, m, r, r2=None):
    for x in (-w / 2, w / 2):
        for y in (-d / 2, d / 2):
            cyl((x, y, 0), r if r2 is None else r2, h, m, 16, r)


def sofa_corner(w, d, h):
    m = "tint-grey"
    D = 0.92
    y0 = d / 2 - D
    box((-w / 2, y0, 0.10), (w / 2, d / 2, 0.29), m, 0.03)
    box((-w / 2, d / 2 - 0.22, 0.12), (w / 2, d / 2, h - 0.10), m, 0.07, 4)
    box((-w / 2, -d / 2, 0.10), (-w / 2 + D, y0 + 0.05, 0.29), m, 0.03)
    box((-w / 2, -d / 2 + 0.02, 0.12), (-w / 2 + 0.20, d / 2, h - 0.10), m, 0.07, 4)
    box((w / 2 - 0.17, y0, 0.12), (w / 2, d / 2, 0.58), m, 0.06, 4)
    iw = (w - 0.20 - 0.17) / 3
    for i in range(3):
        x = -w / 2 + 0.20 + iw * (i + 0.5)
        long = i == 0
        lo, hi = (-d / 2 + 0.02 if long else y0 + 0.01), d / 2 - 0.20
        soft((x, (lo + hi) / 2, 0.37), (iw - 0.006, hi - lo, 0.19), m, puff=0.28)
        soft((x, d / 2 - 0.27, 0.66), (iw - 0.02, 0.50, 0.21), m, puff=0.45, tilt=78)
    soft((-w / 2 + 0.44, d / 2 - 0.45, 0.63), (0.44, 0.44, 0.16), "ochre", 12, 0.8, 66)
    soft((w / 2 - 0.40, d / 2 - 0.43, 0.63), (0.44, 0.44, 0.16), "green", -8, 0.8, 66)


def pouf(w, d, h):
    lathe([(0.02, 0.0), (0.44, 0.0), (0.49, 0.05), (0.5, h * 0.5), (0.49, h - 0.07), (0.44, h - 0.01), (0.02, h)],
          "tint-boucle", scale=(w, d))


def rug(w, d, h, round_=False):
    if round_:
        lathe([(0.02, 0.0), (0.5, 0.0), (0.5, h * 0.7), (0.495, h), (0.02, h)], "tint-wool", scale=(w, d), seg=64)
    else:
        box((-w / 2, -d / 2, 0), (w / 2, d / 2, h), "tint-wool", h * 0.4)


BOOKS = [("ochre", 1), ("green", 1), ("white", 1), ("black", 1), ("terracotta", 1), ("tint-linen", 1)]


def books(x0, x1, y, z, h, seed, depth=0.19):
    r = random.Random(seed)
    x = x0
    while x < x1 - 0.03:
        t = r.uniform(0.018, 0.045)
        bh = h * r.uniform(0.72, 0.96)
        box((x, y - depth * r.uniform(0.75, 1), z), (x + t - 0.0015, y, z + bh), r.choice(BOOKS)[0])
        x += t


def vase(c, r, h, m):
    lathe([(r * 0.55, 0), (r * 0.8, h * 0.08), (r, h * 0.38), (r * 0.75, h * 0.7), (r * 0.38, h * 0.86),
           (r * 0.45, h), (r * 0.36, h), (r * 0.3, h * 0.86)], m, c, 28)


def bookcase(w, d, h, seed=1):
    t = 0.022
    for x in (-w / 2, w / 2 - t):
        box((x, -d / 2, 0), (x + t, d / 2, h), "oak", 0.002)
    box((-w / 2 + t, d / 2 - 0.008, 0.06), (w / 2 - t, d / 2, h - 0.02), "oak")
    bays = 2 if w > 1.2 else 1
    if bays == 2:
        box((-t / 2, -d / 2 + 0.003, 0.06), (t / 2, d / 2, h - 0.02), "oak")
    n = 5
    step = (h - 0.06 - t) / n
    r = random.Random(seed)
    for k in range(n + 1):
        z = 0.06 + k * step
        box((-w / 2 + t, -d / 2 + 0.003, z), (w / 2 - t, d / 2, z + t), "oak", 0.002)
        if k == n:
            break
        for b in range(bays):
            bw = (w - 2 * t) / bays
            x0 = -w / 2 + t + b * bw + 0.02
            full = bw - 0.05
            kind = (k + b * 2 + seed) % 4
            y = d / 2 - 0.05
            if kind in (0, 2):
                books(x0, x0 + full * r.uniform(0.55, 0.8), y, z + t, step - t, r.random())
                if kind == 2:
                    vase((x0 + full * 0.9, 0, z + t), 0.055, 0.17, "ceramic")
            elif kind == 1:
                vase((x0 + full * 0.2, 0, z + t), 0.075, 0.24, "terracotta")
                books(x0 + full * 0.45, x0 + full, y, z + t, step - t, r.random())
            else:
                box((x0 + 0.03, -d / 2 + 0.05, z + t), (x0 + full - 0.03, d / 2 - 0.04, z + t + step * 0.55), "tint-linen", 0.015)


def fronts(x0, x1, z0, z1, y, cols, rows, m, handle="brass", t=0.019, gap=0.003, vertical=None):
    """Façades posées devant le plan `y` (vers -y), avec boutons de tirage fins."""
    cw, rh = (x1 - x0) / cols, (z1 - z0) / rows
    for i in range(cols):
        for k in range(rows):
            a = (x0 + i * cw + gap / 2, y - t, z0 + k * rh + gap / 2)
            b = (x0 + (i + 1) * cw - gap / 2, y, z0 + (k + 1) * rh - gap / 2)
            box(a, b, m, 0.0015, 1)
            if not handle:
                continue
            if vertical:
                hx = b[0] - 0.04 if (i % 2 == 0 and cols > 1) or (cols == 1) else a[0] + 0.04
                l = min(0.18, (b[2] - a[2]) * 0.5)
                zc = {"top": b[2] - 0.06 - l, "bottom": a[2] + 0.06, "middle": (a[2] + b[2]) / 2 - l / 2}[vertical]
                bar((hx, a[1] - 0.028, zc), (hx, a[1] - 0.028, zc + l), a[1], handle)
            else:
                l = min(0.18, (b[0] - a[0]) * 0.5)
                xc = (a[0] + b[0]) / 2
                z = b[2] - 0.045
                bar((xc - l / 2, a[1] - 0.028, z), (xc + l / 2, a[1] - 0.028, z), a[1], handle)


def bar(p, q, y, m):
    p, q = V(p), V(q)
    axis = "z" if abs(q.z - p.z) > 1e-6 else "x"
    cyl(p, 0.005, (q - p).length, m, 10, axis=axis)
    for c in (p.lerp(q, 0.12), p.lerp(q, 0.88)):
        cyl((c.x, c.y, c.z), 0.004, y - c.y, m, 8, axis="y")


def low_unit(w, d, h, cols, rows, m="tint-white", top="oak", foot=0.12):
    box((-w / 2, -d / 2 + 0.02, foot), (w / 2, d / 2, h - 0.02), top, 0.002)
    box((-w / 2, -d / 2, h - 0.022), (w / 2, d / 2, h), top, 0.003)
    fronts(-w / 2 + 0.012, w / 2 - 0.012, foot + 0.012, h - 0.028, -d / 2 + 0.02, cols, rows, m)
    legs(w - 0.2, d - 0.14, foot + 0.01, "black", 0.011)


def sideboard(w, d, h):
    low_unit(w, d, h, 3, 1, "oak", "oak", 0.16)


def tv_wall(w, d, h):
    box((-w / 2, -d / 2, 0), (w / 2, d / 2 - 0.012, h), "black", 0.004)
    box((-w / 2 + 0.008, -d / 2 - 0.0015, 0.014), (w / 2 - 0.008, -d / 2 + 0.002, h - 0.008), "gloss")
    box((-w / 4, d / 2 - 0.02, h * 0.25), (w / 4, d / 2, h * 0.75), "black")


def tv(w, d, h):
    box((-w / 2, -0.02, 0.075), (w / 2, 0.02, h), "black", 0.004)
    box((-w / 2 + 0.008, -0.0215, 0.09), (w / 2 - 0.008, -0.018, h - 0.008), "gloss")
    for s in (-1, 1):
        box((s * w * 0.32 - 0.02, -d / 2, 0), (s * w * 0.32 + 0.02, d / 2, 0.012), "black", 0.004)
        box((s * w * 0.32 - 0.012, -0.015, 0.01), (s * w * 0.32 + 0.012, 0.015, 0.09), "black")


def painting(w, h):
    """Tableau abstrait dessiné ici : aplats et courbes, tons de la maison."""
    path = IMAGES / "painting.png"
    k = 512
    im = Image.new("RGB", (k, int(k * h / w)), (235, 228, 214))
    dr = ImageDraw.Draw(im)
    H = im.height
    for c, pts in (((198, 134, 92), 0.55), ((72, 92, 80), 0.72), ((222, 190, 146), 0.84)):
        line = [(x, H * pts + H * 0.09 * math.sin(x / k * 5.2 + pts * 9)) for x in range(k + 1)]
        dr.polygon(line + [(k, H), (0, H)], fill=c)
    dr.ellipse((k * 0.60, H * 0.13, k * 0.60 + H * 0.30, H * 0.43), fill=(190, 84, 54))
    im.save(path)
    return path


def picture(o_w, o_d, o_h):
    w, d, h = o_w, o_d, o_h
    f = 0.018
    for a, b in (((-w / 2, 0), (w / 2, f)), ((-w / 2, h - f), (w / 2, h)), ((-w / 2, f), (-w / 2 + f, h - f)),
                 ((w / 2 - f, f), (w / 2, h - f))):
        box((a[0], -d / 2, a[1]), (b[0], d / 2, b[1]), "oak", 0.002, 1)
    me = bpy.data.meshes.new("art")
    y = -d / 2 + 0.008
    me.from_pydata([(-w / 2 + f, y, f), (w / 2 - f, y, f), (w / 2 - f, y, h - f), (-w / 2 + f, y, h - f)], [], [(0, 1, 2, 3)])
    u = me.uv_layers.new()
    for i, c in enumerate([(0, 0), (1, 0), (1, 1), (0, 1)]):
        u.data[i].uv = c
    o = link("keep-uv", me, None)
    me.materials.append(new_material("painting", rough=0.7, image=painting(w, h)))
    return o


def mirror(w, d, h, z=0.0):
    f = 0.018
    box((-w / 2, -d / 2 + 0.004, z), (w / 2, d / 2, h), "brass", 0.002, 1)
    box((-w / 2 + f, -d / 2, z + f), (w / 2 - f, -d / 2 + 0.005, h - f), "mirror")


def table(w, d, h, m="oak"):
    box((-w / 2, -d / 2, h - 0.032), (w / 2, d / 2, h), m, 0.006)
    i = 0.09
    legs(w - 2 * i, d - 2 * i, h - 0.03, m, 0.030, 0.019)
    for y in (-d / 2 + i, d / 2 - i):
        box((-w / 2 + i, y - 0.011, h - 0.105), (w / 2 - i, y + 0.011, h - 0.03), m)
    for x in (-w / 2 + i, w / 2 - i):
        box((x - 0.011, -d / 2 + i, h - 0.105), (x + 0.011, d / 2 - i, h - 0.03), m)


def table_round(w, d, h, m="oak"):
    lathe([(0.02, h - 0.03), (0.485, h - 0.03), (0.5, h - 0.015), (0.497, h), (0.02, h)], m, scale=(w, d), seg=72)
    lathe([(0.24, 0), (0.24, 0.018), (0.06, 0.05), (0.045, h * 0.5), (0.07, h - 0.05), (0.16, h - 0.03)], "black",
          seg=40, scale=(min(w, d) / 1.0, min(w, d) / 1.0))


def bench(w, d, h):
    box((-w / 2, -d / 2, h - 0.04), (w / 2, d / 2, h), "oak", 0.006)
    for x in (-w / 2 + 0.12, w / 2 - 0.16):
        box((x, -d / 2 + 0.03, 0), (x + 0.04, d / 2 - 0.03, h - 0.03), "oak", 0.004)


def armchair_leather(w, d, h):
    m = "leather"
    arm = 0.13
    box((-w / 2 + 0.02, -d / 2 + 0.03, 0.14), (w / 2 - 0.02, d / 2 - 0.04, 0.29), m, 0.03)
    for s in (-1, 1):
        x = s * (w / 2 - arm / 2)
        box((x - arm / 2, -d / 2, 0.14), (x + arm / 2, d / 2 - 0.05, 0.60), m, 0.05, 4)
    soft((0, -0.06, 0.38), (w - 2 * arm, d - 0.20, 0.19), m, puff=0.3)
    soft((0, d / 2 - 0.16, 0.65), (w - 2 * arm - 0.01, h - 0.38, 0.20), m, puff=0.4, tilt=78)
    legs(w - 0.18, d - 0.22, 0.15, "walnut", 0.02, 0.013)


def chair_wood(w, d, h):
    z = 0.45
    box((-w / 2, -d / 2, z - 0.022), (w / 2, d / 2 - 0.05, z), "oak", 0.009, 3)
    for x in (-w / 2 + 0.035, w / 2 - 0.035):
        cyl((x, -d / 2 + 0.045, 0), 0.012, z - 0.02, "oak", 16, 0.018)
        tube([(x, d / 2 - 0.02, 0), (x, d / 2 - 0.09, z), (x, d / 2 - 0.02, h - 0.02)], 0.016, "oak", 6)
        box((x - 0.009, -d / 2 + 0.05, z - 0.075), (x + 0.009, d / 2 - 0.09, z - 0.02), "oak")
    for y in (-d / 2 + 0.045, d / 2 - 0.085):
        box((-w / 2 + 0.04, y - 0.009, z - 0.075), (w / 2 - 0.04, y + 0.009, z - 0.02), "oak")
    for a, b, y in ((h - 0.13, h, d / 2 - 0.045), (h - 0.24, h - 0.19, d / 2 - 0.065)):
        # Dossier légèrement cintré, en cinq lames.
        n = 7
        for i in range(n):
            u0, u1 = -1 + 2 * i / n, -1 + 2 * (i + 1) / n
            k = 0.035 * (1 - ((u0 + u1) / 2) ** 2)
            box((u0 * w / 2, y + k - 0.010, a), (u1 * w / 2 + 0.001, y + k + 0.008, b), "oak")


def stool(w, d, h):
    lathe([(0.02, h - 0.04), (0.47, h - 0.04), (0.5, h - 0.025), (0.5, h - 0.008), (0.48, h), (0.02, h - 0.004)], "oak", scale=(w, d))
    for k in range(4):
        a = math.pi / 4 + k * math.pi / 2
        x, y = math.cos(a) * w, math.sin(a) * d
        tube([(x * 0.46, y * 0.46, 0), (x * 0.30, y * 0.30, h - 0.03)], 0.013, "oak", 1)
    if h > 0.6:
        z = 0.24
        q = 0.46 - 0.16 * z / h
        p = [(math.cos(math.pi / 4 + k * math.pi / 2) * w * q, math.sin(math.pi / 4 + k * math.pi / 2) * d * q, z) for k in range(4)]
        for i in range(4):
            tube([p[i], p[(i + 1) % 4]], 0.008, "brass", 1)


def chair_soft(w, d, h):
    m = "tint-boucle"
    soft((0, -0.02, 0.455), (w * 0.98, d * 0.84, 0.10), m, puff=0.3)
    soft((0, d / 2 - 0.07, 0.72), (w * 0.94, h - 0.46, 0.09), m, puff=0.3, tilt=80)
    legs(w - 0.10, d - 0.16, 0.43, "walnut", 0.018, 0.011)


# --- Chambre ----------------------------------------------------------------------------------
def bed(w, d, h):
    """Lit : sommier chêne, tête capitonnée, couette plissée, plaid et oreillers. Tête vers +y."""
    L = d - 0.09
    y0 = -d / 2
    box((-w / 2 + 0.01, y0 + 0.02, 0.10), (w / 2 - 0.01, y0 + L, 0.29), "oak", 0.008)
    legs(w - 0.2, d - 0.3, 0.11, "oak", 0.022)
    box((-w / 2 + 0.03, y0 + 0.03, 0.29), (w / 2 - 0.03, y0 + L, 0.50), "sheet", 0.05, 4)
    box((-w / 2, d / 2 - 0.09, 0), (w / 2, d / 2, h), "tint-linen", 0.03, 4)
    r = random.Random(4)
    waves = [(r.uniform(2, 9), r.uniform(-5, 5), r.uniform(0, 6.3), r.uniform(0.002, 0.007)) for _ in range(14)]
    n = 44
    W = w / 2 - 0.012

    def cover(m, ya, yb, lift, drop):
        bm = bmesh.new()
        rows = []
        rr = max(4, int(n * (yb - ya) / 1.4))
        for j in range(rr + 1):
            y = ya + (yb - ya) * j / rr
            row = []
            for i in range(n + 1):
                u = i / n * 2 - 1
                s = u * (W + drop)
                x = max(-W, min(W, s))
                over = max(0, abs(s) - W)
                z = 0.575 + lift + 0.015 * (1 - abs(u) ** 4) - over * 0.98
                z += sum(a * math.sin(fx * s * 2 + fy * y * 2 + p) for fx, fy, p, a in waves)
                if over:
                    x = math.copysign(W + lift + 0.004 + 0.006 * math.sin(y * 16), s)
                row.append(bm.verts.new((x, y, z)))
            rows.append(row)
        for a, b in zip(rows, rows[1:]):
            for i in range(n):
                bm.faces.new((a[i], a[i + 1], b[i + 1], b[i]))
        o = from_bm("cover", bm, m, True)
        s = o.modifiers.new("e", "SOLIDIFY")
        s.thickness = 0.02
        s.offset = -1

    cover("sheet", y0 + 0.012, y0 + 1.36, 0.0, 0.33)
    cover("green", y0 + 0.13, y0 + 0.66, 0.012, 0.36)
    two = w > 1.25
    for s in ((-1, 1) if two else (0,)):
        pw = w / 2 - 0.10 if two else w - 0.18
        x = s * w / 4
        soft((x, d / 2 - 0.25, 0.68), (pw, 0.48, 0.19), "sheet", 0, 0.75, 42)
        soft((x, d / 2 - 0.45, 0.65), (pw - 0.1, 0.42, 0.17), "tint-linen", 0, 0.75, 36)
    soft((0.02, d / 2 - 0.63, 0.64), (0.46, 0.28, 0.13), "ochre", 0, 0.8, 40)


def nightstand(w, d, h):
    low_unit(w, d, h, 1, 2, "oak", "oak", 0.18)


def wardrobe(w, d, h, doors):
    box((-w / 2, -d / 2 + 0.02, 0.06), (w / 2, d / 2, h), "tint-white", 0.002)
    box((-w / 2 + 0.02, -d / 2 + 0.05, 0), (w / 2 - 0.02, d / 2, 0.06), "black")
    fronts(-w / 2, w / 2, 0.06, h, -d / 2 + 0.02, doors, 1, "tint-white", vertical="middle")


def wardrobe_sliding(w, d, h):
    box((-w / 2, -d / 2 + 0.05, 0.0), (w / 2, d / 2, h), "oak", 0.002)
    for a, b, y, m in ((-w / 2 + 0.01, 0.03, 0.0, "tint-white"), (-0.03, w / 2 - 0.01, 0.024, "mirror")):
        box((a, -d / 2 + y, 0.03), (b, -d / 2 + y + 0.02, h - 0.03), "brass", 0.001, 1)
        box((a + 0.02, -d / 2 + y - 0.0 - 0.001, 0.05), (b - 0.02, -d / 2 + y + 0.01, h - 0.05), m)


def desk(w, d, h):
    box((-w / 2, -d / 2, h - 0.03), (w / 2, d / 2, h), "oak", 0.004)
    for x in (-w / 2 + 0.05, w / 2 - 0.05):
        tube([(x, -d / 2 + 0.05, h - 0.03), (x, -d / 2 + 0.05, 0.01), (x, d / 2 - 0.05, 0.01), (x, d / 2 - 0.05, h - 0.03)], 0.011, "black", 1)
    box((w * 0.12, -d / 2 + 0.03, h - 0.13), (w / 2 - 0.08, d / 2 - 0.05, h - 0.03), "oak", 0.002)


# --- Cuisine ----------------------------------------------------------------------------------
def tap(x, y, z, m="brass", h=0.30, reach=0.17):
    cyl((x, y, z), 0.022, 0.012, m, 20)
    tube([(x, y, z), (x, y, z + h * 0.72), (x, y - reach * 0.45, z + h), (x, y - reach, z + h * 0.72)], 0.011, m, 8)
    cyl((x + 0.015, y, z + 0.06), 0.006, 0.055, m, 10, axis="x")


def base_unit(w, d, h, cols=1, rows=1, top=True, handle="brass"):
    t = 0.03 if top else 0
    box((-w / 2, -d / 2 + 0.05, 0.10), (w / 2, d / 2, h - t), "white")
    box((-w / 2, -d / 2 + 0.09, 0), (w / 2, d / 2, 0.10), "black")
    vert = "top" if rows == 1 else None
    fronts(-w / 2, w / 2, 0.10, h - t - 0.004, -d / 2 + 0.05, cols, rows, "tint-front", handle, vertical=vert)
    if top:
        box((-w / 2, -d / 2, h - t), (w / 2, d / 2, h), "marble", 0.002, 1)


def sink_unit(w, d, h):
    t = 0.03
    base_unit(w, d, h - 0.005, 2, 1, top=False)
    z = h - 0.005
    x0, x1, y0, y1 = -0.27, 0.27, -d / 2 + 0.10, d / 2 - 0.12
    for a, b in (((-w / 2, -d / 2), (x0, d / 2)), ((x1, -d / 2), (w / 2, d / 2)), ((x0, -d / 2), (x1, y0)), ((x0, y1), (x1, d / 2))):
        box((*a, z - t), (*b, z), "marble")
    for a, b in (((x0, y0), (x1, y0 + 0.004)), ((x0, y1 - 0.004), (x1, y1)), ((x0, y0), (x0 + 0.004, y1)), ((x1 - 0.004, y0), (x1, y1))):
        box((*a, z - 0.2), (*b, z + 0.002), "steel")
    box((x0, y0, z - 0.2), (x1, y1, z - 0.196), "steel")
    tap(0, d / 2 - 0.06, z)


def wall_unit(w, d, h, cols=1):
    box((-w / 2, -d / 2 + 0.02, 0), (w / 2, d / 2, h), "white")
    fronts(-w / 2, w / 2, 0, h, -d / 2 + 0.02, cols, 1, "tint-front", vertical="bottom")


def tall_unit(w, d, h, oven=False):
    box((-w / 2, -d / 2 + 0.03, 0.10), (w / 2, d / 2, h), "white")
    box((-w / 2, -d / 2 + 0.07, 0), (w / 2, d / 2, 0.10), "black")
    y = -d / 2 + 0.03
    if not oven:
        fronts(-w / 2, w / 2, 0.10, 1.30, y, 1, 1, "tint-front", vertical="top")
        fronts(-w / 2, w / 2, 1.30, h, y, 1, 1, "tint-front", vertical="bottom")
        return
    fronts(-w / 2, w / 2, 0.10, 0.75, y, 1, 2, "tint-front")
    fronts(-w / 2, w / 2, 1.76, h, y, 1, 1, "tint-front", vertical="bottom")
    oven_front(w, y, 0.75, 1.35)
    box((-w / 2 + 0.003, y - 0.02, 1.353), (w / 2 - 0.003, y, 1.757), "gloss", 0.002, 1)
    bar((-w / 2 + 0.07, y - 0.045, 1.70), (w / 2 - 0.07, y - 0.045, 1.70), y - 0.02, "steel")


def oven_front(w, y, z0, z1):
    box((-w / 2 + 0.003, y - 0.02, z0 + 0.003), (w / 2 - 0.003, y, z1 - 0.10), "gloss", 0.002, 1)
    box((-w / 2 + 0.003, y - 0.02, z1 - 0.097), (w / 2 - 0.003, y, z1 - 0.003), "steel", 0.002, 1)
    bar((-w / 2 + 0.07, y - 0.05, z1 - 0.14), (w / 2 - 0.07, y - 0.05, z1 - 0.14), y - 0.02, "steel")
    for i in (-1, 1):
        cyl((i * w * 0.32, y - 0.045, z1 - 0.05), 0.017, 0.026, "black", 20, axis="y")


def island(w, d, h):
    box((-w / 2 + 0.03, -d / 2 + 0.05, 0.10), (w / 2 - 0.03, d / 2 - 0.27, h - 0.04), "white")
    box((-w / 2 + 0.05, -d / 2 + 0.10, 0), (w / 2 - 0.05, d / 2 - 0.29, 0.10), "black")
    fronts(-w / 2 + 0.03, w / 2 - 0.03, 0.10, h - 0.044, -d / 2 + 0.05, 3, 2, "tint-front")
    box((-w / 2 + 0.03, d / 2 - 0.27, 0.0), (w / 2 - 0.03, d / 2 - 0.25, h - 0.04), "oak")
    box((-w / 2, -d / 2, h - 0.04), (w / 2, d / 2, h), "marble", 0.003, 1)


def fridge(w, d, h):
    box((-w / 2, -d / 2 + 0.06, 0.03), (w / 2, d / 2, h), "steel", 0.004)
    box((-w / 2 + 0.02, -d / 2 + 0.08, 0), (w / 2 - 0.02, d / 2, 0.03), "black")
    for z0, z1 in ((0.05, h * 0.36), (h * 0.36 + 0.006, h)):
        box((-w / 2, -d / 2 + 0.03, z0), (w / 2, -d / 2 + 0.058, z1), "steel", 0.006, 3)
    y = -d / 2 + 0.03
    bar((-w / 2 + 0.05, y - 0.028, h * 0.36 - 0.42), (-w / 2 + 0.05, y - 0.028, h * 0.36 - 0.05), y, "steel")
    bar((-w / 2 + 0.05, y - 0.028, h * 0.36 + 0.06), (-w / 2 + 0.05, y - 0.028, h * 0.36 + 0.60), y, "steel")


def hob(w, d, h):
    box((-w / 2, -d / 2, 0), (w / 2, d / 2, h), "gloss", 0.002, 1)
    for x, y, r in ((-w * 0.24, d * 0.2, 0.09), (w * 0.24, d * 0.2, 0.07), (-w * 0.24, -d * 0.2, 0.07), (w * 0.24, -d * 0.2, 0.09)):
        ring = lathe([(r, h + 0.0001), (r, h + 0.0006), (r - 0.003, h + 0.0006), (r - 0.003, h + 0.0001)], "steel", (x, y, 0), 48)
        ring.data.polygons[0].use_smooth = False


def dishwasher(w, d, h):
    box((-w / 2, -d / 2 + 0.03, 0.08), (w / 2, d / 2, h), "white")
    box((-w / 2, -d / 2 + 0.06, 0), (w / 2, d / 2, 0.08), "black")
    fronts(-w / 2, w / 2, 0.08, h - 0.01, -d / 2 + 0.03, 1, 1, "tint-front")


def hood(w, d, h):
    box((-w / 2, -d / 2, 0), (w / 2, d / 2, 0.05), "steel", 0.003)
    bm = bmesh.new()
    v = [bm.verts.new(p) for p in ((-w / 2, -d / 2, 0.05), (w / 2, -d / 2, 0.05), (w / 2, d / 2, 0.05), (-w / 2, d / 2, 0.05),
                                  (-0.13, d / 2 - 0.26, 0.24), (0.13, d / 2 - 0.26, 0.24), (0.13, d / 2, 0.24), (-0.13, d / 2, 0.24))]
    for q in ((0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 6, 7)):
        bm.faces.new([v[i] for i in q])
    from_bm("hood", bm, "steel")
    box((-0.13, d / 2 - 0.26, 0.24), (0.13, d / 2, h), "steel", 0.002, 1)


def washing(w, d, h):
    box((-w / 2, -d / 2 + 0.03, 0), (w / 2, d / 2, h), "white", 0.012, 3)
    y = -d / 2 + 0.03
    box((-w / 2 + 0.01, y - 0.004, h - 0.13), (w / 2 - 0.01, y + 0.01, h - 0.02), "white", 0.002)
    box((0.02, y - 0.006, h - 0.10), (w / 2 - 0.10, y, h - 0.05), "gloss")
    cyl((-0.02, y - 0.022, h - 0.075), 0.028, 0.02, "chrome", 28, axis="y")
    cyl((0, y - 0.03, h * 0.45), 0.205, 0.032, "steel", 48, axis="y", r2=0.215)
    cyl((0, y - 0.0302, h * 0.45), 0.16, 0.01, "gloss", 48, axis="y")


# --- Salle d'eau ------------------------------------------------------------------------------
def basin(c, w, d, h, m="ceramic", power=3.2):
    """Vasque creuse posée en `c` (centre du fond)."""
    lathe([(0.30, 0), (0.46, h * 0.35), (0.5, h * 0.93), (0.495, h), (0.475, h), (0.465, h * 0.92), (0.40, h * 0.3), (0.05, h * 0.16)],
          m, c, 56, (w, d), power)
    cyl((c[0], c[1], c[2] + h * 0.16), 0.02, 0.003, "chrome", 20)


def bowl(y0, y1, w, z0, z1):
    """Cuvette de WC, ovale, et abattant."""
    d = y1 - y0
    c = (0, (y0 + y1) / 2, 0)
    lathe([(0.20, z0), (0.30, z0 + (z1 - z0) * 0.25), (0.44, z0 + (z1 - z0) * 0.65), (0.49, z1 - 0.03), (0.49, z1)],
          "ceramic", c, 48, (w, d), 2.3)
    lathe([(0.49, z1 + 0.002), (0.5, z1 + 0.008), (0.5, z1 + 0.026), (0.47, z1 + 0.034), (0.02, z1 + 0.036)], "ceramic", c, 48, (w, d), 2.3)


def wc(w, d, h):
    bowl(-d / 2, d / 2 - 0.13, w * 0.96, 0.0, 0.39)
    box((-0.10, 0.0, 0), (0.10, d / 2 - 0.02, 0.36), "ceramic", 0.03, 4)
    box((-w / 2, d / 2 - 0.17, 0.36), (w / 2, d / 2, h - 0.03), "ceramic", 0.025, 4)
    box((-w / 2, d / 2 - 0.175, h - 0.035), (w / 2, d / 2, h - 0.004), "ceramic", 0.008, 3)
    cyl((0, d / 2 - 0.085, h - 0.004), 0.024, 0.004, "chrome", 24)


def wc_wall(w, d, h):
    bowl(-d / 2, d / 2, w, 0.0, h - 0.037)
    box((-w * 0.44, 0.02, 0.05), (w * 0.44, d / 2, h - 0.04), "ceramic", 0.04, 4)


def washbasin(w, d, h):
    basin((0, 0, 0), w, d - 0.02, h, power=5)
    box((-w / 2, d / 2 - 0.10, h * 0.6), (w / 2, d / 2, h), "ceramic", 0.012, 3)
    tap(0, d / 2 - 0.05, h, "chrome", 0.14, 0.11)


def pedestal(w, d, h):
    top = h
    basin((0, 0, top - 0.17), w, d - 0.02, 0.17, power=4)
    box((-w / 2 + 0.03, d / 2 - 0.10, top - 0.08), (w / 2 - 0.03, d / 2, top), "ceramic", 0.012, 3)
    lathe([(0.11, 0), (0.085, 0.10), (0.075, 0.4), (0.10, top - 0.16)], "ceramic", (0, 0.08, 0), 32)
    tap(0, d / 2 - 0.05, top, "chrome", 0.14, 0.11)


def vanity(w, d, h, n):
    top = h - 0.09
    box((-w / 2, -d / 2 + 0.02, 0.28), (w / 2, d / 2, top - 0.03), "oak", 0.002)
    fronts(-w / 2, w / 2, 0.28, top - 0.032, -d / 2 + 0.02, n, 2, "oak")
    box((-w / 2, -d / 2, top - 0.03), (w / 2, d / 2, top), "marble", 0.002, 1)
    for i in range(n):
        x = -w / 2 + w / n * (i + 0.5)
        basin((x, -0.03, top), min(0.44, w / n - 0.1), 0.34, 0.09, power=2.2)
        tap(x, d / 2 - 0.05, top, "brass", 0.24, 0.12)


def bathtub(w, d, h, free=False):
    """Baignoire creuse : `free` = îlot arrondi, sinon tablier droit."""
    p = 2.6 if free else 14
    if free:
        out = [(0.38, 0), (0.42, 0.04), (0.46, h * 0.5), (0.5, h - 0.02), (0.498, h)]
        k = (0.47, 0.44, 0.36)
    else:
        out = [(0.497, 0), (0.497, h - 0.03), (0.5, h - 0.028), (0.5, h)]
        k = (0.455, 0.43, 0.38)
    z = 0.14
    inner = [(k[0], h), (k[0] - 0.008, h - 0.012), (k[1], h * 0.6), (k[2], z + 0.03), (k[2] - 0.05, z), (0.03, z)]
    lathe(out + inner, "ceramic", (0, 0, 0), 96, (w, d), p)
    cyl((w * 0.30, 0, z), 0.028, 0.004, "chrome", 24)


def shower(w, d, h, screens=2):
    t = 0.035
    box((-w / 2, -d / 2, 0), (w / 2, d / 2, t), "ceramic", 0.008, 2)
    cyl((0, d / 2 - 0.14, t), 0.045, 0.003, "chrome", 32)
    glass = [((-w / 2, -d / 2), (w / 2, -d / 2 + 0.008))]
    if screens > 1:
        glass.append(((w / 2 - 0.008, -d / 2), (w / 2, d / 2)))
    for a, b in glass:
        x0, y0, x1, y1 = *a, *b
        me = bpy.data.meshes.new("pane")
        q = [(x0, (y0 + y1) / 2), (x1, (y0 + y1) / 2)] if x1 - x0 > y1 - y0 else [((x0 + x1) / 2, y0), ((x0 + x1) / 2, y1)]
        me.from_pydata([(*q[0], t), (*q[1], t), (*q[1], h), (*q[0], h)], [], [(0, 1, 2, 3)])
        link("pane", me, "glass")
        box((x0, y0, h - 0.012), (x1, y1 if y1 - y0 > 0.02 else y0 + 0.012, h), "black")
        box((x0, y0, t), (x1, y1 if y1 - y0 > 0.02 else y0 + 0.012, t + 0.012), "black")
    y = d / 2 - 0.03
    tube([(0, y, 1.05), (0, y, h - 0.06), (0, y - 0.10, h - 0.01), (0, y - 0.30, h - 0.03)], 0.010, "brass")
    cyl((0, y - 0.30, h - 0.05), 0.11, 0.012, "brass", 40)
    box((-0.12, y - 0.025, 1.02), (0.12, y + 0.025, 1.06), "brass", 0.008, 2)


def towel_rail(w, d, h):
    for x in (-w / 2 + 0.015, w / 2 - 0.015):
        cyl((x, 0, 0), 0.015, h, "tint-white", 20)
    n = 0
    z = 0.06
    while z < h - 0.04:
        if n % 6 != 5:
            cyl((-w / 2 + 0.015, -0.01, z), 0.010, w - 0.03, "tint-white", 14, axis="x")
        n += 1
        z += 0.05
    box((-w * 0.38, -d / 2, h * 0.36), (w * 0.38, -d / 2 + 0.018, h * 0.80), "tint-linen", 0.008, 3)
    box((-w * 0.38, 0.012, h * 0.45), (w * 0.38, 0.028, h * 0.80), "tint-linen", 0.007, 3)
    box((-w * 0.1, 0.0, h * 0.9), (w * 0.1, d / 2, h * 0.92), "tint-white")


def radiator(w, d, h):
    n = max(3, round(w / 0.075))
    for i in range(n):
        x = -w / 2 + w / n * (i + 0.5)
        box((x - w / n * 0.42, -d / 2, 0.02), (x + w / n * 0.42, d / 2 - 0.02, h), "tint-white", 0.012, 3)
    box((-w / 2 + 0.02, -d / 4, 0.05), (w / 2 - 0.02, d / 4, 0.09), "tint-white")
    box((-w / 3, 0, h * 0.7), (w / 3, d / 2, h * 0.74), "tint-white")


# --- Lampes : l'abat-jour porte la matière `shade`, éclairée quand les lampes sont allumées -----------
def shade_cone(c, r, r2, h):
    o = cyl(c, r, h, "shade", 48, r2, caps=False)
    s = o.modifiers.new("e", "SOLIDIFY")
    s.thickness = 0.003


def pendant(w, d, h):
    r = w / 2
    lathe([(0.5, 0), (0.495, 0.012), (0.42, h * 0.30), (0.22, h * 0.52), (0.07, h * 0.60), (0.06, h * 0.60)], "shade", scale=(w, d), seg=56)
    cyl((0, 0, h * 0.6), 0.02, 0.04, "brass", 20)
    cyl((0, 0, h * 0.6), 0.003, h * 0.4 - 0.01, "black", 8)
    cyl((0, 0, h - 0.02), 0.05, 0.02, "brass", 28)


def floor_lamp(w, d, h):
    cyl((0, 0, 0), w * 0.36, 0.02, "black", 40)
    cyl((0, 0, 0.02), 0.010, h - 0.30, "brass", 14)
    shade_cone((0, 0, h - 0.29), w / 2, w * 0.40, 0.29)


def table_lamp(w, d, h):
    lathe([(0.24, 0), (0.30, 0.02), (0.36, h * 0.18), (0.26, h * 0.38), (0.07, h * 0.47), (0.05, h * 0.55)], "terracotta", scale=(w, d))
    shade_cone((0, 0, h * 0.5), w / 2, w * 0.36, h * 0.5)


def ceiling_light(w, d, h):
    lathe([(0.02, 0), (0.44, 0.0), (0.5, h * 0.25), (0.5, h * 0.8), (0.47, h * 0.86)], "shade", scale=(w, d), seg=56)
    cyl((0, 0, h * 0.84), w * 0.48, h * 0.16, "brass", 56)


# --- Jardin -----------------------------------------------------------------------------------
def slats(x0, x1, y0, y1, z, t, width, m, along="x"):
    a, b = (y0, y1) if along == "x" else (x0, x1)
    n = max(2, round((b - a) / (width + 0.008)))
    s = (b - a) / n
    for i in range(n):
        p, q = a + i * s + 0.004, a + (i + 1) * s - 0.004
        if along == "x":
            box((x0, p, z), (x1, q, z + t), m, 0.002, 1)
        else:
            box((p, y0, z), (q, y1, z + t), m, 0.002, 1)


def garden_table(w, d, h):
    slats(-w / 2, w / 2, -d / 2, d / 2, h - 0.025, 0.025, 0.09, "oak")
    for x in (-w / 2 + 0.12, w / 2 - 0.12):
        box((x - 0.02, -d / 2 + 0.05, h - 0.06), (x + 0.02, d / 2 - 0.05, h - 0.025), "black")
    legs(w - 0.24, d - 0.14, h - 0.03, "black", 0.02)


def garden_table_round(w, d, h):
    lathe([(0.02, h - 0.02), (0.49, h - 0.02), (0.5, h - 0.01), (0.497, h), (0.02, h)], "tint-white", scale=(w, d), seg=64)
    for k in range(3):
        a = k * 2 * math.pi / 3
        x, y = math.cos(a), math.sin(a)
        tube([(x * w * 0.40, y * d * 0.40, 0.01), (x * 0.06, y * 0.06, h * 0.5), (x * w * 0.30, y * d * 0.30, h - 0.02)], 0.011, "black")


def garden_chair(w, d, h, arms=False):
    z = 0.43
    slats(-w / 2 + 0.03, w / 2 - 0.03, -d / 2, d / 2 - 0.10, z - 0.02, 0.02, 0.055, "oak")
    for x in (-w / 2 + 0.015, w / 2 - 0.015):
        tube([(x, -d / 2 + 0.03, 0.01), (x, -d / 2 + 0.03, 0.62), (x, d / 2 - 0.12, 0.64)], 0.012, "black", 2)
        tube([(x, d / 2 - 0.02, 0.01), (x, d / 2 - 0.13, z), (x, d / 2 - 0.02, h - 0.01)], 0.012, "black", 4)
    n = 6
    for i in range(n):
        k = (i + 0.5) / n
        zz = z + 0.10 + (h - z - 0.13) * k
        y = d / 2 - 0.13 + 0.10 * k ** 1.3
        box((-w / 2 + 0.02, y - 0.012, zz - 0.026), (w / 2 - 0.02, y + 0.004, zz + 0.026), "oak", 0.002, 1)


def garden_sofa(w, d, h):
    slats(-w / 2, w / 2, -d / 2, d / 2, 0.22, 0.03, 0.09, "oak")
    legs(w - 0.12, d - 0.12, 0.23, "oak", 0.03)
    n = max(1, round(w / 0.8))
    for i in range(n):
        iw = (w - 0.12) / n
        x = -w / 2 + 0.06 + iw * (i + 0.5)
        soft((x, -0.05, 0.33), (iw - 0.01, d - 0.12, 0.17), "tint-linen", puff=0.3)
        soft((x, d / 2 - 0.17, 0.60), (iw - 0.02, h - 0.35, 0.17), "tint-linen", puff=0.5, tilt=78)
    for x in (-w / 2, w / 2 - 0.05):
        box((x, -d / 2, 0.50), (x + 0.05, d / 2, 0.54), "oak", 0.004)
        for y in (-d / 2, d / 2 - 0.05):
            box((x, y, 0.2), (x + 0.05, y + 0.05, 0.51), "oak", 0.004)
    box((-w / 2, d / 2 - 0.04, 0.54), (w / 2, d / 2, h), "oak", 0.004)


def lounger(w, d, h):
    z = 0.30
    split = d * 0.18
    slats(-w / 2, w / 2, -d / 2, split, z, 0.02, 0.06, "oak")
    legs(w - 0.08, d - 0.4, z + 0.01, "oak", 0.022)
    box((-w / 2 + 0.02, -d / 2 + 0.01, z + 0.02), (w / 2 - 0.02, split, z + 0.09), "tint-linen", 0.025, 3)
    a = math.atan2(h - z - 0.06, d / 2 - split)
    o = box((-w / 2 + 0.02, 0, 0), (w / 2 - 0.02, math.hypot(h - z - 0.06, d / 2 - split), 0.07), "tint-linen", 0.025, 3)
    o.matrix_world = Matrix.Translation((0, split, z + 0.02)) @ Matrix.Rotation(a, 4, "X")
    soft((0, d / 2 - 0.16, h - 0.07), (w * 0.7, 0.26, 0.11), "tint-linen", 0, 0.6, math.degrees(a))


def parasol(w, d, h):
    cyl((0, 0, 0), 0.26, 0.05, "concrete", 40)
    cyl((0, 0, 0.05), 0.021, h - 0.08, "oak", 20)
    bm = bmesh.new()
    top = bm.verts.new((0, 0, h - 0.02))
    n = 8
    rim = []
    for i in range(n):
        a = (i + 0.5) * 2 * math.pi / n
        k = 1 / math.cos(math.pi / n)
        rim.append(bm.verts.new((w / 2 * k * math.cos(a), d / 2 * k * math.sin(a), h - 0.50)))
    low = [bm.verts.new((v.co.x, v.co.y, v.co.z - 0.12)) for v in rim]
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((top, rim[i], rim[j]))
        bm.faces.new((rim[i], low[i], low[j], rim[j]))
    ends = [v.co.copy() for v in rim]
    from_bm("canopy", bm, "tint-linen")
    for e in ends:
        tube([(0, 0, h - 0.05), tuple(e - V((0, 0, 0.015)))], 0.007, "oak", 1)


def leaves(points, size, seed, names=("leaf-a", "leaf-b", "leaf-c"), flat=0.35):
    """Feuilles en losange plié, orientées vers l'extérieur."""
    r = random.Random(seed)
    sets = [([], []) for _ in names]
    for p, out in points:
        verts, faces = sets[r.randrange(len(names))]
        d = V((r.gauss(0, 1), r.gauss(0, 1), r.gauss(0, 1))).normalized()
        n = (V(out) * (1 - flat) + V((0, 0, 0.55)) + d * 0.75).normalized()
        t = n.cross(d)
        if t.length < 1e-3:
            continue
        t.normalize()
        b = n.cross(t)
        s = size * r.uniform(0.7, 1.25)
        k = len(verts)
        verts += [V(p) - t * s / 2, V(p) + b * s * 0.3 - n * s * 0.06, V(p) + t * s / 2, V(p) - b * s * 0.3 - n * s * 0.06]
        faces += [(k, k + 1, k + 2), (k, k + 2, k + 3)]
    for name, (verts, faces) in zip(names, sets):
        me = bpy.data.meshes.new("leaves")
        me.from_pydata([tuple(v) for v in verts], [], faces)
        link("leaves", me, name)


def crown(blobs, n, seed, inner=0.72):
    """Points répartis près de la surface d'un ensemble de boules (centre, rayon x y z)."""
    r = random.Random(seed)
    total = sum(b[1][0] * b[1][1] for b in blobs)
    out = []
    for c, s in blobs:
        for _ in range(int(n * s[0] * s[1] / total)):
            d = V((r.gauss(0, 1), r.gauss(0, 1), r.gauss(0, 1))).normalized()
            k = r.uniform(inner, 1.0) ** 0.6
            out.append(((c[0] + d.x * s[0] * k, c[1] + d.y * s[1] * k, max(0.02, c[2] + d.z * s[2] * k)), d))
    return out


def tree(w, d, h, seed=1, n=7200):
    r = random.Random(seed)
    base = h * 0.30
    tr = 0.022 * h
    tube([(0, 0, 0), (0.02 * h, 0.01 * h, h * 0.2), (-0.01 * h, 0, h * 0.45), (0, 0.01 * h, h * 0.75)], tr, "bark", 5)
    blobs = []
    for k in range(9):
        a = k * 2.4
        z = base + (h - base) * (0.22 + 0.56 * (k / 8))
        spread = math.sin(math.pi * min(1, 0.25 + 0.62 * (k / 8))) * 0.27
        c = (math.cos(a) * w * spread, math.sin(a) * d * spread, z)
        s = r.uniform(0.20, 0.26)
        blobs.append((c, (w * s, d * s, (h - base) * 0.21)))
        tube([(0, 0, h * r.uniform(0.25, 0.45)), (c[0] * 0.5, c[1] * 0.5, z * 0.88), c], tr * 0.28, "bark", 3)
    leaves(crown(blobs, n, seed, 0.45), 0.055 * h ** 0.75, seed)


def conifer(w, d, h, seed=3, n=13000):
    r = random.Random(seed)
    cyl((0, 0, 0), 0.016 * h, h * 0.96, "bark", 12, 0.003 * h)
    pts = []
    for _ in range(n):
        k = 1 - math.sqrt(r.random())
        z = h * (0.07 + 0.92 * k)
        tier = 0.72 + 0.28 * (1 - ((k * 15) % 1))
        rad = (1 - k) ** 0.9 * tier * r.uniform(0.35, 1) ** 0.4
        a = r.uniform(0, 2 * math.pi)
        pts.append(((math.cos(a) * w / 2 * rad, math.sin(a) * d / 2 * rad, z - rad * 0.05 * h), V((math.cos(a), math.sin(a), -0.5))))
    leaves(pts, 0.033 * h ** 0.8, seed, ("conifer", "leaf-c"), 0.1)


def shrub(w, d, h, seed=5, n=5600, names=("leaf-a", "leaf-b", "leaf-c")):
    r = random.Random(seed)
    blobs = [((0, 0, h * 0.5), (w * 0.40, d * 0.40, h * 0.48))]
    for k in range(6):
        a = k * 1.05
        blobs.append(((math.cos(a) * w * 0.24, math.sin(a) * d * 0.24, h * r.uniform(0.32, 0.62)), (w * 0.24, d * 0.24, h * 0.30)))
    leaves(crown(blobs, n, seed, 0.6), 0.075 * max(w, h) ** 0.5, seed, names)


def hedge(w, d, h, seed=6, n=7600):
    r = random.Random(seed)
    pts = []
    faces = [("y", w * h), ("z", w * d), ("x", d * h)]
    for _ in range(n):
        f = r.choices([x[0] for x in faces], [x[1] * (2 if x[0] != "z" else 1) for x in faces])[0]
        p = [r.uniform(-w / 2, w / 2), r.uniform(-d / 2, d / 2), r.uniform(0, h)]
        k = r.uniform(0.0, 0.05)
        if f == "z":
            p[2], o = h - k, V((0, 0, 1))
        else:
            i, half = (0, w / 2) if f == "x" else (1, d / 2)
            s = r.choice((-1, 1))
            p[i] = s * (half - k)
            o = V((s, 0, 0)) if i == 0 else V((0, s, 0))
        pts.append((p, o))
    box((-w / 2 + 0.07, -d / 2 + 0.07, 0), (w / 2 - 0.07, d / 2 - 0.07, h - 0.07), "leaf-c")
    leaves(pts, 0.085, seed)


def planter(w, d, h):
    z = h * 0.55
    t = 0.03
    for a, b in (((-w / 2, -d / 2), (w / 2, -d / 2 + t)), ((-w / 2, d / 2 - t), (w / 2, d / 2)), ((-w / 2, -d / 2 + t), (-w / 2 + t, d / 2 - t)), ((w / 2 - t, -d / 2 + t), (w / 2, d / 2 - t))):
        box((*a, 0), (*b, z), "concrete", 0.003, 1)
    box((-w / 2 + t, -d / 2 + t, 0), (w / 2 - t, d / 2 - t, z - 0.03), "soil")
    blobs = [((x, 0, z + (h - z) * 0.35), (w * 0.17, d * 0.44, (h - z) * 0.62)) for x in (-w * 0.32, 0, w * 0.32)]
    leaves(crown(blobs, 3200, 8, 0.4), 0.07, 8)


def flower_pot(w, d, h):
    z = h * 0.48
    k = 0.70
    lathe([(0.30 * k, 0), (0.44 * k, z - 0.05), (0.5 * k, z - 0.05), (0.5 * k, z), (0.45 * k, z), (0.43 * k, z - 0.04), (0.02, z - 0.04)],
          "terracotta", scale=(w, d))
    leaves(crown([((0, 0, z + (h - z) * 0.45), (w * 0.44, d * 0.44, (h - z) * 0.52))], 2600, 9, 0.3), 0.075, 9)


# --- Liste --------------------------------------------------------------------------------------
def ph(key, tris=9000, turn=0, tint=(), lift=()):
    return {"key": key, "tris": tris, "turn": turn, "tint": tint}


OWN = {
    "sofa-2": sofa, "sofa-3": sofa, "sofa-4": lambda w, d, h: sofa(w, d, h, "tint-grey"), "sofa-corner": sofa_corner,
    "pouf": pouf, "rug-rect": rug, "rug-round": lambda w, d, h: rug(w, d, h, True),
    "bookcase": bookcase, "bookcase-wide": lambda w, d, h: bookcase(w, d, h, 2),
    "tv-stand": lambda w, d, h: low_unit(w, d, h, 3, 1, "oak", "oak"),
    "sideboard": sideboard, "tv-wall": tv_wall, "tv": tv, "wall-art": picture,
    "mirror-floor": mirror, "mirror-wall": mirror, "radiator": radiator,
    "dining-table-4": table, "dining-table-6": table, "dining-table-8": table, "kitchen-table": table,
    "dining-table-round": table_round, "dining-table-oval": table_round, "bench": bench, "chair-upholstered": chair_soft,
    "chair": chair_wood, "stool": stool, "bar-stool": stool, "armchair-leather": armchair_leather,
    "bed-single": bed, "bed-single-wide": bed, "bed-double": bed, "bed-queen": bed, "bed-king": bed,
    "nightstand": nightstand, "dresser": lambda w, d, h: low_unit(w, d, h, 2, 3, "oak", "oak"),
    "wardrobe-2": lambda w, d, h: wardrobe(w, d, h, 2), "wardrobe-3": lambda w, d, h: wardrobe(w, d, h, 3),
    "wardrobe-sliding": wardrobe_sliding, "desk": desk,
    "kitchen-base-300": base_unit, "kitchen-base-400": base_unit, "kitchen-base-450": base_unit, "kitchen-base-600": base_unit,
    "kitchen-base-800": lambda w, d, h: base_unit(w, d, h, 2), "kitchen-base-900": lambda w, d, h: base_unit(w, d, h, 2),
    "kitchen-base-1200": lambda w, d, h: base_unit(w, d, h, 2), "kitchen-drawers-600": lambda w, d, h: base_unit(w, d, h, 1, 3),
    "kitchen-wall-400": wall_unit, "kitchen-wall-600": wall_unit, "kitchen-wall-800": lambda w, d, h: wall_unit(w, d, h, 2),
    "kitchen-tall-600": tall_unit, "kitchen-oven-column": lambda w, d, h: tall_unit(w, d, h, True),
    "kitchen-sink-cabinet": sink_unit, "kitchen-island": island, "fridge": fridge, "hob": hob, "dishwasher": dishwasher,
    "hood": hood, "washing-machine": washing, "dryer": washing,
    "wc": wc, "wc-wall": wc_wall, "washbasin": washbasin, "washbasin-pedestal": pedestal,
    "vanity-single": lambda w, d, h: vanity(w, d, h, 1), "vanity-double": lambda w, d, h: vanity(w, d, h, 2),
    "bathtub-170": bathtub, "bathtub-180": bathtub, "bathtub-160": bathtub,
    "bathtub-freestanding": lambda w, d, h: bathtub(w, d, h, True),
    "shower-80": shower, "shower-90": shower, "shower-120": shower, "shower-140": shower,
    "shower-walkin": lambda w, d, h: shower(w, d, h, 1), "towel-radiator": towel_rail,
    "pendant-light": pendant, "floor-lamp": floor_lamp, "table-lamp": table_lamp, "ceiling-light": ceiling_light,
    "garden-table": garden_table, "garden-table-round": garden_table_round, "garden-chair": garden_chair,
    "garden-sofa": garden_sofa, "garden-armchair": garden_sofa, "sun-lounger": lounger, "parasol": parasol,
    "tree-small": tree, "tree-medium": lambda w, d, h: tree(w, d, h, 2, 8000), "tree-large": lambda w, d, h: tree(w, d, h, 7, 8400),
    "conifer": conifer, "shrub": shrub, "shrub-large": lambda w, d, h: shrub(w, d, h, 11, 7000), "hedge": hedge,
    "planter": planter, "flower-pot": flower_pot,
}
FREE = {
    "armchair": ph("modern_arm_chair_01"),
    "ottoman": ph("Ottoman_01"),
    "coffee-table": ph("modern_coffee_table_01"),
    "coffee-table-round": ph("coffee_table_round_01"),
    "side-table": ph("side_table_01"),
    "plant-large": ph("potted_plant_01", 13000),
    "plant-medium": ph("potted_plant_02", 13000),
    "plant-small": ph("potted_plant_04"),
}


# Robinet au-dessus du plan : la hauteur du catalogue est celle du meuble.
OVER = {"kitchen-sink-cabinet", "vanity-single", "vanity-double", "washbasin", "washbasin-pedestal"}
# Feuillages sans texture : pas de coordonnées de texture, deux fois moins lourds.
FOLIAGE = {"tree-small", "tree-medium", "tree-large", "conifer", "shrub", "shrub-large", "hedge"}


# --- Assemblage -------------------------------------------------------------------------------
def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    MATS.clear()


def meshes():
    return [o for o in bpy.context.scene.objects if o.type == "MESH"]


def bake():
    """Applique modificateurs et transformations ; courbes changées en maillages."""
    bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    done = []
    for o in list(bpy.context.scene.objects):
        if o.type in ("MESH", "CURVE"):
            me = bpy.data.meshes.new_from_object(o.evaluated_get(deps))
            me.transform(o.matrix_world)
            done.append((o.name, me))
    for o in list(bpy.context.scene.objects):
        bpy.data.objects.remove(o)
    out = []
    for name, me in done:
        n = bpy.data.objects.new(name, me)
        bpy.context.collection.objects.link(n)
        out.append(n)
    return out


def box_uv(o):
    me = o.data
    uv = (me.uv_layers[0] if me.uv_layers else me.uv_layers.new()).data
    for f in me.polygons:
        n = f.normal
        m = me.materials[f.material_index].name.split(".")[0]
        s = SPEC.get(m, (None, 1))[1]
        ax = max(range(3), key=lambda i: abs(n[i]))
        for l in f.loop_indices:
            p = me.vertices[me.loops[l].vertex_index].co
            a, b = {0: (p.y, p.z), 1: (p.x, p.z), 2: (p.x, p.y)}[ax]
            # Le fil du bois suit la plus grande longueur de la pièce.
            uv[l].uv = (a / s, b / s)


def bounds(objects):
    pts = [v.co for o in objects for v in o.data.vertices]
    return V([min(p[i] for p in pts) for i in range(3)]), V([max(p[i] for p in pts) for i in range(3)])


def fit(objects, size, over):
    lo, hi = bounds(objects)
    k = [size[i] / 1000 / max(hi[i] - lo[i], 1e-6) for i in range(3)]
    if over:
        k[2] = 1.0
    mid = (lo + hi) / 2
    # Dans le projet, le devant d'un objet regarde vers +y.
    m = Matrix.Rotation(math.pi, 4, "Z") @ Matrix.Diagonal((*k, 1)) @ Matrix.Translation((-mid.x, -mid.y, -lo.z))
    for o in objects:
        o.data.transform(m)
    return k


def shrink(objects, target):
    total = sum(len(p.vertices) - 2 for o in objects for p in o.data.polygons)
    if total <= target:
        return objects
    for o in objects:
        d = o.modifiers.new("d", "DECIMATE")
        d.ratio = target / total
    return bake()


def small_images():
    """Une texture de couleur de 512 px par matière ; rugosité et métal en valeur moyenne."""
    for m in bpy.data.materials:
        if not m.use_nodes:
            continue
        nt = m.node_tree
        b = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
        if not b:
            continue
        for key in ("Roughness", "Metallic", "Normal", "Alpha"):
            s = b.inputs[key]
            if s.is_linked:
                nt.links.remove(s.links[0])
                if key == "Roughness":
                    s.default_value = 0.6
                if key == "Metallic":
                    s.default_value = 0.0
                if key == "Alpha":
                    s.default_value = 1.0
        s = b.inputs["Base Color"]
        if s.is_linked and s.links[0].from_node.type == "TEX_IMAGE":
            im = s.links[0].from_node.image
            if im.size[0] > TEX or im.file_format != "JPEG":
                p = IMAGES / f"{Path(im.filepath).stem}-s.jpg"
                Image.open(bpy.path.abspath(im.filepath)).convert("RGB").resize((TEX, TEX), Image.LANCZOS).save(p, quality=82)
                s.links[0].from_node.image = bpy.data.images.load(str(p), check_existing=True)


def join(objects):
    with bpy.context.temp_override(active_object=objects[0], selected_editable_objects=objects):
        bpy.ops.object.join()
    return objects[0]


def build(item):
    clear()
    w, d, h = (x / 1000 for x in item["size"])
    if item["id"] in OWN:
        OWN[item["id"]](w, d, h)
        objects = bake()
        for o in objects:
            if not o.name.startswith("keep-uv"):
                box_uv(o)
        origin = dict(PROJECT)
        k = fit(objects, item["size"], item["id"] in OVER)
    else:
        spec = FREE[item["id"]]
        bpy.ops.import_scene.gltf(filepath=str(fetch_model(spec["key"])))
        objects = bake()
        if spec["turn"]:
            for o in objects:
                o.data.transform(Matrix.Rotation(math.radians(spec["turn"]), 4, "Z"))
        objects = shrink(objects, spec["tris"])
        info = json.loads(get(f"https://api.polyhaven.com/info/{spec['key']}", CACHE / "listing" / f"i-{spec['key']}.json").read_text())
        origin = {"license": "CC0-1.0", "author": ", ".join(info["authors"]) + " (Poly Haven)", "source": PH + spec["key"]}
        k = fit(objects, item["size"], item["id"] in OVER)
    small_images()
    # Un seul objet : une primitive par matière.
    for o in objects:
        while len(o.data.uv_layers) > 1:
            o.data.uv_layers.remove(o.data.uv_layers[-1])
        if o.data.uv_layers:
            o.data.uv_layers[0].name = "uv"
    o = join(objects)
    o.name = o.data.name = item["id"]
    path = OUT / f"{item['id']}.glb"
    bpy.ops.export_scene.gltf(filepath=str(path), export_format="GLB", export_image_format="AUTO", export_yup=True,
                              export_animations=False, export_tangents=False, export_normals=False,
                              export_texcoords=item["id"] not in FOLIAGE, export_vertex_color="NONE", export_extras=False)
    tris = sum(len(p.vertices) - 2 for p in o.data.polygons)
    print(f"{item['id']:22} {path.stat().st_size // 1024:5} Kio {tris:6} tri  échelle {' '.join(f'{x:.2f}' for x in k)}", flush=True)
    return origin


def main():
    OUT.mkdir(exist_ok=True)
    manifest = LIB / "manifest.json"
    data = json.loads(manifest.read_text())
    wanted = sys.argv[2:]
    for item in data["items"]:
        if item["id"] in OWN or item["id"] in FREE:
            if not wanted or item["id"] in wanted:
                item["realistic"] = build(item)
    manifest.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n")


main()
