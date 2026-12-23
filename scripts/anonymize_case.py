#!/usr/bin/env python3
"""Anonymise les fichiers d'un cas réel avant leur entrée dans le dépôt (S13.5/REQ-11, REQ-12).

Usage : python3 scripts/anonymize_case.py SOURCE... --out DOSSIER
SOURCE : fichiers ou dossiers. Formats admis : scan .json, .svg, .pdf, .png, .jpg, .jpeg.

Règle générale : liste blanche. Ce qui n'est pas connu est refusé, jamais laissé passer, et rien
n'est écrit tant qu'un seul fichier est refusé. Pour chaque format :
- JSON : seuls les champs de géométrie et de structure connus sont gardés ; les champs d'appareil,
  de position, de date et de personne sont retirés ; les textes libres deviennent des noms
  génériques ; les identifiants sont renumérotés ; les points sont ramenés à une origine locale par
  une translation (longueurs et angles inchangés) ; un champ inconnu est refusé ;
- SVG : seuls les éléments et attributs de dessin sont gardés ; métadonnées, auteur, titres,
  commentaires et attributs d'éditeur sont retirés ; image, lien, script ou élément inconnu : refus ;
- PDF : auteur, titres, dates, XMP, annotations, pièces jointes et données d'éditeur sont retirés ;
  une image incorporée ou un texte autre qu'une cote ou un nom de pièce est refusé ;
- PNG, JPEG : seuls les pixels sont gardés, dans un PNG neuf (EXIF, GPS, appareil, vignettes retirés).

Les fichiers de sortie portent des noms génériques (`scan-01.json`, `plan-02.png`) : un nom de
fichier peut contenir une adresse. Les sources ne sont jamais modifiées.

Le script ne voit pas ce qui est écrit dans les pixels d'une image : la liste de contrôle
`tests/eval/ANONYMISATION.md` reste à cocher à la main avant toute fusion (REQ-13).

Codes de sortie : 0 fichiers écrits, 1 fichier refusé (rien n'est écrit), 2 mauvais usage.
"""
import argparse
import io
import json
import math
import pathlib
import re
import sys
import xml.etree.ElementTree as ET


class Refused(Exception):
    """Fichier refusé : contenu inconnu ou identifiant."""


# --- Textes --------------------------------------------------------------------------------

# Noms de pièces et d'ouvrages admis tels quels, au numéro près.
GENERIC = re.compile(
    r"(cave|rdc|rez-de-chauss[ée]e|r\+\d|[ée]tage|combles?|s[ée]jour|salon|salle [àa] manger|cuisine|entr[ée]e|"
    r"chambre|bureau|salle d'eau|salle de bains?|wc|palier|d[ée]gagement|couloir|buanderie|cellier|"
    r"placard|garage|terrasse|balcon|escalier|vide|porte|fen[êe]tre|mur|cloison|plan|coupe|fa[çc]ade|"
    r"nord|sud|est|ouest|sol|plafond|haut|bas)( \d{1,2})?",
    re.I,
)
# Cote ou repère : nombre, unité, échelle, hauteur, allège, nombre de marches.
DIMENSION = re.compile(
    r"([HhLlØ]\.?\s?)?[+-]?\d{1,5}([.,]\d{1,3})?\s?(mm|cm|m|m²|%|h)?|1[:/]\d{1,4}|all\.?|ht\.?|[xX×/=:-]|[A-Z]"
)


# Numéro de téléphone : une suite de nombres qui passerait pour des cotes.
PHONE = re.compile(r"(\+\d{2}|\b0)\s?\d([ .-]?\d{2}){4}\b")


def harmless(text):
    """Vrai pour un nom générique, ou une suite de cotes et de repères."""
    t = " ".join(text.split())
    if PHONE.search(t):
        return False
    return not t or bool(GENERIC.fullmatch(t)) or all(DIMENSION.fullmatch(w) for w in t.split(" "))


class Names:
    """Noms génériques stables : le même texte source donne toujours le même nom."""

    def __init__(self):
        self.seen = {}

    def text(self, value, prefix="Texte"):
        if harmless(value):
            return " ".join(value.split())
        return self._number(prefix, value, f"{prefix} {{}}")

    def ident(self, value):
        return self._number("id", str(value), "id-{}")

    def _number(self, kind, value, pattern):
        table = self.seen.setdefault(kind, {})
        return table.setdefault(value, pattern.format(len(table) + 1))


# --- Scan JSON -----------------------------------------------------------------------------

# Champs retirés, sans distinction de casse ni de séparateur : appareil, position, dates,
# personnes, textes de contexte.
DROPPED = {
    "device", "deviceid", "devicename", "devicemodel", "devicetype", "model", "manufacturer", "serial",
    "serialnumber", "uuid", "udid", "imei", "osversion", "appversion", "app", "software", "generator",
    "gps", "gpsposition", "geo", "geolocation", "location", "position", "latitude", "longitude", "lat",
    "lon", "lng", "altitude", "heading", "compass", "truenorth", "crs", "epsg", "address", "adresse", "street", "city",
    "postalcode", "zip", "country", "parcel", "cadastre", "cadastralrefs", "author", "owner", "client", "user",
    "username", "email", "phone", "operator", "company", "createdat", "modifiedat", "updatedat", "capturedat", "date",
    "timestamp", "starttime", "endtime", "exif", "metadata", "photo", "photos", "thumbnail", "image", "images",
    "description", "comment", "comments", "note", "notes", "url", "path", "file", "filename",
}
# Position géographique en objet ou en texte : retirée. En liste de nombres, ce peut être un point du
# bâtiment comme un point du globe : refusée plutôt que perdue ou gardée à tort.
AMBIGUOUS = {"position", "location", "geo"}
# Listes d'objets et sous-objets de structure.
CONTAINERS = {
    "scan", "building", "levels", "level", "storeys", "floors", "rooms", "walls", "partitions", "openings", "doors",
    "windows", "stairs", "columns", "beams", "slabs", "ceilings", "objects", "dimensions", "objectsurfaces",
}
# Points et suites de points `[x, y]` ou `[x, y, z]`, en repère du bâtiment.
POINTS = {
    "point", "points", "start", "end", "from", "to", "origin", "center", "polygon", "polyline", "outline", "corners",
    "axis", "footprint", "bbox",
}
NUMBERS = {
    "width", "height", "thickness", "length", "depth", "elevation", "sill", "offset", "area", "angle", "rotation",
    "rotationdeg", "directiondeg", "storeyheight", "floorthickness", "clearheight", "scale", "risers", "riserheight",
    "going", "radius", "confidence", "schemaversion", "version", "index", "value", "tolerance",
}
FLAGS = {"closed", "loadbearing", "isexterior", "exterior"}
TEXTS = {"name", "label", "title", "text"}
IDS = re.compile(r"(id|[a-z]*ids?|parent|ref)")
ENUMS = {
    "unit": {"mm", "cm", "m"},
    "units": {"mm", "cm", "m"},
    "type": None,
    "kind": None,
    "usage": None,
    "category": None,
    "shape": None,
    "side": {"left", "right", "start", "end"},
}
VOCABULARY = set(
    "scan building level cellar basement ground_floor storey attic room wall partition door window opening swing "
    "sliding double single fixed french_door pocket stair straight quarter_left quarter_right half column beam slab "
    "ceiling exterior interior living dining kitchen bedroom office bathroom shower_room wc hallway entrance laundry "
    "storage dressing garage veranda other technical_room object dimension linear".split()
)


def plain_key(key):
    return re.sub(r"[^a-z0-9]", "", key.lower())


def is_point(v):
    return (
        isinstance(v, list)
        and len(v) in (2, 3)
        and all(isinstance(x, (int, float)) and not isinstance(x, bool) and math.isfinite(x) for x in v)
    )


def each_point(v, path):
    """Points d'une valeur de géométrie, quel que soit son niveau d'imbrication."""
    if is_point(v):
        yield v
    elif isinstance(v, list) and v:
        for i, x in enumerate(v):
            yield from each_point(x, f"{path}/{i}")
    elif v != []:
        raise Refused(f"{path} : point attendu, [x, y] ou [x, y, z]")


def anonymize_json(data, names=None):
    """Scan anonymisé ; refuse tout champ inconnu (REQ-12)."""
    names = names or Names()
    points = []

    def geometry(v):
        if is_point(v):
            p = list(v)
            points.append(p)
            return p
        return [geometry(x) for x in v]

    def value(key, v, path):
        k = plain_key(key)
        if v is None:
            return None
        if k in POINTS:
            list(each_point(v, path))
            return geometry(v)
        if k in CONTAINERS:
            if isinstance(v, dict):
                return record(v, path)
            if isinstance(v, list) and all(isinstance(x, dict) for x in v):
                return [record(x, f"{path}/{i}") for i, x in enumerate(v)]
            raise Refused(f"{path} : objet ou liste d'objets attendu")
        if k in NUMBERS:
            if isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v):
                return v
            raise Refused(f"{path} : nombre attendu")
        if k in FLAGS:
            if isinstance(v, bool):
                return v
            raise Refused(f"{path} : booléen attendu")
        if k in TEXTS:
            if isinstance(v, str):
                return names.text(v)
            raise Refused(f"{path} : texte attendu")
        if k in ENUMS:
            if isinstance(v, str) and v in (ENUMS[k] or VOCABULARY):
                return v
            raise Refused(f"{path} : valeur inconnue")
        if IDS.fullmatch(k):
            if isinstance(v, (str, int)) and not isinstance(v, bool):
                return names.ident(v)
            if isinstance(v, list) and all(isinstance(x, (str, int)) for x in v):
                return [names.ident(x) for x in v]
            raise Refused(f"{path} : identifiant attendu")
        raise Refused(f"{path} : champ inconnu")

    def record(obj, path):
        out = {}
        for key, v in obj.items():
            if plain_key(key) in AMBIGUOUS and isinstance(v, list) and v:
                raise Refused(f"{path}/{key} : position en liste, géographique ou du bâtiment ? À renommer ou à retirer")
            if plain_key(key) not in DROPPED:
                out[key] = value(key, v, f"{path}/{key}")
        return out

    if not isinstance(data, dict):
        raise Refused("/ : objet attendu")
    out = record(data, "")
    # Origine locale : l'angle sud-ouest des points passe en (0, 0) ; la hauteur ne change pas.
    if points:
        dx, dy = min(p[0] for p in points), min(p[1] for p in points)
        for p in points:
            p[0], p[1] = round(p[0] - dx, 6), round(p[1] - dy, 6)
    return out


# --- SVG -----------------------------------------------------------------------------------

SVG = "http://www.w3.org/2000/svg"
SVG_DRAWN = {"svg", "g", "path", "line", "polyline", "polygon", "rect", "circle", "ellipse", "text", "tspan"}
SVG_REMOVED = {"metadata", "title", "desc"}
SVG_ATTRIBUTES = set(
    "viewBox width height x y x1 y1 x2 y2 cx cy r rx ry dx dy d points transform fill stroke stroke-width stroke-linecap "
    "stroke-linejoin stroke-miterlimit stroke-dasharray stroke-dashoffset fill-rule opacity fill-opacity "
    "stroke-opacity font-size font-weight text-anchor dominant-baseline version preserveAspectRatio style".split()
)
SVG_IGNORED = {"id", "class", "font-family", "lang", "role", "tabindex"}
SAFE_VALUE = re.compile(r"[\w\s.,;:#%()+-]*")


def anonymize_svg(text, names=None):
    """Dessin SVG sans métadonnée ni texte libre ; refuse tout élément ou attribut inconnu."""
    names = names or Names()
    if re.search(r"<!(DOCTYPE|ENTITY)", text, re.I):
        raise Refused("SVG : déclaration de type ou d'entité")
    root = ET.fromstring(text)
    ET.register_namespace("", SVG)

    def clean(el):
        ns, _, tag = el.tag[1:].partition("}") if el.tag.startswith("{") else ("", "", el.tag)
        if ns not in ("", SVG) or tag in SVG_REMOVED:
            # Données d'éditeur (autre espace de noms) et métadonnées : retirées.
            return None
        if tag not in SVG_DRAWN:
            raise Refused(f"SVG : élément « {tag} » non admis")
        out = ET.Element(f"{{{SVG}}}{tag}")
        for name, v in el.attrib.items():
            if name.startswith("{") or name in SVG_IGNORED or name.startswith(("aria-", "data-")):
                continue
            if name not in SVG_ATTRIBUTES:
                raise Refused(f"SVG : attribut « {name} » non admis sur « {tag} »")
            if not SAFE_VALUE.fullmatch(v) or "url(" in v or "font-family" in v:
                raise Refused(f"SVG : valeur non admise pour « {name} » sur « {tag} »")
            out.set(name, v)
        if tag in ("text", "tspan") and el.text and el.text.strip():
            out.text = names.text(el.text)
        elif el.text and el.text.strip():
            raise Refused(f"SVG : texte hors d'un élément de texte, dans « {tag} »")
        for child in el:
            kept = clean(child) if isinstance(child.tag, str) else None
            if kept is not None:
                out.append(kept)
            if child.tail and child.tail.strip():
                if tag not in ("text", "tspan"):
                    raise Refused(f"SVG : texte hors d'un élément de texte, dans « {tag} »")
                if kept is None:
                    raise Refused("SVG : texte après un élément retiré")
                kept.tail = names.text(child.tail)
        return out

    out = clean(root)
    if out is None or not out.tag.endswith("}svg"):
        raise Refused("SVG : élément racine « svg » attendu")
    return ET.tostring(out, encoding="unicode") + "\n"


# --- PDF et images -------------------------------------------------------------------------

PDF_PAGE_KEYS = {"/Type", "/MediaBox", "/CropBox", "/Rotate", "/Resources", "/Contents", "/Parent", "/UserUnit"}
PDF_RESOURCES = {"/Font", "/ExtGState", "/ColorSpace", "/ProcSet"}


def anonymize_pdf(data):
    """PDF vectoriel sans métadonnée ; refuse une image, un formulaire ou un texte libre."""
    from pypdf import PdfReader, PdfWriter
    from pypdf.generic import ContentStream, NameObject

    reader = PdfReader(io.BytesIO(data))
    if reader.is_encrypted:
        raise Refused("PDF : fichier chiffré")
    writer = PdfWriter()
    for i, page in enumerate(reader.pages, 1):
        for key in [k for k in page if k not in PDF_PAGE_KEYS]:
            del page[NameObject(key)]
        resources = page.get("/Resources")
        for key, v in (resources.get_object() if resources else {}).items():
            if key not in PDF_RESOURCES and len(v.get_object()):
                raise Refused(f"PDF : page {i}, ressource « {key[1:]} » non admise ; livrer la page en PNG")
        for line in (page.extract_text() or "").splitlines():
            if not harmless(line):
                raise Refused(f"PDF : page {i}, texte libre « {line.strip()[:60]} »")
        # Contenu réécrit : commentaires et repères d'éditeur (texte de remplacement…) retirés.
        content = ContentStream(page.get_contents(), reader)
        if any(op == b"INLINE IMAGE" for _, op in content.operations):
            raise Refused(f"PDF : page {i}, image incorporée ; livrer la page en PNG")
        marks = (b"BMC", b"BDC", b"EMC", b"MP", b"DP")
        content.operations = [o for o in content.operations if o[1] not in marks]
        page[NameObject("/Contents")] = content
        writer.add_page(page)
    writer.metadata = None
    out = io.BytesIO()
    writer.write(out)
    return out.getvalue()


def anonymize_image(data):
    """PNG neuf qui ne contient que les pixels, redressés selon l'orientation EXIF."""
    from PIL import Image, ImageOps

    with Image.open(io.BytesIO(data)) as source:
        img = ImageOps.exif_transpose(source)
        img = img.convert("L" if img.mode in ("1", "L", "I", "I;16") else "RGB")
    # Image neuve : ni EXIF, ni XMP, ni profil, ni texte, ni vignette.
    clean = Image.frombytes(img.mode, img.size, img.tobytes())
    out = io.BytesIO()
    clean.save(out, "PNG", optimize=True)
    return out.getvalue()


# --- Fichiers ------------------------------------------------------------------------------


def anonymize_file(path, names):
    """`(genre, extension, octets)` du fichier anonymisé."""
    ext = path.suffix.lower()
    if ext == ".json":
        data = anonymize_json(json.loads(path.read_text(encoding="utf-8")), names)
        return "scan", ".json", (json.dumps(data, ensure_ascii=False, indent=2) + "\n").encode()
    if ext == ".svg":
        return "plan", ".svg", anonymize_svg(path.read_text(encoding="utf-8"), names).encode()
    if ext == ".pdf":
        return "plan", ".pdf", anonymize_pdf(path.read_bytes())
    if ext in (".png", ".jpg", ".jpeg"):
        return "plan", ".png", anonymize_image(path.read_bytes())
    raise Refused(f"format « {ext or 'sans extension'} » non admis")


def collect(sources):
    files = []
    for s in map(pathlib.Path, sources):
        files += sorted(p for p in s.rglob("*") if p.is_file()) if s.is_dir() else [s]
    return files


def run(sources, out):
    """Anonymise tous les fichiers ou n'en écrit aucun ; rend `(écrits, refus)`."""
    names, results, refused, ranks = Names(), [], [], {}
    for path in collect(sources):
        try:
            kind, ext, data = anonymize_file(path, names)
        except Refused as e:
            refused.append((path, str(e)))
        except Exception as e:  # fichier illisible : refusé, jamais copié tel quel
            refused.append((path, f"illisible ({type(e).__name__})"))
        else:
            ranks[kind] = ranks.get(kind, 0) + 1
            results.append((path, f"{kind}-{ranks[kind]:02d}{ext}", data))
    if refused or not results:
        return [], refused
    out.mkdir(parents=True, exist_ok=True)
    for _, name, data in results:
        (out / name).write_bytes(data)
    return [(path, name) for path, name, _ in results], refused


def main(argv=None):
    ap = argparse.ArgumentParser(description="Anonymise les fichiers d'un cas réel (S13.5)")
    ap.add_argument("sources", nargs="+", help="fichiers ou dossiers à anonymiser")
    ap.add_argument("--out", required=True, help="dossier de sortie, vide ou absent")
    args = ap.parse_args(argv)
    out = pathlib.Path(args.out)
    missing = [s for s in args.sources if not pathlib.Path(s).exists()]
    if missing:
        ap.error(f"introuvable : {', '.join(missing)}")
    if out.exists() and any(out.iterdir()):
        ap.error("le dossier de sortie n'est pas vide")
    if any(out.resolve().is_relative_to(pathlib.Path(s).resolve()) for s in args.sources):
        ap.error("le dossier de sortie est dans une source")
    written, refused = run(args.sources, out)
    for path, name in written:
        print(f"{path} -> {out / name}")
    for path, why in refused:
        print(f"REFUSÉ {path} : {why}", file=sys.stderr)
    if refused:
        print("Rien n'a été écrit : corriger ou retirer les fichiers refusés.", file=sys.stderr)
        return 1
    if not written:
        print("Aucun fichier à anonymiser.", file=sys.stderr)
        return 1
    print("Relire chaque fichier, puis cocher tests/eval/ANONYMISATION.md.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
