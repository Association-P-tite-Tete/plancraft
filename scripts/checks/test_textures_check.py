"""Tests du contrôle des textures (S06.9/REQ-01, REQ-02)."""
import json
import pathlib
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import textures_check  # noqa: E402

ROOT = textures_check.ROOT


class Repo:
    """Copie du dépôt réduite aux textures et aux matériaux."""

    def __enter__(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        shutil.copytree(ROOT / "assets/textures", self.root / "assets/textures")
        (self.root / "data").mkdir()
        shutil.copy(ROOT / "data/materials.json", self.root / "data/materials.json")
        return self

    def __exit__(self, *exc):
        self.tmp.cleanup()

    def manifest(self):
        return json.loads((self.root / "assets/textures/manifest.json").read_text("utf-8"))

    def write(self, m):
        (self.root / "assets/textures/manifest.json").write_text(json.dumps(m), "utf-8")

    def errors(self):
        return textures_check.run(self.root)[0]


class TexturesCheck(unittest.TestCase):
    def test_req01_depot_conforme(self):
        errors, count = textures_check.run()
        self.assertEqual(errors, [])
        self.assertGreaterEqual(count, 24)

    def test_req02_texture_sans_licence(self):
        with Repo() as r:
            m = r.manifest()
            del m["textures"][0]["license"]
            r.write(m)
            tid = m["textures"][0]["id"]
            self.assertTrue(any(f"« {tid} »" in e and "licence" in e for e in r.errors()))

    def test_req02_cc_by_sans_auteur_ou_nc(self):
        with Repo() as r:
            m = r.manifest()
            m["textures"][0]["license"] = {"spdx": "CC-BY-4.0", "author": "", "source_url": ""}
            m["textures"][1]["license"] = {"spdx": "CC-BY-NC-4.0", "author": "X", "source_url": ""}
            r.write(m)
            errors = r.errors()
            self.assertEqual(sum("licence" in e for e in errors), 2, errors)

    def test_cc_by_avec_auteur_admise(self):
        with Repo() as r:
            m = r.manifest()
            m["textures"][0]["license"] = {"spdx": "CC-BY-4.0", "author": "A. Auteur",
                                           "source_url": "https://example.org"}
            r.write(m)
            self.assertEqual(r.errors(), [])

    def test_image_hors_manifeste_et_fichier_absent(self):
        with Repo() as r:
            shutil.copy(r.root / "assets/textures/brick_red.png",
                        r.root / "assets/textures/orpheline.png")
            m = r.manifest()
            m["textures"][0]["file"] = "absente.png"
            r.write(m)
            errors = r.errors()
            self.assertTrue(any("orpheline.png" in e for e in errors), errors)
            self.assertTrue(any("fichier absent" in e for e in errors), errors)


if __name__ == "__main__":
    unittest.main()
