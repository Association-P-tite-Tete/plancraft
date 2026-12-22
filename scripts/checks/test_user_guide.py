"""Tests du contrôle du guide utilisateur (S25.5)."""
import pathlib
import shutil
import tempfile
import unittest

import user_guide

ROOT = pathlib.Path(__file__).resolve().parents[2]


class GuideTest(unittest.TestCase):
    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp())
        self.guide = self.tmp / "user"
        shutil.copytree(ROOT / "docs/user", self.guide)

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def errors(self):
        return user_guide.check(self.guide, ROOT)

    def edit(self, rel, old, new):
        p = self.guide / rel
        text = p.read_text(encoding="utf-8")
        self.assertIn(old, text)
        p.write_text(text.replace(old, new, 1), encoding="utf-8")

    def test_guide_du_depot_valide(self):
        self.assertEqual(self.errors(), [])

    def test_req01_douze_pages_au_moins(self):
        (self.guide / "sommaire.yaml").write_text("pages: [demarrer, murs]\n", encoding="utf-8")
        self.assertTrue(any("REQ-01" in e for e in self.errors()))

    def test_req02_page_sans_traduction(self):
        (self.guide / "en/murs.md").unlink()
        self.assertIn("fr/murs.md : pas de page en/murs.md (REQ-02)", self.errors())

    def test_req06_lien_et_ancre_absents(self):
        self.edit("fr/demarrer.md", "[murs](murs.md)", "[murs](murs.md#absent)")
        self.edit("en/demarrer.md", "[walls](murs.md)", "[walls](absente.md)")
        errs = self.errors()
        self.assertTrue(any("murs.md#absent" in e and "REQ-06" in e for e in errs), errs)
        self.assertTrue(any("absente.md" in e and "REQ-06" in e for e in errs), errs)

    def test_req06_ancre_existante(self):
        self.edit("fr/demarrer.md", "[murs](murs.md)", "[murs](murs.md#tracer)")
        self.assertEqual(self.errors(), [])

    def test_req07_commande_inconnue(self):
        self.edit("fr/murs.md", "`wall.create`", "`wall.creat`")
        self.assertIn("fr/murs.md : commande inconnue `wall.creat` (REQ-07)", self.errors())

    def test_req08_help_id_unique_et_apparie(self):
        self.edit("fr/murs.md", "help_id: guide.walls", "help_id: guide.start")
        errs = self.errors()
        self.assertTrue(any("déjà pris" in e for e in errs), errs)
        self.assertTrue(any("différent de l'autre langue" in e for e in errs), errs)

    def test_cle_d_interface_inconnue(self):
        self.edit("en/murs.md", "{{t:tool-wall}}", "{{t:tool-wal}}")
        self.assertTrue(any("tool-wal" in e for e in self.errors()))


if __name__ == "__main__":
    unittest.main()
