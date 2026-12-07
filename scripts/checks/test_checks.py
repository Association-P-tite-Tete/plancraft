"""Tests des contrôles automatiques. Lancer : python3 -m unittest discover -s scripts/checks -p "test_*.py" """
import pathlib
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

from backlog_lint import lint  # noqa: E402
from backlog_sync import compare  # noqa: E402
from common import backlog_index, load_config, title_id  # noqa: E402
from issue_check import evaluate, stale  # noqa: E402
from denylist_check import added_lines, diff_from_api, diff_from_tree, run as denylist_run  # noqa: E402
from pr_check import closing_refs, run  # noqa: E402
from story_ready import readiness_problems  # noqa: E402

CFG_REAL = load_config()
# Tests unitaires des règles de PR : contrôle « story prête » en mode sections (indépendant du gabarit)
CFG = {**CFG_REAL, "story_ready": {**CFG_REAL["story_ready"], "checker": "sections"}}
REPO = pathlib.Path(__file__).resolve().parents[2]
BACKLOG = {"epics": [{"id": "E03", "titre": "Murs", "but": "b", "stories": [
    {"id": "S03.1", "titre": "Tracer des murs", "priorite": "mvp", "mode": "tous", "ca": ["a"]},
    {"id": "S03.10", "titre": "Murs rampants", "priorite": "v1", "mode": "avance", "ca": ["a"]},
]}]}
IDX = backlog_index(BACKLOG)
READY_MD = "# S03.1 — Tracer\n\n### Critères d'acceptation\n- [ ] Raccords en L\n"
GOOD_BODY = ("Closes #12\n\n## Sources publiques\n- DTU 20.1\n\n## Vérifications\n"
             "- [x] **Clean-room** : aucun code…\n")


def issue(n, title, labels=("story", "mvp", "ready"), state="open"):
    return {"number": n, "title": title, "state": state, "labels": [{"name": x} for x in labels]}


class StoryRoot:
    """Dépôt temporaire avec docs/stories/S03.1.md."""

    def __enter__(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = pathlib.Path(self.tmp.name)
        (root / "docs/stories").mkdir(parents=True)
        (root / "docs/stories/S03.1.md").write_text(READY_MD, encoding="utf-8")
        return root

    def __exit__(self, *a):
        self.tmp.cleanup()


def pr_report(ref="story/S03.1-murs", title="S03.1 Tracer des murs", body=GOOD_BODY, diff=(),
              issues=None, denylist=(), merged=False):
    issues = issues if issues is not None else {12: issue(12, "S03.1 Tracer des murs")}
    with StoryRoot() as root:
        return run({"head_ref": ref, "title": title, "body": body, "merged": merged}, list(diff), CFG, BACKLOG,
                   issues.get, list(denylist), root)


def rules(rep):
    return [r for r, _ in rep.errors]


class TitleId(unittest.TestCase):
    def test_ids(self):
        self.assertEqual(title_id("S03.10 Murs rampants"), "S03.10")
        self.assertEqual(title_id("[S03.1] Tracer"), "S03.1")
        self.assertEqual(title_id("E03 Murs"), "E03")
        self.assertIsNone(title_id("Bug : crash"))


class PullRequest(unittest.TestCase):
    def test_conforme(self):
        rep = pr_report()
        self.assertEqual(rep.errors, [])

    def test_branche_invalide(self):
        self.assertIn("Branche", rules(pr_report(ref="feature/murs")))

    def test_branche_hors_story_ne_ferme_pas_une_story(self):
        rep = pr_report(ref="claude/backlog")
        self.assertIn("Branche", rules(rep))
        rep = pr_report(ref="claude/backlog", body=GOOD_BODY.replace("Closes #12", ""))
        self.assertEqual(rep.errors, [])

    def test_story_inconnue(self):
        self.assertIn("Branche", rules(pr_report(ref="story/S99.1-x")))

    def test_titre(self):
        self.assertIn("Titre", rules(pr_report(title="Tracer des murs")))

    def test_mot_cle_francais_refuse(self):
        rep = pr_report(body=GOOD_BODY.replace("Closes", "Ferme"))
        self.assertIn("Ticket", rules(rep))

    def test_ticket_autre_story(self):
        rep = pr_report(issues={12: issue(12, "S03.2 Cloisons")})
        self.assertIn("Ticket", rules(rep))

    def test_ticket_deja_ferme(self):
        closed = {12: issue(12, "S03.1 Tracer des murs", state="closed")}
        self.assertIn("Ticket", rules(pr_report(issues=closed)))
        # Contrôle relancé pendant la fusion : le ticket a été fermé par cette PR.
        self.assertEqual(pr_report(issues=closed, merged=True).errors, [])

    def test_story_pas_ready(self):
        rep = pr_report(issues={12: issue(12, "S03.1 Tracer des murs", labels=("story",))})
        self.assertIn("Story prête", rules(rep))

    def test_case_clean_room(self):
        rep = pr_report(body=GOOD_BODY.replace("[x]", "[ ]"))
        self.assertIn("Clean-room", rules(rep))

    def test_sources_vides(self):
        rep = pr_report(body=GOOD_BODY.replace("- DTU 20.1", "<!-- à remplir -->"))
        self.assertIn("Sources", rules(rep))

    def test_decompilation_et_binaire(self):
        diff = [{"path": "crates/x/src/a.rs", "status": "A", "binary": False, "added": ["// Decompiled with outil"]},
                {"path": "lib/x.dll", "status": "A", "binary": True, "added": []}]
        self.assertEqual(rules(pr_report(diff=diff)).count("Clean-room"), 2)

    def test_denylist(self):
        diff = [{"path": "README.md", "status": "M", "binary": False, "added": ["Comme ProduitInterdit fait"]}]
        rep = pr_report(diff=diff, denylist=["produitinterdit"])
        self.assertIn("Clean-room", rules(rep))
        self.assertNotIn("produitinterdit", rep.markdown().lower())

    def test_denylist_job_separe(self):
        files = [{"filename": "README.md", "status": "modified", "changes": 2,
                  "patch": "@@ -1 +1 @@\n-avant\n+Comme ProduitInterdit fait"},
                 {"filename": "docs/research/x.md", "status": "added", "changes": 1,
                  "patch": "@@ -0,0 +1 @@\n+ProduitInterdit"},
                 {"filename": "gros.txt", "status": "added", "changes": 9000}]
        rep = denylist_run(diff_from_api(files), CFG, ["produitinterdit"])
        self.assertEqual(rules(rep), ["Clean-room"])
        self.assertNotIn("produitinterdit", rep.markdown().lower())
        self.assertEqual(len(rep.warnings), 1)  # gros.txt non contrôlé

    def test_denylist_ligne_indiquee(self):
        files = [{"filename": "src/a.rs", "status": "modified", "changes": 3,
                  "patch": "@@ -10,3 +10,4 @@\n contexte\n-avant\n+propre\n+// comme ProduitInterdit\n fin"}]
        rep = denylist_run(diff_from_api(files), CFG, ["produitinterdit"])
        self.assertEqual(len(rep.errors), 1)
        self.assertIn("src/a.rs:12", rep.errors[0][1])
        self.assertNotIn("produitinterdit", rep.markdown().lower())

    def test_added_lines_plusieurs_blocs(self):
        patch = "@@ -1,2 +1,2 @@\n-a\n+b\n c\n@@ -20 +20,2 @@\n x\n+y"
        self.assertEqual(added_lines(patch), (["b", "y"], [1, 21]))

    def test_denylist_depot_entier(self):
        with tempfile.TemporaryDirectory() as d:
            import subprocess
            subprocess.run(["git", "init", "-q", d], check=True)
            pathlib.Path(d, "a.md").write_text("ligne\nvoir ProduitInterdit ici\n", encoding="utf-8")
            pathlib.Path(d, "b.bin").write_bytes(b"\0ProduitInterdit")
            pathlib.Path(d, "docs/research").mkdir(parents=True)
            pathlib.Path(d, "docs/research/etude.md").write_text("ProduitInterdit", encoding="utf-8")
            subprocess.run(["git", "-C", d, "add", "."], check=True)
            rep = denylist_run(diff_from_tree(d), CFG, ["produitinterdit"])
        self.assertEqual([m for _, m in rep.errors],
                         ["a.md:2 : nom de produit interdit (liste CLEANROOM_DENYLIST)"])

    def test_pr_check_sans_liste_ne_controle_pas_les_noms(self):
        diff = [{"path": "README.md", "status": "M", "binary": False, "added": ["ProduitInterdit"]}]
        with StoryRoot() as root:
            rep = run({"head_ref": "story/S03.1-murs", "title": "S03.1 Tracer des murs", "body": GOOD_BODY},
                      diff, CFG, BACKLOG, {12: issue(12, "S03.1 Tracer des murs")}.get, None, root)
        self.assertNotIn("Clean-room", rules(rep))
        self.assertFalse(any(r == "Clean-room" for r, _ in rep.warnings))

    def test_mcp_interdit(self):
        diff = [{"path": "crates/cli/src/mcp.rs", "status": "M", "binary": False,
                 "added": ['match m { "initialize" => {} }', 'h.insert("Mcp-Session-Id", id);',
                           'const V: &str = "2025-06-18";']}]
        self.assertEqual(rules(pr_report(diff=diff)).count("MCP 2026-07-28"), 3)

    def test_mcp_dans_la_doc_autorise(self):
        diff = [{"path": "docs/architecture.md", "status": "M", "binary": False, "added": ['jamais "initialize"']}]
        self.assertEqual(pr_report(diff=diff).errors, [])

    def test_catalogue_commandes(self):
        diff = [{"path": "crates/plancraft-commands/src/lib.rs", "status": "M", "binary": False, "added": []}]
        self.assertIn("Catalogue des commandes", rules(pr_report(diff=diff)))
        diff.append({"path": "docs/commands.md", "status": "M", "binary": False, "added": []})
        self.assertEqual(pr_report(diff=diff).errors, [])

    def test_closing_refs(self):
        self.assertEqual(closing_refs("Closes #3, fixes #4 et Ferme #5", CFG), [3, 4])


class StoryReady(unittest.TestCase):
    def test_prete(self):
        self.assertEqual(readiness_problems(READY_MD, CFG), [])

    def test_section_absente_ou_vide(self):
        self.assertTrue(readiness_problems("# S\n\nrien", CFG))
        self.assertTrue(readiness_problems("# S\n### Critères d'acceptation\n\n### Autre\nx", CFG))

    def test_placeholder(self):
        self.assertTrue(readiness_problems(READY_MD + "\nTODO préciser", CFG))

    def test_sections_configurables(self):
        cfg = {**CFG, "story_ready": {**CFG["story_ready"], "required_sections": ["Critères d'acceptation",
                                                                                   "Notes techniques"]}}
        self.assertIn("section « Notes techniques » absente", readiness_problems(READY_MD, cfg))


class StoryReadyBacklog(unittest.TestCase):
    """Mode « backlog » : la story doit être prête au sens de scripts/backlog.py (gabarit BMAD)."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        shutil.copytree(REPO / "docs", self.root / "docs")
        (self.root / "scripts").mkdir()
        shutil.copy(REPO / "scripts/backlog.py", self.root / "scripts/backlog.py")

    def tearDown(self):
        self.tmp.cleanup()

    def check(self, sid):
        from story_ready import check_story_file
        return check_story_file(sid, CFG_REAL, self.root)

    def test_config_reelle_en_mode_backlog(self):
        self.assertEqual(CFG_REAL["story_ready"]["checker"], "backlog")

    def test_ebauche_refusee(self):
        (self.root / "docs/stories/S03.1.md").write_text(READY_MD, encoding="utf-8")
        self.assertIn("ébauche", self.check("S03.1")[0])

    def test_a_affiner_refusee(self):
        p = self.root / "docs/stories/S03.1.md"
        p.write_text(p.read_text(encoding="utf-8").replace("refined: true", "refined: false"), encoding="utf-8")
        self.assertTrue(any("à affiner" in x for x in self.check("S03.1")))

    def test_affinee_et_conforme_acceptee(self):
        p = self.root / "docs/stories/S03.1.md"
        p.write_text(p.read_text(encoding="utf-8").replace("refined: false", "refined: true"), encoding="utf-8")
        self.assertEqual(self.check("S03.1"), [])

    def test_inconnu_refuse(self):
        p = self.root / "docs/stories/S03.1.md"
        text = p.read_text(encoding="utf-8").replace("refined: false", "refined: true")
        p.write_text(text.replace("## Notes\n", "## Notes\n\n- Inconnu : épaisseur minimale\n"), encoding="utf-8")
        self.assertTrue(self.check("S03.1"))


class Backlog(unittest.TestCase):
    def test_lint_ok(self):
        self.assertEqual(lint(BACKLOG, CFG), [])

    def test_lint_erreurs(self):
        b = {"epics": [{"id": "E03", "titre": "t", "but": "b", "stories": [
            {"id": "S04.1", "titre": "x", "priorite": "mvp", "mode": "tous", "ca": ["a"]},
            {"id": "S04.1", "titre": "", "priorite": "p0", "mode": "expert", "ca": []}]}]}
        self.assertEqual(len(lint(b, CFG)), 7)

    def test_backlog_reel_valide(self):
        from common import load_backlog
        self.assertEqual(lint(load_backlog(CFG), CFG), [])

    def test_compare(self):
        issues = [issue(1, "E03 Murs", labels=("epic",)),
                  issue(2, "S03.1 Tracer des murs", labels=("story", "v1")),
                  issue(3, "S03.1 Tracer des murs"),
                  issue(4, "S07.9 Inconnue")]
        d = compare(IDX, issues, CFG, lambda sid: [])
        self.assertEqual(d["Sans ticket"], ["S03.10 Murs rampants"])
        self.assertEqual(len(d["Doublons"]), 1)
        self.assertEqual(len(d["Tickets orphelins"]), 1)
        self.assertIn("#2", d["Étiquettes divergentes"][0])


class Issues(unittest.TestCase):
    def test_bug_ignore(self):
        self.assertEqual(evaluate(issue(5, "Crash au démarrage", labels=("bug",)), "opened", None, CFG, IDX, [],
                                  lambda s: []), ([], set(), set()))

    def test_story_inconnue(self):
        probs, add, _ = evaluate(issue(5, "S09.9 X", labels=("story",)), "opened", None, CFG, IDX, [], lambda s: [])
        self.assertTrue(probs)
        self.assertIn("needs-triage", add)

    def test_doublon(self):
        probs, add, _ = evaluate(issue(5, "S03.1 Tracer des murs"), "opened", None, CFG, IDX,
                                 [issue(2, "S03.1 Tracer des murs")], lambda s: [])
        self.assertIn("duplicate", add)

    def test_ready_retire(self):
        probs, _, remove = evaluate(issue(5, "S03.1 Tracer des murs"), "labeled", "ready", CFG, IDX, [],
                                    lambda s: ["section absente"])
        self.assertIn("ready", remove)

    def test_conforme_retire_needs_triage(self):
        probs, add, remove = evaluate(issue(5, "S03.1 Tracer des murs", labels=("story", "mvp", "needs-triage")),
                                      "edited", None, CFG, IDX, [], lambda s: [])
        self.assertEqual(probs, [])
        self.assertEqual(remove, {"needs-triage"})

    def test_stale_seulement_ouverts_needs_triage(self):
        tickets = [issue(1, "S03.1 Tracer des murs", labels=("story", "needs-triage")),
                   issue(2, "S03.10 Murs rampants", labels=("story",)),
                   issue(3, "S03.1 Tracer des murs", labels=("needs-triage",), state="closed"),
                   issue(4, "Crash au démarrage", labels=("bug", "needs-triage"))]
        self.assertEqual([i["number"] for i in stale(tickets)], [1])


if __name__ == "__main__":
    unittest.main()
