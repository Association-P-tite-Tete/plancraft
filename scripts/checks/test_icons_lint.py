"""Tests du contrôle du jeu d'icônes (S14.8/REQ-03 à REQ-06)."""
import json
import pathlib
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import icons_lint  # noqa: E402

ROOT = icons_lint.ROOT
OK = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><path d="M3 3H29" stroke="#15202B"/></svg>'


class Repo:
    """Copie du dépôt réduite aux jetons et au jeu d'icônes."""

    def __enter__(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        (self.root / "design").mkdir()
        shutil.copy(ROOT / "design/tokens.json", self.root / "design/tokens.json")
        shutil.copytree(ROOT / "assets/icons", self.root / "assets/icons")
        return self

    def __exit__(self, *exc):
        self.tmp.cleanup()

    def manifest(self):
        return json.loads((self.root / "assets/icons/manifest.json").read_text(encoding="utf-8"))

    def write_manifest(self, m):
        (self.root / "assets/icons/manifest.json").write_text(json.dumps(m), encoding="utf-8")

    def write_icon(self, rel, text):
        (self.root / "assets/icons" / rel).write_text(text, encoding="utf-8")

    def errors(self):
        return icons_lint.run(self.root)[0]


class IconsLint(unittest.TestCase):
    def test_depot_conforme(self):
        errors, count = icons_lint.run()
        self.assertEqual(errors, [])
        self.assertEqual(count, 116)

    def test_req03_entree_sans_fichier(self):
        with Repo() as r:
            m = r.manifest()
            m["icons"].append({"id": "fantome", "style": "calque", "file": "outils/fantome.svg",
                               "family": "Application", "accent": "#15202B"})
            r.write_manifest(m)
            errors = r.errors()
            self.assertTrue(any("« fantome »" in e and "fichier absent" in e for e in errors), errors)

    def test_req04_viewbox_24(self):
        with Repo() as r:
            r.write_icon("outils/wall.svg", OK.replace("0 0 32 32", "0 0 24 24"))
            errors = r.errors()
            self.assertTrue(any("wall.svg" in e and "viewBox" in e for e in errors), errors)

    def test_req05_texte_et_police(self):
        with Repo() as r:
            r.write_icon("outils/wall.svg", OK.replace("</svg>", '<text x="1" y="9">A</text></svg>'))
            r.write_icon("outils/door.svg", OK.replace("<path", '<path font-family="Arial"'))
            errors = r.errors()
            self.assertTrue(any("wall.svg" in e and "« text »" in e for e in errors), errors)
            self.assertTrue(any("door.svg" in e and "police" in e for e in errors), errors)

    def test_req06_couleur_hors_jetons(self):
        with Repo() as r:
            r.write_icon("outils/wall.svg", OK.replace("#15202B", "#FF00FF"))
            r.write_icon("outils/door.svg", OK.replace('stroke="#15202B"', 'style="fill:#ABCDEF"'))
            errors = r.errors()
            self.assertTrue(any("wall.svg" in e and "#FF00FF" in e for e in errors), errors)
            self.assertTrue(any("door.svg" in e and "#ABCDEF" in e for e in errors), errors)

    def test_fichier_hors_manifeste(self):
        with Repo() as r:
            r.write_icon("outils/orphelin.svg", OK)
            self.assertTrue(any("orphelin.svg" in e for e in r.errors()))


if __name__ == "__main__":
    unittest.main()
