"""Tests du contrôle des noms sur les commits du robot (denylist_robot.py)."""
import pathlib
import sys
import unittest

import yaml

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

from common import ROOT, load_config  # noqa: E402
from denylist_check import diff_from_api  # noqa: E402
from denylist_robot import CHECK_NAME, ROBOT, check_branch  # noqa: E402

CFG = load_config()
WORKFLOWS = ROOT / ".github/workflows"


def pull(number=1, sha="aaa"):
    return {"number": number, "head": {"sha": sha}}


class Api:
    """API GitHub simulée : une liste de PR par lecture, l'auteur de la tête, les contrôles posés."""

    def __init__(self, *pulls, author=ROBOT, checks=0):
        self.pulls, self.author, self.checks = list(pulls), author, checks
        self.posted, self.read = [], []

    def __call__(self, path, method="GET", data=None):
        if method == "POST":
            self.posted.append((path, data))
            return data
        self.read.append(path)
        if "/check-runs?" in path:
            return {"total_count": self.checks}
        if "/commits/" in path:
            return {"author": {"login": self.author} if self.author else None}
        return self.pulls.pop(0) if len(self.pulls) > 1 else self.pulls[0]


def diffs(**lines):
    """Diff par PR : pr1="texte ajouté"."""
    return lambda repo, n: diff_from_api([{"filename": "README.md", "status": "modified", "changes": 1,
                                           "patch": f"@@ -0,0 +1 @@\n+{lines[f'pr{n}']}"}])


def check(api, **lines):
    return check_branch("org/depot", "claude/x&y", CFG, ["produitinterdit"], "https://exemple.test/run",
                        api=api, diff_of=diffs(**(lines or {"pr1": "texte propre"})))


class RobotTest(unittest.TestCase):
    def test_resultat_publie_sur_la_tete(self):
        api = Api([pull()])
        check(api)
        (path, posted), = api.posted
        self.assertEqual(path, "repos/org/depot/check-runs")
        self.assertEqual((posted["name"], posted["head_sha"], posted["status"], posted["conclusion"]),
                         (CHECK_NAME, "aaa", "completed", "success"))
        self.assertIn("head=org%3Aclaude%2Fx%26y&", api.read[0])

    def test_nom_interdit_refuse_sans_etre_repete(self):
        api = Api([pull()])
        check(api, pr1="Comme ProduitInterdit fait")
        posted = api.posted[0][1]
        self.assertEqual(posted["conclusion"], "failure")
        self.assertIn("README.md:1", posted["output"]["summary"])
        self.assertNotIn("produitinterdit", str(posted).lower())

    def test_rien_si_la_tete_n_est_pas_du_robot(self):
        for author in ("quelqu-un", None):
            api = Api([pull()], author=author)
            self.assertEqual(check(api), [])
            self.assertEqual(api.posted, [])

    def test_rien_si_le_controle_existe_deja(self):
        api = Api([pull()], checks=1)
        check(api)
        self.assertEqual(api.posted, [])

    def test_rien_sans_pr_ouverte(self):
        api = Api([])
        check(api)
        self.assertEqual(api.posted, [])

    def test_rien_si_la_branche_bouge_pendant_le_controle(self):
        api = Api([pull()], [pull(sha="bbb")])
        check(api)
        self.assertEqual(api.posted, [])

    def test_une_seule_pr_fautive_suffit(self):
        api = Api([pull(1), pull(2)])
        check(api, pr1="texte propre", pr2="ProduitInterdit")
        self.assertEqual([c["conclusion"] for _, c in api.posted], ["failure"])


class WorkflowTest(unittest.TestCase):
    def load(self, name):
        # « on » est lu comme le booléen True par YAML 1.1.
        return yaml.safe_load((WORKFLOWS / name).read_text(encoding="utf-8"))

    def test_nom_du_controle_requis(self):
        self.assertEqual(self.load("denylist-check.yml")["jobs"]["noms"]["name"], CHECK_NAME)
        self.assertNotEqual(self.load("denylist-robot.yml")["jobs"]["robot"]["name"], CHECK_NAME)

    def test_declencheur_et_droits(self):
        wf = self.load("denylist-robot.yml")
        self.assertEqual(wf[True]["workflow_run"]["workflows"], [self.load("ci.yml")["name"]])
        self.assertEqual(wf["permissions"], {})
        self.assertEqual(wf["jobs"]["robot"]["permissions"],
                         {"contents": "read", "pull-requests": "read", "checks": "write"})

    def test_code_de_la_pr_jamais_recupere(self):
        checkout = self.load("denylist-robot.yml")["jobs"]["robot"]["steps"][0]
        self.assertEqual(checkout["with"], {"persist-credentials": False})


if __name__ == "__main__":
    unittest.main()
