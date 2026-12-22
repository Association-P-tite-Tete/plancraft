"""Tests du banc du cas de référence (S13.5). Lancer : python3 -m pytest scripts/eval/tests.
L'essai de bout en bout a besoin de target/release/plancraft-cli (ou PLANCRAFT_CLI), de poppler-utils
et des validateurs IFC de la CI ; sans eux, il est sauté.
"""
import importlib.util
import json
import os
import pathlib
import shutil
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))

import house_bench as bench  # noqa: E402

ROOT = HERE.parents[2]
CASE = ROOT / "tests" / "eval" / "maison-r1"
CLI = pathlib.Path(os.environ.get("PLANCRAFT_CLI", ROOT / "target" / "release" / "plancraft-cli"))
READY = (
    CLI.exists()
    and all(shutil.which(t) for t in ("pdftotext", "pdftoppm", "pdfinfo"))
    and all(importlib.util.find_spec(m) for m in ("ifcopenshell", "ifctester"))
)


def load(name):
    return json.loads((CASE / name).read_text(encoding="utf-8"))


class Donnees(unittest.TestCase):
    def test_req01_plans_et_cahier_des_charges(self):
        case, survey = load("case.json"), load("releve.json")
        self.assertTrue((CASE / case["cahier_des_charges"]).read_text(encoding="utf-8").strip())
        self.assertEqual(len(survey["niveaux"]), 3)
        for level in survey["niveaux"]:
            self.assertTrue((CASE / level["plan"]).read_bytes().startswith(b"%PDF-"))
        self.assertTrue((CASE / survey["reference"]).resolve().is_file())

    def test_req07_surface_du_releve_recalculee(self):
        self.assertAlmostEqual(bench.survey_area(load("releve.json")), 87.96, places=2)

    def test_req02_etapes_numerotees_et_script_du_temoin(self):
        steps = bench.parse_scenario((CASE / "scenario.md").read_text(encoding="utf-8"))
        self.assertEqual([s["n"] for s in steps], list(range(1, 9)))
        self.assertTrue(all(s["title"] and s["request"] for s in steps))
        self.assertEqual(sorted(load("scripted.json")["steps"], key=int), [str(s["n"]) for s in steps])

    def test_scenario_mal_numerote_refuse(self):
        for text in ("", "## 1. A\n\nx\n\n## 3. B\n\ny\n", "## 2. A\n\nx\n"):
            with self.assertRaises(ValueError):
                bench.parse_scenario(text)

    def test_req04_req06_exigences_couvertes(self):
        case = load("case.json")
        ids = {d["id"] for d in case["livrables"]}
        self.assertEqual(
            ids,
            {
                "plan-cave", "plan-rdc", "plan-etage", "electricite", "schema", "plomberie", "cuisine",
                "facades", "coupes", "masse", "a0", "vue-avant", "vue-arriere", "descriptif", "ifc",
            },
        )
        commands = {c["command"] for c in case["criteres"]}
        self.assertLessEqual({"stair.check", "plumb.check", "kitchen.check"}, commands)
        self.assertLess(case["tolerances"]["ecart_max_mm"], 21)
        self.assertEqual(case["tolerances"]["surface_pct"], 1)

    def test_commandes_publiees(self):
        """Critères et outils du cas : commandes du catalogue généré."""
        published = {p.name.removesuffix(".schema.json") for p in (ROOT / "docs" / "commands").glob("*.schema.json")}
        case = load("case.json")
        for name in {c["command"] for c in case["criteres"]} | set(case["outils"]):
            self.assertIn(name, published)


class Ordre(unittest.TestCase):
    def test_req14_cas_reel_en_premier(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            names = lambda **k: [d.name for d in bench.case_dirs(root=root, **k)]  # noqa: E731
            (root / "maison-r1").mkdir()
            (root / "maison-r1" / "case.json").write_text("{}")
            self.assertEqual(names(), ["maison-r1"])
            (root / "maison-reelle").mkdir()
            (root / "maison-reelle" / "case.json").write_text("{}")
            self.assertEqual(names(), ["maison-reelle", "maison-r1"])
            self.assertEqual(names(only=["maison-r1"]), ["maison-r1"])


class Mesures(unittest.TestCase):
    def compare(self, deviation, missing):
        pairs = [{"kind": "wall", "height_deviation_mm": 1}, {"kind": "opening"}]
        answers = {
            "level.list": {"levels": [{"level_id": "a", "name": "RDC"}]},
            "model.compare": {
                "pairs": pairs,
                "max_deviation_mm": deviation,
                "unmatched": {"reference": [{}] * missing, "ours": []},
            },
        }
        return bench.deviations(lambda name, _: answers[name], "d", "r", 20)

    def test_req05_ecart_strict_et_rien_de_manquant(self):
        self.assertTrue(self.compare(19.9, 0)["passed"])
        self.assertFalse(self.compare(20, 0)["passed"])
        self.assertFalse(self.compare(0, 1)["passed"])

    def test_req07_surface_a_un_pour_cent(self):
        def read(_, args):
            return {"totals": {"habitable_mm2": 100.9e6 if args["phase"] == "existing" else 1e6}, "levels": []}

        self.assertTrue(bench.surfaces(read, "d", 100, 1)["passed"])
        self.assertFalse(bench.surfaces(read, "d", 99, 1)["passed"])

    def test_req04_livrable_absent_ou_faux(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = pathlib.Path(tmp)
            spec = {"id": "ifc", "label": "IFC", "fichier": "m.ifc"}
            self.assertEqual(bench.deliverable(spec, out)["error"], "fichier absent")
            (out / "m.ifc").write_text("rien")
            self.assertFalse(bench.deliverable(spec, out)["passed"])
            (out / "m.ifc").write_text("ISO-10303-21;\n")
            self.assertTrue(bench.deliverable(spec, out)["passed"])
            image = {"id": "vue", "label": "Vue", "fichier": "v.png"}
            (out / "v.png").write_text("rien")
            self.assertFalse(bench.deliverable(image, out)["passed"])
            (out / "v.png").write_bytes(b"\x89PNG\r\n\x1a\n")
            self.assertTrue(bench.deliverable(image, out)["passed"])


@unittest.skipUnless(READY, "plancraft-cli, poppler-utils ou validateurs IFC absents")
class BoutEnBout(unittest.TestCase):
    def test_req03_a_req09_temoin(self):
        with tempfile.TemporaryDirectory() as tmp:
            code = bench.main(["--cli", str(CLI), "--case", "maison-r1", "--out", tmp])
            base = pathlib.Path(tmp) / "maison-r1"
            report = json.loads((base / "rapport.json").read_text(encoding="utf-8"))
            self.assertEqual((code, report["error"], report["passed"]), (0, None, True), bench.markdown(report))
            self.assertEqual(report["ui_calls"], 0)
            for key in ("seconds", "commands", "deviations", "deliverables", "captures"):
                self.assertTrue(report[key], key)
            page = (base / "rapport.html").read_text(encoding="utf-8")
            self.assertEqual(page.count("<img "), len(report["captures"]))


if __name__ == "__main__":
    unittest.main()
