"""Tests des scripts du fuzzing (S26.2) : cibles d'une PR (REQ-09) et corps de l'avis (REQ-07)."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))

import advisory  # noqa: E402
import targets_for  # noqa: E402


class TargetsFor(unittest.TestCase):
    def test_dxf_reader_runs_dxf_only(self):
        self.assertEqual(targets_for.targets(["crates/plancraft-io/src/dxf.rs"]), ["dxf"])

    def test_mesh_runs_gltf_and_obj(self):
        self.assertEqual(targets_for.targets(["crates/plancraft-io/src/mesh.rs"]), ["gltf", "obj"])

    def test_unrelated_file_runs_nothing(self):
        self.assertEqual(targets_for.targets(["README.md"]), [])

    def test_fuzz_setup_runs_all(self):
        self.assertEqual(targets_for.targets(["fuzz/Cargo.toml"]), targets_for.ALL)

    def test_target_file_runs_its_target(self):
        self.assertEqual(targets_for.targets(["fuzz/fuzz_targets/block.rs"]), ["block"])


class Advisory(unittest.TestCase):
    def test_body_carries_input_and_digest(self):
        b = advisory.body("dxf", b"0\nSECTION", "panicked at dxf.rs", "https://run")
        self.assertIn("dxf", b["summary"])
        self.assertIn("MApTRUNUSU9O", b["description"])
        self.assertIn("panicked at dxf.rs", b["description"])
        self.assertEqual(b["severity"], "medium")

    def test_large_input_is_truncated(self):
        b = advisory.body("obj", b"x" * (advisory.MAX_INPUT + 10), "", "u")
        self.assertIn("tronquée", b["description"])


if __name__ == "__main__":
    unittest.main()
