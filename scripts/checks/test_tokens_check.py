"""Tests du contrôle des jetons de design (S14.7/REQ-01, REQ-03, REQ-04, REQ-05)."""
import json
import pathlib
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import tokens_check  # noqa: E402

ROOT = tokens_check.ROOT


class Repo:
    """Copie minimale du dépôt : jetons, README des icônes, licences des polices."""

    def __init__(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        for rel in ["design/tokens.json", "assets/icons/README.md"]:
            (self.root / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / rel, self.root / rel)
        tokens = json.loads((ROOT / "design/tokens.json").read_text(encoding="utf-8"))
        for f in tokens["font"].values():
            for key in ("file", "license"):
                p = self.root / f[key]
                p.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(ROOT / f["license"], p)
        (self.root / "apps/desktop/ui/src").mkdir(parents=True)

    def tokens(self):
        return json.loads((self.root / "design/tokens.json").read_text(encoding="utf-8"))

    def write_tokens(self, t):
        (self.root / "design/tokens.json").write_text(json.dumps(t), encoding="utf-8")

    def __enter__(self):
        return self

    def __exit__(self, *a):
        self.tmp.cleanup()


class TokensCheck(unittest.TestCase):
    def test_depot_conforme(self):
        self.assertEqual(tokens_check.run(ROOT), [])

    def test_req04_texte_gris_clair_sur_blanc_nomme_le_jeton(self):
        with Repo() as r:
            t = r.tokens()
            t["hint"] = {"light": "#C8CDD2", "dark": "#9AA6B2"}
            t["contrast"].append({"text": "hint", "on": ["surface.panel"], "min": 4.5})
            r.write_tokens(t)
            errors = tokens_check.run(r.root)
            self.assertEqual(len(errors), 1, errors)
            self.assertIn("« hint »", errors[0])
            self.assertIn("thème light", errors[0])

    def test_req03_couleur_de_metier_differente_du_readme(self):
        with Repo() as r:
            t = r.tokens()
            t["trade"]["electricity"]["light"] = "#C2410D"
            r.write_tokens(t)
            errors = tokens_check.run(r.root)
            self.assertTrue(any("trade.electricity" in e and "#C2410C" in e for e in errors), errors)

    def test_req01_couleur_de_metier_en_dur_dans_apps(self):
        with Repo() as r:
            (r.root / "apps/desktop/ui/src/x.svelte").write_text(
                "<style>.a { color: #0b6bcb; }</style>\n", encoding="utf-8"
            )
            (r.root / "apps/desktop/ui/tokens.json").write_text("{}", encoding="utf-8")
            errors = tokens_check.run(r.root)
            self.assertTrue(any("trade.water" in e and "x.svelte:1" in e for e in errors), errors)
            self.assertTrue(any("second fichier de jetons" in e for e in errors), errors)

    def test_s24_25_req09_style_en_dur(self):
        with Repo() as r:
            f = r.root / "apps/desktop/ui/src/y.svelte"
            f.write_text(
                "{#if a}{/if}\n<style>\n/* #fff */\n.a { border-radius: 7px; }\n.b { color: #abc; }\n"
                ".c { border-radius: var(--radius-small); }\n.d { border-radius: 50%; }\n</style>\n",
                encoding="utf-8",
            )
            errors = [e for e in tokens_check.run(r.root) if "écrit en dur" in e]
            self.assertEqual([e.split(" ")[0] for e in errors], ["apps/desktop/ui/src/y.svelte:4", "apps/desktop/ui/src/y.svelte:5"])

    def test_req05_police_absente_et_chargement_reseau(self):
        with Repo() as r:
            t = r.tokens()
            (r.root / t["font"]["mono"]["file"]).unlink()
            (r.root / "apps/desktop/ui/src/f.css").write_text(
                '@font-face { src: url("https://fonts.example.org/x.woff2"); }\n', encoding="utf-8"
            )
            errors = tokens_check.run(r.root)
            self.assertTrue(any("mono" in e and "file absent" in e for e in errors), errors)
            self.assertTrue(any("chargement réseau" in e for e in errors), errors)

    def test_contraste_wcag(self):
        self.assertAlmostEqual(tokens_check.contrast("#000000", "#FFFFFF"), 21.0, places=2)
        self.assertAlmostEqual(tokens_check.contrast("#FFFFFF", "#FFFFFF"), 1.0, places=2)


if __name__ == "__main__":
    unittest.main()
