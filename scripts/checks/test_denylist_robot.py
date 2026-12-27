"""Tests du contrôle des noms sur les commits du robot (denylist_robot.py)."""
import contextlib
import io
import os
import pathlib
import sys
import tempfile
import unittest
from unittest import mock

import yaml

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

from common import ROOT  # noqa: E402
from denylist_robot import CHECK_NAME, ROBOT, main  # noqa: E402

WORKFLOWS = ROOT / ".github/workflows"


def pull(number=1, sha="aaa"):
    return {"number": number, "head": {"sha": sha}}


def changed(text="texte propre", path="README.md", sha="aaa", **extra):
    return {"filename": path, "status": "modified", "changes": 1, "patch": f"@@ -0,0 +1 @@\n+{text}",
            "contents_url": f"https://api.exemple.test/contents/x?ref={sha}"} | extra


class GitHub:
    """API simulée. pulls : une liste de PR par lecture (la dernière se répète) ; files : par PR."""

    def __init__(self, *pulls, files=None, author=ROBOT, checks=0, statuses=()):
        self.pulls, self.files = list(pulls), files or {1: [changed()]}
        self.author, self.checks, self.statuses = author, checks, list(statuses)
        self.posted, self.read = [], []

    def api(self, path, method="GET", data=None):
        if method == "POST":
            self.posted.append((path, data))
            return data
        self.read.append(path)
        if "/check-runs?" in path:
            return {"total_count": self.checks}
        return {"author": {"login": self.author} if self.author else None}

    def paginate(self, path):
        self.read.append(path)
        if path.endswith("/statuses"):
            return self.statuses
        if path.endswith("/files"):
            return self.files[int(path.split("/")[-2])]
        return self.pulls.pop(0) if len(self.pulls) > 1 else self.pulls[0]


class RobotTest(unittest.TestCase):
    def lancer(self, gh, denylist="produitinterdit"):
        """Lance le script comme le workflow. Garde la sortie et le résumé ; renvoie les statuts posés."""
        with tempfile.TemporaryDirectory() as d:
            summary = pathlib.Path(d, "resume.md")
            summary.touch()
            env = {"GITHUB_REPOSITORY": "org/depot", "HEAD_BRANCH": "claude/x&y",
                   "RUN_URL": "https://exemple.test/run", "GITHUB_STEP_SUMMARY": str(summary),
                   "CLEANROOM_DENYLIST": denylist}
            out = io.StringIO()
            with mock.patch.dict(os.environ, env), contextlib.redirect_stdout(out):
                self.assertEqual(main(gh.api, gh.paginate), 0)
            self.sortie, self.resume = out.getvalue(), summary.read_text(encoding="utf-8")
        return [data for _, data in gh.posted]

    def test_resultat_publie_sur_la_tete(self):
        gh = GitHub([pull()])
        self.assertEqual(self.lancer(gh), [{
            "state": "success", "context": CHECK_NAME, "description": "Aucun nom interdit trouvé",
            "target_url": "https://exemple.test/run"}])
        self.assertEqual(gh.posted[0][0], "repos/org/depot/statuses/aaa")
        self.assertIn("head=org%3Aclaude%2Fx%26y", gh.read[0])

    def test_nom_interdit_refuse_sans_etre_repete(self):
        gh = GitHub([pull()], files={1: [changed("Comme ProduitInterdit fait")]})
        self.assertEqual([s["state"] for s in self.lancer(gh)], ["failure"])
        self.assertIn("README.md:1", self.resume)
        self.assertNotIn("produitinterdit", (self.sortie + self.resume + str(gh.posted)).lower())

    def test_secret_absent_rien_n_est_publie(self):
        gh = GitHub([pull()])
        self.assertEqual(self.lancer(gh, denylist=""), [])
        self.assertIn("::warning::", self.sortie)

    def test_diff_tronque_signale(self):
        gros = changed(path="gros.txt")
        del gros["patch"]
        (posted,) = self.lancer(GitHub([pull()], files={1: [gros]}))
        self.assertEqual(posted["state"], "success")  # même verdict que denylist-check.yml
        self.assertIn("avertissements", posted["description"])
        self.assertIn("gros.txt", self.sortie)

    def test_nom_de_fichier_ne_peut_pas_ecrire_de_commande(self):
        gh = GitHub([pull()], files={1: [changed("ProduitInterdit", path="a\n::notice::b")]})
        (posted,) = self.lancer(gh)
        self.assertEqual(posted["state"], "failure")
        self.assertFalse([ln for ln in self.sortie.splitlines() if ln.startswith("::notice")])
        self.assertNotIn("notice", str(posted))

    def test_rien_si_la_tete_n_est_pas_du_robot(self):
        for author in ("quelqu-un", None):
            self.assertEqual(self.lancer(GitHub([pull()], author=author)), [])

    def test_rien_si_le_resultat_existe_deja(self):
        self.assertEqual(self.lancer(GitHub([pull()], checks=1)), [])
        self.assertEqual(self.lancer(GitHub([pull()], statuses=[{"context": CHECK_NAME}])), [])
        self.assertEqual(len(self.lancer(GitHub([pull()], statuses=[{"context": "autre"}]))), 1)

    def test_rien_sans_pr_ouverte(self):
        self.assertEqual(self.lancer(GitHub([])), [])

    def test_rien_si_les_pr_changent_pendant_le_controle(self):
        files = {1: [changed()], 2: [changed()]}
        for avant, apres in (([pull()], [pull(sha="bbb")]),          # nouvelle poussée
                             ([pull()], [pull(), pull(2)]),          # PR apparue
                             ([pull(), pull(2)], [pull()]),          # PR fermée
                             ([pull()], [])):
            self.assertEqual(self.lancer(GitHub(avant, apres, files=files)), [])

    def test_rien_si_le_diff_est_celui_d_un_autre_commit(self):
        self.assertEqual(self.lancer(GitHub([pull()], files={1: [changed(sha="bbb")]})), [])
        supprime = changed(sha="bbb", status="removed")
        self.assertEqual(len(self.lancer(GitHub([pull()], files={1: [changed(), supprime]}))), 1)

    def test_une_seule_pr_fautive_suffit(self):
        gh = GitHub([pull(1), pull(2)], files={1: [changed()], 2: [changed("ProduitInterdit")]})
        self.assertEqual([s["state"] for s in self.lancer(gh)], ["failure"])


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
                         {"contents": "read", "pull-requests": "read", "checks": "read",
                          "statuses": "write"})

    def test_code_de_la_pr_jamais_recupere(self):
        checkout = self.load("denylist-robot.yml")["jobs"]["robot"]["steps"][0]
        self.assertEqual(checkout["with"], {"persist-credentials": False})


if __name__ == "__main__":
    unittest.main()
