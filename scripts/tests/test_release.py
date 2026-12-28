"""Tests de scripts/release.py (S25.7). Lancer : python3 -m unittest discover -s scripts/tests -p "test_*.py"

Les fichiers de version sont recopiés dans un dossier temporaire ; aucun test n'appelle GitHub.
"""
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
import release  # noqa: E402


def tree(version: str, tauri: str | None = None) -> pathlib.Path:
    """Dépôt minimal : Cargo.toml du workspace, de l'application, tauri.conf.json, package.json."""
    root = pathlib.Path(tempfile.mkdtemp())
    (root / "apps/desktop/ui").mkdir(parents=True)
    (root / "apps/web").mkdir(parents=True)
    (root / "Cargo.toml").write_text(
        f'[workspace]\nmembers = []\n\n[workspace.package]\nedition = "2021"\nversion = "{version}"\n'
        '\n[workspace.dependencies]\nserde = { version = "1" }\n')
    (root / "apps/desktop/Cargo.toml").write_text(
        f'[package]\nname = "app"\nversion = "{version}"\n\n[dependencies]\ntauri = {{ version = "2" }}\n')
    (root / "apps/desktop/tauri.conf.json").write_text(json.dumps({"version": tauri or version}))
    for p in ("apps/desktop/ui/package.json", "apps/web/package.json"):
        (root / p).write_text(json.dumps({"name": "x", "version": version}))
    return root


class Version(unittest.TestCase):
    def test_depot_reel_lisible(self):
        v = release.versions()
        self.assertEqual(len(set(v.values())), 1, v)
        self.assertTrue(all(v.values()), v)

    def test_concordance(self):
        self.assertEqual(release.check_version("v0.2.0", tree("0.2.0")), [])
        self.assertEqual(release.check_version("v0.2.0-rc.1", tree("0.2.0-rc.1")), [])

    def test_req13_tauri_en_retard(self):
        errors = release.check_version("v0.3.0", tree("0.3.0", tauri="0.2.0"))
        self.assertEqual(len(errors), 1)
        self.assertIn("tauri.conf.json", errors[0])

    def test_req13_etiquette_differente(self):
        self.assertEqual(len(release.check_version("v0.3.0", tree("0.2.0"))), 5)

    def test_etiquette_mal_formee(self):
        self.assertTrue(release.check_version("0.2.0", tree("0.2.0")))
        self.assertTrue(release.check_version("v0.2", tree("0.2.0")))

    def test_changement_de_version(self):
        root = tree("0.2.0")
        (root / "crates/a").mkdir(parents=True)
        dep = root / "crates/a/Cargo.toml"
        dep.write_text('[dependencies]\nplancraft-geom = { version = "0.2.0", path = "../g" }\nautre = { version = "0.2.0" }\n')
        lock = root / "Cargo.lock"
        lock.write_text('name = "plancraft-geom"\nversion = "0.2.0"\n\nname = "autre"\nversion = "0.2.0"\n')
        for f in ("apps/desktop/tauri.conf.json", "apps/desktop/ui/package.json", "apps/web/package.json"):
            (root / f).write_text(json.dumps({"name": "x", "version": "0.2.0"}, indent=2))
        docs = root / "docs/commands.md"
        docs.parent.mkdir(exist_ok=True)
        docs.write_text('  "summary": "PlanCraft 0.2.0",\n  "version": "0.2.0"\n')
        self.assertEqual(len(release.set_version("0.3.0", root)), 8)
        self.assertEqual(docs.read_text(), '  "summary": "PlanCraft 0.3.0",\n  "version": "0.3.0"\n')
        self.assertEqual(release.check_version("v0.3.0", root), [])
        self.assertIn('plancraft-geom = { version = "0.3.0"', dep.read_text())
        self.assertIn('autre = { version = "0.2.0"', dep.read_text())
        self.assertEqual(lock.read_text().count("0.2.0"), 1)
        with self.assertRaises(ValueError):
            release.set_version("0.3", root)
        self.assertEqual(release.main(["set-version", "0.3"]), 1)


class Notes(unittest.TestCase):
    PRS = [
        {"number": 12, "title": "S25.2 : signature des binaires"},
        {"number": 10, "title": "S24.1 : gestes des outils"},
        {"number": 11, "title": "CI : cache des dépendances"},
        {"number": 13, "title": "S24.10 : panneau des calques"},
    ]

    def test_req11_groupes_par_epique(self):
        self.assertEqual(release.epic_of("S24.1 : gestes"), "E24")
        self.assertEqual(release.epic_of("S01.9 : copier"), "E01")
        self.assertEqual(release.epic_of("E05 : surfaces"), "E05")
        self.assertEqual(release.epic_of("CI : cache"), "Divers")
        self.assertEqual(release.epic_of("Bureau : outils"), "Divers")
        text = release.notes("v0.2.0", self.PRS, [])
        e24, e25, other = (text.index(s) for s in ("## E24", "## E25", "## Divers"))
        self.assertLess(e24, e25)
        self.assertLess(e25, other)
        self.assertLess(text.index("(#10)"), text.index("(#13)"))
        self.assertIn("- CI : cache des dépendances (#11)", text)

    def test_req09_non_signes_dans_les_notes(self):
        text = release.notes("v0.2.0", self.PRS, ["Windows (MSI, NSIS)", "macOS (DMG)"])
        self.assertIn("Windows (MSI, NSIS) : non signé", text)
        self.assertIn("macOS (DMG) : non signé", text)
        self.assertIn("« Ouvrir quand même »", text)
        self.assertNotIn("« Ouvrir quand même »", release.notes("v0.2.0", self.PRS, ["Windows (MSI, NSIS)"]))
        self.assertNotIn("non signé", release.notes("v0.2.0", self.PRS, []))

    def test_texte_de_presentation_en_tete(self):
        root = tree("0.2.0")
        (root / "docs/releases").mkdir(parents=True)
        (root / "docs/releases/v0.2.0.md").write_text("Le double-clic marche.\n")
        text = release.notes("v0.2.0", self.PRS, [], root)
        self.assertLess(text.index("Le double-clic marche."), text.index("(#10)"))
        self.assertNotIn("Le double-clic marche.", release.notes("v0.2.1", self.PRS, [], root))

    def test_titre_epique_depuis_docs(self):
        self.assertIn("Parcours complet", release.epic_title("E24"))


class Sbom(unittest.TestCase):
    RUST = {"bomFormat": "CycloneDX", "specVersion": "1.5", "components": [
        {"name": "serde", "version": "1.0.230", "purl": "pkg:cargo/serde@1.0.230"},
        {"name": "tauri", "version": "2.9.0", "purl": "pkg:cargo/tauri@2.9.0"},
    ]}
    NPM = {"bomFormat": "CycloneDX", "specVersion": "1.6", "components": [
        {"name": "svelte", "version": "5.61.1", "purl": "pkg:npm/svelte@5.61.1"},
        {"name": "serde", "version": "1.0.230", "purl": "pkg:cargo/serde@1.0.230"},
    ]}

    def test_req10_fusion_rust_et_npm(self):
        merged = release.merge_sbom([self.RUST, self.NPM], "plancraft-desktop", "0.2.0")
        self.assertEqual(len(merged["components"]), 3)
        self.assertEqual(merged["specVersion"], "1.6")
        self.assertEqual(release.check_sbom(merged), [])

    def test_req10_sans_npm_refuse(self):
        self.assertEqual(release.check_sbom(self.RUST), ["aucun composant pkg:npm"])


if __name__ == "__main__":
    unittest.main()
