#!/usr/bin/env python3
"""Cibles de fuzzing touchées par une PR (S26.2/REQ-09).

Usage : targets_for.py <fichier modifié>… ; écrit `targets=[...]` (JSON) pour GITHUB_OUTPUT.
"""
import json
import sys

ALL = ["archive", "project_json", "dxf", "gltf", "obj", "underlay", "block"]
BY_FILE = {
    "crates/plancraft-io/src/dxf.rs": ["dxf"],
    "crates/plancraft-io/src/mesh.rs": ["gltf", "obj"],
    "crates/plancraft-io/src/underlay.rs": ["underlay"],
    "crates/plancraft-model/src/archive.rs": ["archive", "block"],
    "crates/plancraft-model/src/format.rs": ["project_json", "archive"],
    "crates/plancraft-commands/src/block.rs": ["block"],
}


def targets(files):
    out = set()
    for f in files:
        if f in BY_FILE:
            out.update(BY_FILE[f])
        elif f.startswith("crates/plancraft-model/src/migrations/"):
            out.update(["project_json", "archive"])
        elif f.startswith("fuzz/fuzz_targets/") and f.endswith(".rs"):
            name = f.rsplit("/", 1)[1][:-3]
            if name in ALL:
                out.add(name)
        elif f in ("fuzz/Cargo.toml", "fuzz/seed.sh", ".github/workflows/fuzz.yml"):
            out.update(ALL)
    return [t for t in ALL if t in out]


if __name__ == "__main__":
    print("targets=" + json.dumps(targets(sys.argv[1:])))
