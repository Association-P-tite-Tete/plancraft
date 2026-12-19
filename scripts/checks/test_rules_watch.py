"""Tests de la veille réglementaire (S18.8, scripts/rules_watch.py).
Lancer : python3 -m unittest discover -s scripts/checks -p "test_*.py" """
import datetime as dt
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

import rules_watch as rw  # noqa: E402

TODAY = dt.date(2027, 12, 20)


def version(valid_from, status="verified", verified_on=None, valid_until=None):
    v = {"valid_from": valid_from, "status": status, "parameters": {},
         "source": {"text": "Code de la construction et de l'habitation", "article": "R156-1",
                    "url": "https://www.legifrance.gouv.fr/"}}
    if verified_on:
        v["verified_on"], v["verified_by"] = verified_on, "Relecteur"
    if valid_until:
        v["valid_until"] = valid_until
    return v


def rules_file(*rules):
    return json.dumps({"rules": [{"id": i, "versions": vs} for i, vs in rules]}, indent=2)


class Repo:
    """Dépôt temporaire avec data/rules/fr/*.json."""

    def __enter__(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        (self.root / "data/rules/fr").mkdir(parents=True)
        (self.root / "docs").mkdir()
        return self

    def write(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8")

    def git(self, *args):
        return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], cwd=self.root,
                              check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, msg):
        self.git("add", "-A")
        self.git("commit", "-q", "-m", msg)
        return self.git("rev-parse", "HEAD")

    def __exit__(self, *exc):
        self.tmp.cleanup()


class FakeApi:
    def __init__(self):
        self.issues, self.calls = [], []

    def __call__(self, path, method="GET", data=None):
        self.calls.append((method, path))
        if method == "POST":
            n = len(self.issues) + 1
            self.issues.append({"number": n, "state": "open", "labels": [{"name": l} for l in data["labels"]],
                                "title": data["title"], "body": data["body"]})
            return self.issues[-1]
        if method == "PATCH":
            n = int(path.split("/")[1])
            issue = next(i for i in self.issues if i["number"] == n)
            issue.update(data)
            return issue
        return [i for i in self.issues if rw.LABEL in {l["name"] for l in i["labels"]}]


def run_alert(root, api, today=TODAY):
    stale = rw.stale_rules(today, root=root)
    body = rw.render(stale, today)
    return rw.sync_issue(stale, body, rw.list_issues(api), api), stale, body


class StaleTest(unittest.TestCase):
    def test_req01_regle_verifiee_il_y_a_13_mois(self):
        with Repo() as r:
            r.write("data/rules/fr/surface.json", rules_file(
                ("fr.test.old", [version("2021-07-01", verified_on="2026-11-20")]),
                ("fr.test.recent", [version("2021-07-01", verified_on="2027-01-05")]),
                ("fr.test.unverified", [version("2021-07-01", status="unverified")]),
                ("fr.test.superseded", [version("2000-01-01", verified_on="2020-01-01", valid_until="2021-01-01"),
                                        version("2021-01-01", verified_on="2027-06-01")]),
            ))
            r.write("data/rules/fr/pack.json", json.dumps({"rules": [{"id": "pas.une.regle"}]}))
            stale = rw.stale_rules(TODAY, root=r.root)
            self.assertEqual([s["id"] for s in stale], ["fr.test.old"])
            body = rw.render(stale, TODAY)
            self.assertIn("`fr.test.old`", body)
            self.assertIn("2026-11-20", body)
            self.assertIn("R156-1", body)
            self.assertNotIn("fr.test.recent", body)

    def test_borne_douze_mois(self):
        self.assertEqual(rw.months_ago(dt.date(2027, 12, 20), 12), dt.date(2026, 12, 20))
        self.assertEqual(rw.months_ago(dt.date(2027, 3, 31), 1), dt.date(2027, 2, 28))
        with Repo() as r:
            r.write("data/rules/fr/a.json", rules_file(("fr.a", [version("2020-01-01", verified_on="2026-12-20")])))
            self.assertEqual(rw.stale_rules(TODAY, root=r.root), [])
            self.assertEqual(len(rw.stale_rules(TODAY + dt.timedelta(days=1), root=r.root)), 1)

    def test_depot_reel_se_lit(self):
        # Les fichiers du dépôt se lisent ; aujourd'hui aucune règle n'a plus de 12 mois.
        self.assertEqual(rw.stale_rules(dt.date(2026, 12, 19)), [])
        self.assertTrue(rw.rule_files())


class IssueTest(unittest.TestCase):
    def test_req04_deux_executions_un_seul_ticket(self):
        with Repo() as r:
            r.write("data/rules/fr/a.json", rules_file(("fr.a", [version("2020-01-01", verified_on="2025-01-01")])))
            api = FakeApi()
            self.assertEqual(run_alert(r.root, api)[0], "created")
            self.assertEqual(run_alert(r.root, api)[0], "none")
            self.assertEqual(run_alert(r.root, api, TODAY + dt.timedelta(days=31))[0], "updated")
            self.assertEqual(len(api.issues), 1)
            self.assertEqual([m for m, _ in api.calls].count("POST"), 1)

    def test_ticket_ferme_puis_rouvert(self):
        with Repo() as r:
            api = FakeApi()
            r.write("data/rules/fr/a.json", rules_file(("fr.a", [version("2020-01-01", verified_on="2025-01-01")])))
            run_alert(r.root, api)
            r.write("data/rules/fr/a.json", rules_file(("fr.a", [version("2020-01-01", verified_on="2027-12-01")])))
            self.assertEqual(run_alert(r.root, api)[0], "closed")
            self.assertEqual(api.issues[0]["state"], "closed")
            self.assertEqual(run_alert(r.root, api)[0], "none")
            r.write("data/rules/fr/a.json", rules_file(("fr.a", [version("2020-01-01", verified_on="2025-01-01")])))
            self.assertEqual(run_alert(r.root, api)[0], "updated")
            self.assertEqual(api.issues[0]["state"], "open")
            self.assertEqual(len(api.issues), 1)

    def test_rien_a_signaler_pas_de_ticket(self):
        with Repo() as r:
            r.write("data/rules/fr/a.json", rules_file(("fr.a", [version("2020-01-01", status="unverified")])))
            api = FakeApi()
            self.assertEqual(run_alert(r.root, api)[0], "none")
            self.assertEqual(api.issues, [])

    def test_alerte_n_ecrit_pas_les_regles(self):
        with Repo() as r:
            text = rules_file(("fr.a", [version("2020-01-01", verified_on="2025-01-01")]))
            r.write("data/rules/fr/a.json", text)
            run_alert(r.root, FakeApi())
            self.assertEqual((r.root / "data/rules/fr/a.json").read_text(encoding="utf-8"), text)


class ChangelogTest(unittest.TestCase):
    def setUp(self):
        self.r = Repo().__enter__()
        self.r.git("init", "-q")
        self.r.write("data/rules/fr/a.json", rules_file(("fr.a.one", [version("2020-01-01", status="unverified")]),
                                                        ("fr.a.two", [version("2020-01-01", status="unverified")])))
        self.r.write(rw.CHANGELOG, "# Journal\n")
        self.base = self.r.commit("base")

    def tearDown(self):
        self.r.__exit__()

    def check(self):
        head = self.r.commit("change")
        return rw.check_changelog(*rw.collect(self.base, head, root=self.r.root))

    def test_req02_pr_sans_entree_echoue(self):
        self.r.write("data/rules/fr/a.json", rules_file(
            ("fr.a.one", [version("2020-01-01", verified_on="2026-12-19")]),
            ("fr.a.two", [version("2020-01-01", status="unverified")])))
        errors = self.check()
        self.assertEqual(len(errors), 1)
        self.assertIn("data/rules/fr/a.json", errors[0])

    def test_entree_qui_cite_la_regle_passe(self):
        self.r.write("data/rules/fr/a.json", rules_file(
            ("fr.a.one", [version("2020-01-01", verified_on="2026-12-19")]),
            ("fr.a.two", [version("2020-01-01", status="unverified")])))
        self.r.write(rw.CHANGELOG, "# Journal\n\n## 2026-12-19 — essai\n- `fr.a.one` : vérifiée.\n")
        self.assertEqual(self.check(), [])

    def test_entree_qui_oublie_une_regle_echoue(self):
        self.r.write("data/rules/fr/a.json", rules_file(
            ("fr.a.one", [version("2020-01-01", verified_on="2026-12-19")]),
            ("fr.a.three", [version("2020-01-01", status="unverified")])))
        self.r.write(rw.CHANGELOG, "# Journal\n\n## 2026-12-19 — essai\n- `fr.a.one` : vérifiée.\n")
        errors = self.check()
        self.assertEqual(len(errors), 1)
        self.assertIn("fr.a.three", errors[0])
        self.assertIn("fr.a.two", errors[0])
        self.assertNotIn("fr.a.one", errors[0])

    def test_prefixe_ne_compte_pas(self):
        # `fr.a.one_bis` ne cite pas `fr.a.one`.
        self.r.write("data/rules/fr/a.json", rules_file(
            ("fr.a.one", [version("2020-01-01", verified_on="2026-12-19")]),
            ("fr.a.two", [version("2020-01-01", status="unverified")])))
        self.r.write(rw.CHANGELOG, "# Journal\n\n- `fr.a.one_bis` : autre.\n")
        self.assertEqual(len(self.check()), 1)

    def test_autres_fichiers_ignores(self):
        self.r.write("data/rules/README.md", "doc\n")
        self.r.write("data/rules/schema.json", "{}\n")
        self.r.write("data/rules/fr/pack.json", "{}\n")
        self.assertEqual(self.check(), [])

    def test_mise_en_forme_seule_demande_une_entree(self):
        text = rules_file(("fr.a.one", [version("2020-01-01", status="unverified")]),
                          ("fr.a.two", [version("2020-01-01", status="unverified")]))
        self.r.write("data/rules/fr/a.json", json.dumps(json.loads(text)))
        self.assertEqual(len(self.check()), 1)
        self.r.write(rw.CHANGELOG, "# Journal\n\n- Mise en forme de data/rules/fr/a.json.\n")
        self.assertEqual(self.check(), [])


if __name__ == "__main__":
    unittest.main()
