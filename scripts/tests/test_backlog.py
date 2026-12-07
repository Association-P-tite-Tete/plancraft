"""Tests de scripts/backlog.py (S00.4). Lancer : python3 -m unittest discover -s scripts/tests -p "test_*.py"

Le backlog, le dossier des stories et l'API GitHub sont remplacés par des doublures :
aucun test n'écrit dans le dépôt ni n'appelle GitHub.
"""
import contextlib
import io
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
import backlog  # noqa: E402

BACKLOG = {"epics": [{"id": "E90", "titre": "Épique d'essai", "but": "Tester le script.", "stories": [
    {"id": "S90.1", "titre": "Première", "priorite": "mvp", "mode": "tous", "ca": ["Critère A", "Critère B"]},
    {"id": "S90.2", "titre": "Seconde", "priorite": "v1", "mode": "avance", "ca": ["Critère C"]},
]}]}

REFINED = """---
id: S90.1
type: story
title: "Première"
parent: E90
priority: mvp
mode: tous
ticket: 2
risk: low
after: []
invariants: [INV-1]
commands: []
context: []
refined: true
arch_validated: true
hitl: false
---

# S90.1 — Première

## Récit

Texte.

## Critères d'acceptation

- **REQ-01 — Essai :** Le script doit faire une chose.

## Invariants et limites

- INV-1.

## Contrat des commandes

- Sans objet.

## Vérification

| Cas | Entrée | Résultat | Méthode |
| --- | --- | --- | --- |
| REQ-01 | a | b | test |

Vérifier : lancer le script.

## Règles et normes

- Sans objet.

## Interface

- Sans objet.

## Guide d'implémentation

- Rien.

## Références

- aucune

## Notes

- Risque : low.
"""


class FakeGitHub:
    """Doublure de backlog.gh : tickets et étiquettes en mémoire, appels enregistrés."""

    def __init__(self, issues=(), labels=()):
        self.issues = list(issues)
        self.labels = list(labels)
        self.calls = []

    def __call__(self, *args, data=None):
        method = args[args.index("-X") + 1] if "-X" in args else ("POST" if data is not None else "GET")
        path = next(a for a in args if a.startswith("repos/"))
        self.calls.append((method, path, data))
        if method == "GET" and "/issues?" in path:
            page = int(path.rsplit("page=", 1)[1])
            return self.issues if page == 1 else []
        if method == "GET" and "/labels" in path:
            return [{"name": n} for n in self.labels]
        if method == "POST" and path.endswith("/issues"):
            return {"number": 100 + len(self.calls)}
        return {}

    def writes(self):
        return [c for c in self.calls if c[0] != "GET"]


def issue(n, title, body="", labels=(), state="open"):
    return {"number": n, "title": title, "body": body, "state": state, "labels": [{"name": x} for x in labels]}


class Sandbox(unittest.TestCase):
    """Chaque test travaille dans un dossier temporaire avec un backlog d'essai."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = pathlib.Path(self.tmp.name)
        (root / "docs/stories").mkdir(parents=True)
        (root / "docs/invariants.md").write_text("- **INV-1 — Essai**\n", encoding="utf-8")
        self.root = root
        self.saved = (backlog.ROOT, backlog.STORIES, backlog.B, backlog.gh)
        backlog.ROOT, backlog.STORIES, backlog.B = root, root / "docs/stories", BACKLOG
        self.gh = None

    def tearDown(self):
        backlog.ROOT, backlog.STORIES, backlog.B, backlog.gh = self.saved
        self.tmp.cleanup()

    def use_github(self, fake):
        self.gh = fake
        backlog.gh = fake
        return fake

    def run_quiet(self, fn, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            try:
                fn(*args)
                code = 0
            except SystemExit as e:
                code = e.code
        return code, out.getvalue()


class Docs(Sandbox):
    def test_req01_req02_pages_generees_depuis_le_backlog(self):
        self.run_quiet(backlog.docs)
        self.assertEqual(sorted(p.name for p in (self.root / "docs/stories").iterdir()), ["S90.1.md", "S90.2.md"])
        epic = (self.root / "docs/epics/E90.md").read_text(encoding="utf-8")
        self.assertIn("S90.1", epic)
        self.assertIn("S90.2", epic)
        self.assertIn("E90", (self.root / "docs/epics/README.md").read_text(encoding="utf-8"))
        self.assertIn("- [ ] Critère A", (self.root / "docs/stories/S90.1.md").read_text(encoding="utf-8"))

    def test_req03_story_affinee_inchangee(self):
        p = self.root / "docs/stories/S90.1.md"
        p.write_bytes(REFINED.encode("utf-8"))
        self.run_quiet(backlog.docs)
        self.assertEqual(p.read_bytes(), REFINED.encode("utf-8"))


class Check(Sandbox):
    def test_story_conforme(self):
        (self.root / "docs/stories/S90.1.md").write_text(REFINED, encoding="utf-8")
        code, out = self.run_quiet(backlog.check, [])
        self.assertEqual(code, 0, out)

    def test_req09_section_manquante(self):
        text = REFINED.replace("## Vérification", "## Autre chose")
        (self.root / "docs/stories/S90.1.md").write_text(text, encoding="utf-8")
        code, out = self.run_quiet(backlog.check, [])
        self.assertEqual(code, 1)
        self.assertIn("section manquante : ## Vérification", out)

    def test_inconnu_empeche_pret(self):
        p = self.root / "docs/stories/S90.1.md"
        p.write_text(REFINED.replace("- Risque : low.", "- Inconnu : à trancher."), encoding="utf-8")
        self.assertEqual(backlog.state("S90.1"), "à affiner")
        p.write_text(REFINED, encoding="utf-8")
        self.assertEqual(backlog.state("S90.1"), "prête")


class Github(Sandbox):
    def test_req04_creation_etiquettes_epique_stories(self):
        fake = self.use_github(FakeGitHub())
        self.run_quiet(backlog.github, False)
        created = [(p, d.get("title") or d.get("name")) for m, p, d in fake.writes()]
        self.assertIn(("repos/Association-P-tite-Tete/plancraft/labels", "ready"), created)
        titles = [t for p, t in created if p.endswith("/issues")]
        self.assertEqual(titles, ["E90 Épique d'essai", "S90.1 Première", "S90.2 Seconde"])
        s2 = next(d for m, p, d in fake.writes() if d.get("title") == "S90.2 Seconde")
        self.assertEqual(s2["labels"], ["story", "v1", "mode-avance"])

    def test_req05_ticket_existant_non_recree(self):
        fake = self.use_github(FakeGitHub(issues=[issue(1, "E90 Épique d'essai"), issue(2, "S90.1 Première")],
                                          labels=backlog.LABELS))
        self.run_quiet(backlog.github, False)
        titles = [d["title"] for m, p, d in fake.writes() if p.endswith("/issues")]
        self.assertEqual(titles, ["S90.2 Seconde"])

    def test_req06_essai_a_blanc_sans_ecriture(self):
        fake = self.use_github(FakeGitHub())
        _, out = self.run_quiet(backlog.github, True)
        self.assertEqual(fake.writes(), [])
        self.assertIn("S90.1", out)
        fake = self.use_github(FakeGitHub(issues=[issue(2, "S90.1 Ancien titre")]))
        _, out = self.run_quiet(backlog.update, True)
        self.assertEqual(fake.writes(), [])
        self.assertIn("S90.1", out)

    def test_req07_pose_ready(self):
        (self.root / "docs/stories/S90.1.md").write_text(REFINED, encoding="utf-8")
        fake = self.use_github(FakeGitHub(issues=[issue(2, "S90.1 Première", labels=["story"])]))
        self.run_quiet(backlog.sync_ready, False)
        self.assertEqual(fake.writes(), [("POST", "repos/Association-P-tite-Tete/plancraft/issues/2/labels",
                                          {"labels": ["ready"]})])

    def test_req08_retire_ready(self):
        fake = self.use_github(FakeGitHub(issues=[issue(3, "S90.2 Seconde", labels=["story", "ready"])]))
        self.run_quiet(backlog.sync_ready, False)
        self.assertEqual(fake.writes(), [("DELETE", "repos/Association-P-tite-Tete/plancraft/issues/3/labels/ready",
                                          None)])

    def test_req10_titre_et_criteres_mis_a_jour(self):
        e = BACKLOG["epics"][0]
        old = backlog.story_body(e, {**e["stories"][0], "ca": ["Critère A"]}, "#1").replace(
            "- [ ] Critère A", "- [x] Critère A") + "\n\n---\n_pied ajouté_"
        fake = self.use_github(FakeGitHub(issues=[issue(1, "E90 Épique d'essai"),
                                                  issue(2, "S90.1 Ancien titre", body=old)]))
        self.run_quiet(backlog.update, False)
        [(method, path, data)] = fake.writes()
        self.assertEqual((method, path), ("PATCH", "repos/Association-P-tite-Tete/plancraft/issues/2"))
        self.assertEqual(data["title"], "S90.1 Première")
        self.assertIn("- [x] Critère A", data["body"])  # case cochée sur GitHub conservée
        self.assertIn("- [ ] Critère B", data["body"])  # nouveau critère
        self.assertTrue(data["body"].endswith("---\n_pied ajouté_"))

    def test_req10_rien_a_faire_si_identique(self):
        e = BACKLOG["epics"][0]
        body = backlog.story_body(e, e["stories"][1], "#1").replace("- [ ] Critère C", "- [x] Critère C")
        fake = self.use_github(FakeGitHub(issues=[issue(1, "E90 Épique d'essai"),
                                                  issue(3, "S90.2 Seconde", body=body.replace("\n", "\r\n"))]))
        self.run_quiet(backlog.update, False)
        self.assertEqual(fake.writes(), [])

    def test_req10_ticket_ferme_ignore(self):
        fake = self.use_github(FakeGitHub(issues=[issue(2, "S90.1 Ancien", state="closed")]))
        self.run_quiet(backlog.update, False)
        self.assertEqual(fake.writes(), [])


if __name__ == "__main__":
    unittest.main()
