"""Tests du contrôle des textes traduisibles (S22.1/REQ-06, REQ-07)."""
import contextlib
import io
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import i18n_lint  # noqa: E402


class Repo:
    """Dépôt temporaire : une crate, un catalogue français."""

    def __init__(self, code, ftl="room-default-name = Pièce { $n }\n"):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        src = self.root / "crates/plancraft-x/src"
        src.mkdir(parents=True)
        (src / "lib.rs").write_text(code, encoding="utf-8")
        loc = self.root / "crates/plancraft-i18n/locales/fr"
        loc.mkdir(parents=True)
        (loc / "room.ftl").write_text(ftl, encoding="utf-8")

    def __enter__(self):
        return self.root

    def __exit__(self, *a):
        self.tmp.cleanup()


class HardcodedTest(unittest.TestCase):
    def test_req06_label_en_dur_signale_avec_fichier_et_ligne(self):
        code = 'fn f() {\n    let x = 1;\n    ui.label("Murs");\n}\n'
        with Repo(code) as root:
            self.assertEqual(
                i18n_lint.hardcoded(root), [("crates/plancraft-x/src/lib.rs", 3, "Murs")]
            )

    def test_req06_phrase_ou_accent_signales(self):
        code = 'let a = "Pièce";\nlet b = "two words";\nlet c = "wall_id";\n'
        with Repo(code) as root:
            texts = [t for _, _, t in i18n_lint.hardcoded(root)]
            self.assertEqual(texts, ["Pièce", "two words"])

    def test_req06_ignore_tests_paniques_commentaires_balisage(self):
        code = (
            '// un commentaire en français\n'
            'let x = v.expect("valeur présente");\n'
            'assert_eq!(a, "deux mots");\n'
            'let s = "<sheet name=\\"Feuille un\\"/>";\n'
            'let k = translate(lang, "room-default-name", &m); // clé\n'
            '#[cfg(test)]\n'
            'mod tests { const T: &str = "Murs porteurs"; }\n'
        )
        with Repo(code) as root:
            self.assertEqual(i18n_lint.hardcoded(root), [])

    def test_req06_exceptions_et_dette_connue(self):
        found = ("crates/plancraft-x/src/lib.rs", 3, "Murs")
        self.assertTrue(i18n_lint.allowed(found, [{("crates/plancraft-x/src/lib.rs", None)}]))
        self.assertTrue(i18n_lint.allowed(found, [{("crates/plancraft-x/src/lib.rs", "Murs")}]))
        self.assertFalse(i18n_lint.allowed(found, [{("crates/plancraft-x/src/lib.rs", "Sols")}]))


class OrphanTest(unittest.TestCase):
    def test_req07_cle_inutilisee_signalee(self):
        ftl = (
            "room-default-name = Pièce { $n }\n"
            "room-old-label = Ancien libellé\n"
            "room-kind-bedroom = Chambre\n"
            "room-count =\n    { $count ->\n        [one] une\n       *[other] plusieurs\n    }\n"
        )
        code = (
            'fn f() { t("room-default-name"); t(&format!("room-kind-{}", k)); }\n'
            'fn g() { t("room-count"); }\n'
        )
        with Repo(code, ftl) as root:
            self.assertEqual(
                [k for k, _, _ in i18n_lint.orphans(root)], ["room-old-label"]
            )

    def test_req07_cles_derivees_des_codes_d_erreur(self):
        ftl = "error-wall-not-found = Mur absent.\nerror-gone = Plus là.\n"
        code = 'fn f() { CommandError::new("wall_not_found"); }\n'
        with Repo(code, ftl) as root:
            self.assertEqual([k for k, _, _ in i18n_lint.orphans(root)], ["error-gone"])


class RepoTest(unittest.TestCase):
    def test_depot_sans_nouvelle_chaine_en_dur(self):
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(i18n_lint.main([]), 0)


if __name__ == "__main__":
    unittest.main()
