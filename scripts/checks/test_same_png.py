"""Tests de scripts/ci/same_png.py : captures du guide égales au bruit de rendu près (S25.5)."""
import pathlib
import struct
import sys
import unittest
import zlib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "ci"))

import same_png  # noqa: E402


def png(pixels, w, h, filt=0):
    """PNG RVB 8 bits ; `pixels` = liste de (r, v, b) ligne par ligne."""
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    raw = b""
    for y in range(h):
        line = bytes(c for p in pixels[y * w : (y + 1) * w] for c in p)
        if filt == 1:  # Sub
            line = bytes((line[i] - (line[i - 3] if i >= 3 else 0)) & 255 for i in range(len(line)))
        raw += bytes([filt]) + line
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw))
        + chunk(b"IEND", b"")
    )


BASE = [(200, 210, 220)] * 12


class SamePng(unittest.TestCase):
    def test_bruit_de_rendu_ignore(self):
        noisy = list(BASE)
        noisy[5] = (201, 209, 220)
        self.assertTrue(same_png.same(png(BASE, 4, 3), png(noisy, 4, 3, filt=1)))

    def test_quelques_pixels_anticrenelage(self):
        noisy = list(BASE)
        noisy[2] = (207, 210, 220)
        self.assertTrue(same_png.same(png(BASE, 4, 3), png(noisy, 4, 3)))
        self.assertFalse(same_png.same(png(BASE, 4, 3), png(noisy, 4, 3), max_pixels=0))

    def test_vrai_changement(self):
        changed = list(BASE)
        changed[5] = (20, 20, 20)
        self.assertFalse(same_png.same(png(BASE, 4, 3), png(changed, 4, 3)))

    def test_taille_differente(self):
        self.assertFalse(same_png.same(png(BASE, 4, 3), png(BASE, 3, 4)))


if __name__ == "__main__":
    unittest.main()
