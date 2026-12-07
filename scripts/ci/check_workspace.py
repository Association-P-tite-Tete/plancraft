#!/usr/bin/env python3
"""S00.1/REQ-01 : tous les membres du workspace Cargo sont sous crates/ ou apps/.

Usage : cargo metadata --no-deps --format-version 1 | python3 scripts/ci/check_workspace.py
"""
import json
import os
import sys

ALLOWED = ("crates", "apps")


def offenders(metadata: dict) -> list[str]:
    root = os.path.normpath(metadata["workspace_root"])
    members = set(metadata["workspace_members"])
    bad = []
    for pkg in metadata["packages"]:
        if pkg["id"] not in members:
            continue
        rel = os.path.relpath(os.path.dirname(pkg["manifest_path"]), root)
        top = rel.replace("\\", "/").split("/")[0]
        if top not in ALLOWED:
            bad.append(f"{pkg['name']} ({rel})")
    return bad


def main() -> int:
    bad = offenders(json.load(sys.stdin))
    if bad:
        print("Membres du workspace hors de crates/ ou apps/ :", ", ".join(bad), file=sys.stderr)
        return 1
    print("Workspace : tous les membres sont sous crates/ ou apps/.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
