"""Deux captures PNG sont-elles la même image, au bruit de rendu près ? (S25.5)

Le rendu de Chromium varie d'une capture à l'autre de quelques pixels d'une unité (bords
arrondis anticrénelés) : la CI ne doit pas recommiter les captures du guide pour si peu.
Même taille et aucun canal qui s'écarte de plus de TOLERANCE : code 0 ; sinon code 1.

Lancer : python3 scripts/ci/same_png.py ancienne.png nouvelle.png
Sans dépendance (zlib seulement) : PNG 8 bits par canal, non entrelacé.
"""
import struct
import sys
import zlib

TOLERANCE = 3
CHANNELS = {0: 1, 2: 3, 4: 2, 6: 4}  # niveaux de gris, RVB, gris + alpha, RVBA


def decode(data):
    """(largeur, hauteur, lignes d'octets décodées) d'un PNG 8 bits non entrelacé."""
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("pas un PNG")
    pos, idat, head = 8, [], None
    while pos < len(data):
        (n,) = struct.unpack(">I", data[pos : pos + 4])
        kind = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + n]
        pos += 12 + n
        if kind == b"IHDR":
            head = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat.append(body)
        elif kind == b"IEND":
            break
    w, h, depth, color, _, _, interlace = head
    if depth != 8 or interlace or color not in CHANNELS:
        raise ValueError("PNG non pris en charge")
    bpp = CHANNELS[color]
    raw = zlib.decompress(b"".join(idat))
    stride = w * bpp
    rows, prev = [], bytearray(stride)
    for y in range(h):
        f = raw[y * (stride + 1)]
        line = bytearray(raw[y * (stride + 1) + 1 : (y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b = prev[i]
            c = prev[i - bpp] if i >= bpp else 0
            if f == 1:
                line[i] = (line[i] + a) & 255
            elif f == 2:
                line[i] = (line[i] + b) & 255
            elif f == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                line[i] = (line[i] + pred) & 255
        rows.append(bytes(line))
        prev = line
    return w, h, bpp, rows


def same(old, new, tolerance=TOLERANCE):
    if old == new:
        return True
    a, b = decode(old), decode(new)
    if a[:3] != b[:3]:
        return False
    for ra, rb in zip(a[3], b[3]):
        if ra != rb and any(abs(x - y) > tolerance for x, y in zip(ra, rb)):
            return False
    return True


def main(argv):
    with open(argv[1], "rb") as f:
        old = f.read()
    with open(argv[2], "rb") as f:
        new = f.read()
    return 0 if same(old, new) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
