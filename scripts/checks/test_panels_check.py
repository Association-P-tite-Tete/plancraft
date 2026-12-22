"""Tests du contrôle des panneaux déclarés (S24.2/REQ-01, REQ-03)."""
import json
import pathlib
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import panels_check  # noqa: E402

ROOT = panels_check.ROOT


class Repo:
    """Copie minimale du dépôt : déclaration, registre et composants, icônes, textes."""

    def __init__(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        for rel in [panels_check.PANELS, panels_check.REGISTRY, panels_check.MANIFEST]:
            self.copy(rel)
        for path in panels_check.registry(ROOT).values():
            target = ((ROOT / panels_check.REGISTRY).parent / path).resolve()
            self.copy(str(target.relative_to(ROOT)))
        for lang in panels_check.LOCALES:
            for f in (ROOT / "crates/plancraft-i18n/locales" / lang).glob("*.ftl"):
                self.copy(str(f.relative_to(ROOT)))
            for f in (ROOT / panels_check.GUIDE / lang).glob("*.md"):
                self.copy(str(f.relative_to(ROOT)))

    def copy(self, rel):
        (self.root / rel).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(ROOT / rel, self.root / rel)

    def edit(self, change):
        p = self.root / panels_check.PANELS
        data = json.loads(p.read_text(encoding="utf-8"))
        change(data)
        p.write_text(json.dumps(data), encoding="utf-8")

    def close(self):
        self.tmp.cleanup()


class PanelsCheck(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()

    def tearDown(self):
        self.repo.close()

    def test_depot_coherent(self):
        self.assertEqual(panels_check.check(ROOT), [])
        self.assertEqual(panels_check.check(self.repo.root), [])

    def test_req03_composant_absent(self):
        self.repo.edit(
            lambda d: d["panels"].append(
                {"id": "foo", "component": "foo", "icon": "plus", "slot": "right", "mode": "simple", "refresh": [], "help_id": "guide.index"}
            )
        )
        errors = panels_check.check(self.repo.root)
        self.assertTrue(any("composant `foo` absent" in e for e in errors), errors)
        self.assertTrue(any("panel-foo-name" in e for e in errors), errors)

    def test_req01_schema(self):
        def change(d):
            d["panels"][0]["slot"] = "top"
            d["panels"][1]["icon"] = "inconnue"
            d["panels"][2]["extra"] = 1
            d["panels"][3]["id"] = d["panels"][0]["id"]
        self.repo.edit(change)
        errors = panels_check.check(self.repo.root)
        self.assertTrue(any("emplacement `top`" in e for e in errors), errors)
        self.assertTrue(any("icône `inconnue`" in e for e in errors), errors)
        self.assertTrue(any("champ `extra` inconnu" in e for e in errors), errors)
        self.assertTrue(any("en double" in e for e in errors), errors)


    def test_s25_4_help_id_absent_du_guide(self):
        def change(d):
            d["panels"][0]["help_id"] = "guide.absent"

        self.repo.edit(change)
        errors = panels_check.check(self.repo.root)
        self.assertTrue(any("help_id `guide.absent`" in e for e in errors), errors)

    def test_s25_4_help_id_obligatoire(self):
        def change(d):
            del d["panels"][0]["help_id"]

        self.repo.edit(change)
        errors = panels_check.check(self.repo.root)
        self.assertTrue(any("help_id" in e for e in errors), errors)

if __name__ == "__main__":
    unittest.main()
