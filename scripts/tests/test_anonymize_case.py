"""Tests de l'anonymisation d'un cas réel (S13.5/REQ-11, REQ-12).
Lancer : python3 -m unittest discover -s scripts/tests -p "test_*.py"
Toutes les données identifiantes de ce fichier sont inventées.
"""
import copy
import importlib.util
import io
import json
import math
import pathlib
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))

import anonymize_case as anon  # noqa: E402

PLANS = HERE.parents[1] / "tests" / "eval" / "maison-r1" / "plans"


def has(module):
    return importlib.util.find_spec(module) is not None


SCAN = {
    "version": 1,
    "deviceId": "A1B2-C3D4",
    "device": {"model": "Capteur X", "serial": "SN-001"},
    "gps": {"latitude": 12.3456789, "longitude": -45.678901},
    "capturedAt": "2026-01-01T10:00:00Z",
    "unit": "mm",
    "levels": [
        {
            "level_id": "0f8e",
            "name": "RDC",
            "elevation": 0,
            "position": {"lat": 12.3456789, "lon": -45.678901},
            "walls": [
                {"id": "w-77", "start": [1000, 2000], "end": [5000, 2000], "thickness": 250},
                {"id": "w-78", "start": [5000, 2000], "end": [5000, 5000], "thickness": 250},
            ],
            "openings": [{"id": "o-1", "wall_id": "w-77", "kind": "door", "offset": 900, "width": 830}],
            "rooms": [{"name": "Chambre de Camille", "polygon": [[[1000, 2000], [5000, 2000], [5000, 5000]]]}],
        }
    ],
}


class ScanJson(unittest.TestCase):
    def test_req12_champs_retires_geometrie_inchangee(self):
        out = anon.anonymize_json(copy.deepcopy(SCAN))
        text = json.dumps(out)
        for secret in ("A1B2", "Capteur", "SN-001", "12.34", "45.67", "2026-01-01", "Camille", "w-77", "0f8e"):
            self.assertNotIn(secret, text)
        level = out["levels"][0]
        self.assertNotIn("position", level)
        before, after = SCAN["levels"][0]["walls"], level["walls"]
        for a, b in zip(before, after):
            self.assertEqual(math.dist(a["start"], a["end"]), math.dist(b["start"], b["end"]))
            self.assertEqual(a["thickness"], b["thickness"])
        # Une même translation pour tous les points : l'angle sud-ouest passe à l'origine locale.
        self.assertEqual(after[0]["start"], [0, 0])
        self.assertEqual(level["rooms"][0]["polygon"], [[[0, 0], [4000, 0], [4000, 3000]]])

    def test_repere_deja_local_inchange(self):
        scan = {"walls": [{"start": [0, 0], "end": [4000, 0], "thickness": 100}]}
        self.assertEqual(anon.anonymize_json(copy.deepcopy(scan)), scan)

    def test_noms_generiques_et_liens_gardes(self):
        level = anon.anonymize_json(copy.deepcopy(SCAN))["levels"][0]
        self.assertEqual(level["name"], "RDC")
        self.assertEqual(level["rooms"][0]["name"], "Texte 1")
        self.assertEqual(level["openings"][0]["wall_id"], level["walls"][0]["id"])

    def test_champ_inconnu_refuse(self):
        for where in ((), ("levels", 0), ("levels", 0, "walls", 0)):
            scan = copy.deepcopy(SCAN)
            target = scan
            for k in where:
                target = target[k]
            target["champNouveau"] = 1
            with self.assertRaisesRegex(anon.Refused, "champNouveau"):
                anon.anonymize_json(scan)

    def test_valeurs_detournees_refusees(self):
        for key, value in (
            ("width", "12 rue des Essais"),
            ("kind", "Camille"),
            ("polygon", [["a", "b"]]),
            ("position", [12.3456789, -45.678901]),
            ("walls", ["texte"]),
            ("closed", "oui"),
            ("id", {"nom": "x"}),
        ):
            with self.subTest(key=key), self.assertRaises(anon.Refused):
                anon.anonymize_json({key: value})


class Textes(unittest.TestCase):
    def test_cotes_et_pieces_gardees(self):
        for t in ("4,25", "1:50", "H 2,15 all. 0,90", "Chambre 2", "Salle d'eau", "R+1"):
            self.assertTrue(anon.harmless(t), t)

    def test_textes_libres_reperes(self):
        for t in ("12 rue des Essais", "Camille Exemple", "Section AB 123 x", "06 00 00 00 00", "a@exemple.org"):
            self.assertFalse(anon.harmless(t), t)


class Svg(unittest.TestCase):
    SVG = """<?xml version="1.0"?><!-- Camille --><svg xmlns="http://www.w3.org/2000/svg"
      xmlns:ed="http://exemple.org/editeur" viewBox="0 0 100 100" ed:nom="/home/camille/plan.svg">
      <metadata><auteur>Camille</auteur></metadata><title>Chez Camille</title><ed:vue zoom="2"/>
      <g id="camille" ed:label="Camille"><path d="M0 0 L10 10" stroke="#000"/>
      <text x="1" y="2">Chez Camille</text><text x="1" y="9">4,25</text></g></svg>"""

    def test_req12_metadonnees_retirees(self):
        out = anon.anonymize_svg(self.SVG)
        self.assertNotIn("amille", out)
        self.assertNotIn("exemple.org", out)
        self.assertIn('d="M0 0 L10 10"', out)
        self.assertIn(">4,25<", out)
        self.assertIn(">Texte 1<", out)

    def test_contenu_inconnu_refuse(self):
        for inner in (
            '<image href="photo.jpg"/>',
            "<script>1</script>",
            '<path d="M0 0" onclick="x"/>',
            '<path d="M0 0" fill="url(http://exemple.org)"/>',
            "<g>texte perdu</g>",
        ):
            with self.subTest(inner=inner), self.assertRaises(anon.Refused):
                anon.anonymize_svg(f'<svg xmlns="http://www.w3.org/2000/svg">{inner}</svg>')
        with self.assertRaises(anon.Refused):
            anon.anonymize_svg('<!DOCTYPE svg [<!ENTITY a "b">]><svg xmlns="http://www.w3.org/2000/svg"/>')


@unittest.skipUnless(has("PIL"), "Pillow absent")
class Images(unittest.TestCase):
    def test_req12_exif_retire_pixels_gardes(self):
        from PIL import Image

        img = Image.new("RGB", (8, 4), (200, 10, 10))
        exif = Image.Exif()
        exif[0x010F] = "Capteur X"
        exif[0x013B] = "Camille"
        exif.get_ifd(0x8825)[2] = (12.0, 20.0, 44.0)
        src = io.BytesIO()
        img.save(src, "PNG", exif=exif)
        out = anon.anonymize_image(src.getvalue())
        self.assertNotIn(b"Camille", out)
        with Image.open(io.BytesIO(out)) as clean:
            self.assertFalse(clean.getexif())
            self.assertEqual(clean.info, {})
            self.assertEqual(clean.tobytes(), img.tobytes())


@unittest.skipUnless(has("pypdf"), "pypdf absent")
class Pdf(unittest.TestCase):
    def signed(self):
        from pypdf import PdfWriter

        w = PdfWriter(clone_from=PLANS / "rdc.pdf")
        w.add_metadata({"/Author": "Camille", "/Title": "Chez Camille"})
        w.add_attachment("adresse.txt", b"Camille")
        out = io.BytesIO()
        w.write(out)
        return out.getvalue()

    def test_req12_auteur_et_pieces_jointes_retires(self):
        from pypdf import PdfReader

        # La note de bas de page du plan est un texte libre : elle est refusée telle quelle.
        with self.assertRaisesRegex(anon.Refused, "texte libre"):
            anon.anonymize_pdf(self.signed())
        saved, anon.harmless = anon.harmless, lambda t: True
        try:
            out = anon.anonymize_pdf(self.signed())
        finally:
            anon.harmless = saved
        r = PdfReader(io.BytesIO(out))
        self.assertNotIn(b"Camille", out)
        self.assertFalse(r.attachments)
        self.assertNotIn("/Author", r.metadata or {})
        self.assertEqual(r.pages[0].extract_text(), PdfReader(PLANS / "rdc.pdf").pages[0].extract_text())


class Fichiers(unittest.TestCase):
    def test_tout_ou_rien_et_noms_generiques(self):
        with tempfile.TemporaryDirectory() as tmp:
            src, out = pathlib.Path(tmp) / "src", pathlib.Path(tmp) / "out"
            src.mkdir()
            (src / "12 rue des Essais.json").write_text(json.dumps(SCAN), encoding="utf-8")
            written, refused = anon.run([src], out)
            self.assertEqual(([n for _, n in written], refused), (["scan-01.json"], []))
            (src / "notes.docx").write_bytes(b"x")
            other = pathlib.Path(tmp) / "autre"
            written, refused = anon.run([src], other)
            self.assertEqual((written, len(refused)), ([], 1))
            self.assertFalse(other.exists())


if __name__ == "__main__":
    unittest.main()
