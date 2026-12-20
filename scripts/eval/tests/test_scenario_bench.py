"""Tests du banc des scénarios (S13.7). Lancer : python3 -m pytest scripts/eval/tests
(ou python3 -m unittest discover -s scripts/eval/tests). Les essais de bout en bout ont besoin de
target/release/plancraft-cli (cargo build --release -p plancraft-cli, ou la variable PLANCRAFT_CLI) ;
sans lui, ils sont sautés.
"""
import json
import os
import pathlib
import sys
import tempfile
import types
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))

import scenario_bench as bench  # noqa: E402
from mcp_agent import Stop  # noqa: E402

ROOT = HERE.parents[2]
CLI = pathlib.Path(os.environ.get("PLANCRAFT_CLI", ROOT / "target" / "release" / "plancraft-cli"))
COMMANDS = ROOT / "docs" / "commands"


def scenarios():
    return {d.name: json.loads((d / "scenario.json").read_text(encoding="utf-8")) for d in bench.scenario_dirs()}


SPEC_METHODS = {"server/discover", "tools/list", "tools/call", "tasks/get", "tasks/result", "tasks/cancel"}


class FakeMcp:
    """Serveur simulé : chaque appel d'outil réussit et rend `{}`."""

    def __init__(self):
        self.calls = []

    def tool(self, name, args):
        self.calls.append((name, args))
        return {"structuredContent": {"proposal_id": "p"}}


def criterion(passed):
    return {"id": "c", "passed": passed}


class Scenarios(unittest.TestCase):
    def test_req01_dix_scenarios_valides(self):
        all_ = scenarios()
        self.assertEqual(len(all_), 10)
        schema = bench.load_schema()
        for name, s in all_.items():
            with self.subTest(name):
                self.assertEqual(bench.validate(s, schema), [])
                self.assertEqual(s["id"], name)
                self.assertTrue((bench.SCENARIOS / name / "scripted.json").exists())

    def test_req02_expression_libre_refusee(self):
        s = scenarios()["cloison"]
        s["criteria"][0]["expr"] = "len(walls) == 5"
        self.assertTrue(any("expr" in e for e in bench.validate(s)))
        s = scenarios()["cloison"]
        s["criteria"][0]["op"] = "lambda"
        self.assertNotEqual(bench.validate(s), [])

    def test_req02_criteres_par_commandes_de_lecture(self):
        """Chaque critère lit le projet par une commande `read` du registre ; une commande pas
        encore publiée (story en cours) a une mesure de repli publiée."""
        for name, s in scenarios().items():
            for c in s["criteria"]:
                measures = [c] + ([c["fallback"]] if "fallback" in c else [])
                published = [m for m in measures if (COMMANDS / f"{m['command']}.schema.json").exists()]
                with self.subTest(f"{name}/{c['id']}"):
                    self.assertTrue(published, f"{c['command']} absente du registre, sans repli")
                    for m in published:
                        kind = json.loads((COMMANDS / f"{m['command']}.schema.json").read_text())["kind"]
                        self.assertEqual(kind, "read", m["command"])
                        if "foreach" in m:
                            f = json.loads((COMMANDS / f"{m['foreach']['command']}.schema.json").read_text())
                            self.assertEqual(f["kind"], "read")

    def test_scenarios_qui_modifient(self):
        for name, s in scenarios().items():
            with self.subTest(name):
                self.assertTrue(s.get("requests_change"))


class Criteres(unittest.TestCase):
    def test_req07_trois_sur_quatre(self):
        self.assertEqual(bench.score([criterion(True)] * 3 + [criterion(False)]), 75)
        self.assertEqual(bench.score([criterion(True)] * 4), 100)
        self.assertEqual(bench.score([]), 0)

    def test_selection_filtre_agregat(self):
        out = {"rooms": [{"usage": "bedroom", "w": 2}, {"usage": "bedroom", "w": 3}, {"usage": "living", "w": 5}]}
        read = lambda name, i: out  # noqa: E731
        c = {"id": "x", "command": "room.list", "select": "rooms", "where": {"usage": "bedroom"}, "agg": "count",
             "op": "eq", "value": 2}
        self.assertTrue(bench.evaluate(c, read, {"doc": "d"}, {"room.list"})["passed"])
        c = {**c, "agg": "sum:w", "op": "between", "value": [4, 6]}
        self.assertTrue(bench.evaluate(c, read, {"doc": "d"}, {"room.list"})["passed"])
        c = {**c, "where": {"w": {"op": "ge", "value": 3}}, "agg": "count", "op": "eq", "value": 2}
        self.assertTrue(bench.evaluate(c, read, {"doc": "d"}, {"room.list"})["passed"])

    def test_repli_si_commande_absente(self):
        c = {"id": "v", "command": "ventilation.check", "select": "findings", "agg": "count", "op": "eq", "value": 0,
             "fallback": {"command": "elec.list", "select": "devices", "agg": "count", "op": "ge", "value": 1}}
        seen = []

        def read(name, i):
            seen.append(name)
            return {"devices": [{}], "findings": []}

        r = bench.evaluate(c, read, {"doc": "d"}, {"elec.list"})
        self.assertEqual((r["command"], r["passed"], seen), ("elec.list", True, ["elec.list"]))
        seen.clear()
        r = bench.evaluate(c, read, {"doc": "d"}, {"elec.list", "ventilation.check"})
        self.assertEqual((r["command"], seen), ("ventilation.check", ["ventilation.check"]))

    def test_commande_en_echec_critere_non_atteint(self):
        def read(name, i):
            raise RuntimeError("stair_not_found")

        r = bench.evaluate({"id": "s", "command": "stair.check", "op": "exists"}, read, {"doc": "d"}, set())
        self.assertFalse(r["passed"])
        self.assertIn("stair_not_found", r["error"])

    def test_req09_regression_en_tete(self):
        previous = {"agent": "claude", "scenarios": [{"scenario": "cloison", "score": 90}, {"scenario": "metre", "score": 80}]}
        report = {"agent": "claude", "model": "m", "date": "d", "mean": 70, "scenarios": [
            {"scenario": "cloison", "score": 60, "criteria": [], "tool_calls": 3, "tool_errors": 0, "seconds": 1, "stopped": None},
            {"scenario": "metre", "score": 70, "criteria": [], "tool_calls": 3, "tool_errors": 0, "seconds": 1, "stopped": None},
        ]}
        report["regressions"] = bench.regressions(report, previous)
        self.assertEqual(report["regressions"], [{"scenario": "cloison", "before": 90, "after": 60}])
        first = bench.markdown(report).splitlines()[0]
        self.assertTrue(first.startswith("**Régression**"), first)
        self.assertIn("cloison", first)


class Porte(unittest.TestCase):
    def gate(self, **kw):
        kinds = {"room.list": "read", "wall.create": "write", "proposal.create": "session", "proposal.apply": "session"}
        return bench.Gate(FakeMcp(), kinds, "doc-1", **kw)

    def test_req06_ecriture_directe_refusee(self):
        g = self.gate()
        r = g.call("wall.create", {"level_id": "l", "points": [[0, 0], [1, 0]]})
        self.assertTrue(r["isError"])
        self.assertEqual(r["structuredContent"]["error"]["code"], "proposal_required")
        self.assertEqual(g.mcp.calls, [])
        g.call("proposal.create", {"title": "t", "steps": []})
        g.call("proposal.apply", {"proposal_id": "p"})
        self.assertEqual([c[0] for c in g.mcp.calls], ["proposal.create", "proposal.apply"])
        self.assertEqual(g.mcp.calls[1][1], {"proposal_id": "p", "doc": "doc-1", "confirm": "auto"})

    def test_req04_agent_claude_outils_et_porte(self):
        """L'agent Claude reçoit les outils de base et les lectures du scénario, jamais une commande
        modifiante ; ses appels passent par la porte (sans appel réel au modèle)."""
        listed = {n: {"name": n, "description": n, "inputSchema": {"type": "object"}}
                  for n in bench.BASE_TOOLS + ["wall.list", "opening.list", "room.list", "wall.create"]}
        g = self.gate()
        seen = {}

        def fake_loop(model, system, content, tools, run_tool, max_turns, effort):
            seen["tools"] = [t["name"] for t in tools]
            seen["write"] = run_tool("wall__create", {})
            seen["read"] = run_tool("room__list", {})
            return {"summary": "fini", "usage": {}}

        real = bench.claude_loop
        bench.claude_loop = fake_loop
        try:
            out = bench.claude_agent(g, scenarios()["cloison"], {"doc": "doc-1", "level": "l"}, listed, "m", "high")
        finally:
            bench.claude_loop = real
        self.assertEqual(out["summary"], "fini")
        self.assertIn("proposal__create", seen["tools"])
        self.assertIn("wall__list", seen["tools"])
        self.assertNotIn("wall__create", seen["tools"])
        self.assertEqual(seen["write"][1], True)
        self.assertEqual(seen["read"][1], False)

    def test_req10_arret_a_60_appels(self):
        g = self.gate()
        looping = {"steps": [{"tool": "room.list", "input": {}}] * 500}
        with self.assertRaises(Stop):
            bench.scripted_agent(g, looping, {})
        self.assertEqual(len(g.log), 60)
        self.assertEqual(len(g.mcp.calls), 60)
        self.assertIn("60", g.stopped)

    def test_req10_arret_a_15_minutes(self):
        now = [0.0]
        g = self.gate(clock=lambda: now[0])
        g.call("room.list", {})
        now[0] = 15 * 60 + 1
        with self.assertRaises(Stop):
            g.call("room.list", {})
        self.assertIn("15 minutes", g.stopped)

    def test_limites_du_scenario_plafonnees(self):
        s = scenarios()["cloison"]
        s["limits"] = {"max_tool_calls": 200}
        self.assertNotEqual(bench.validate(s), [])

    def test_variables_et_identifiants_stables(self):
        env = {"doc": "d", "ids": ["a", "b"]}
        self.assertEqual(bench.resolve({"x": "${ids}", "y": "doc ${doc}"}, env), {"x": ["a", "b"], "y": "doc d"})
        self.assertEqual(bench.resolve("${uuid:mur}", env), bench.resolve("${uuid:mur}", env))
        self.assertNotEqual(bench.resolve("${uuid:mur}", env), bench.resolve("${uuid:porte}", env))
        out = {"results": [{"cabinet_ids": [1, 2]}, {"cabinet_ids": [3]}]}
        self.assertEqual(bench.select(out, "results.*.cabinet_ids.*"), [1, 2, 3])


@unittest.skipUnless(CLI.exists(), "target/release/plancraft-cli absent : cargo build --release -p plancraft-cli")
class BoutEnBout(unittest.TestCase):
    """Le banc réel avec l'agent témoin."""

    @classmethod
    def setUpClass(cls):
        cls.out = tempfile.mkdtemp()
        cls.code = bench.main(["--agent", "scripted", "--cli", str(CLI), "--out", cls.out])
        cls.report = json.loads((pathlib.Path(cls.out) / "rapport.json").read_text(encoding="utf-8"))

    def test_req03_dix_notes_de_100(self):
        self.assertEqual(self.code, 0)
        self.assertEqual([s["score"] for s in self.report["scenarios"]], [100] * 10)
        self.assertTrue((pathlib.Path(self.out) / "rapport.md").exists())

    def test_req05_mcp_2026_07_28_sans_initialize(self):
        for s in self.report["scenarios"]:
            with self.subTest(s["scenario"]):
                # Méthodes sans état de la spécification 2026-07-28 seulement : ni poignée de main
                # ni session.
                self.assertLessEqual(set(s["protocol"]["methods"]), SPEC_METHODS)
                self.assertEqual(s["protocol"]["versions"], ["2026-07-28"])
                self.assertGreater(s["protocol"]["requests"], 0)

    def test_req06_cloison_par_proposition(self):
        s = next(s for s in self.report["scenarios"] if s["scenario"] == "cloison")
        tools = s["tools"]
        self.assertIn("proposal.create", tools)
        self.assertLess(tools.index("proposal.create"), tools.index("proposal.apply"))
        self.assertFalse({"wall.create", "door.place"} & set(tools))

    def test_criteres_discriminants(self):
        """Sans agent, aucun scénario n'est réussi : les critères mesurent le travail demandé."""
        args = types.SimpleNamespace(cli=str(CLI), agent="scripted")
        real = bench.scripted_agent
        bench.scripted_agent = lambda gate, script, env: "rien"
        try:
            for d in bench.scenario_dirs():
                with self.subTest(d.name):
                    self.assertLess(bench.run_scenario(args, d)["score"], 100)
        finally:
            bench.scripted_agent = real


if __name__ == "__main__":
    unittest.main()
