"""Outils partagés des contrôles automatiques (PR, tickets, backlog)."""
import json
import os
import pathlib
import re
import subprocess

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[2]
CONFIG_PATH = ROOT / ".github/plancraft-checks.yml"


def load_config(path=CONFIG_PATH):
    return yaml.safe_load(pathlib.Path(path).read_text(encoding="utf-8"))


def load_backlog(cfg, root=ROOT):
    return yaml.safe_load((pathlib.Path(root) / cfg["backlog"]["file"]).read_text(encoding="utf-8"))


def backlog_index(backlog):
    """Renvoie {id: (épique, story ou None)} pour toutes les épiques et stories."""
    idx = {}
    for e in backlog.get("epics", []):
        idx[e["id"]] = (e, None)
        for s in e.get("stories", []):
            idx[s["id"]] = (e, s)
    return idx


def title_id(title):
    """Id en tête d'un titre de ticket ou de PR (« S03.1 Tracer… » → « S03.1 »)."""
    m = re.match(r"\s*\[?([SE]\d{2}(?:\.\d+)?)\]?\b", title or "")
    return m.group(1) if m else None


class Report:
    """Accumule erreurs et avertissements, puis les publie (annotations + résumé Markdown)."""

    def __init__(self, title):
        self.title = title
        self.errors = []
        self.warnings = []
        self.passed = []

    def error(self, rule, msg):
        self.errors.append((rule, msg))

    def warn(self, rule, msg):
        self.warnings.append((rule, msg))

    def ok(self, rule, msg=""):
        self.passed.append((rule, msg))

    @property
    def failed(self):
        return bool(self.errors)

    def markdown(self):
        lines = [f"### {self.title}", ""]
        if not (self.errors or self.warnings):
            lines.append("Tous les contrôles sont passés.")
        for rule, msg in self.errors:
            lines.append(f"- :x: **{rule}** : {msg}")
        for rule, msg in self.warnings:
            lines.append(f"- :warning: **{rule}** : {msg}")
        for rule, msg in self.passed:
            lines.append(f"- :white_check_mark: {rule}" + (f" : {msg}" if msg else ""))
        return "\n".join(lines) + "\n"

    def publish(self):
        for rule, msg in self.errors:
            print(f"::error title={rule}::{_esc(msg)}")
        for rule, msg in self.warnings:
            print(f"::warning title={rule}::{_esc(msg)}")
        md = self.markdown()
        summary = os.environ.get("GITHUB_STEP_SUMMARY")
        if summary:
            with open(summary, "a", encoding="utf-8") as f:
                f.write(md)
        else:
            print(md)
        return 1 if self.failed else 0


def _esc(s):
    return s.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def gh_api(path, method="GET", data=None):
    """Appel REST via `gh api` (GH_TOKEN fourni par le workflow)."""
    cmd = ["gh", "api", "-X", method, path]
    if data is not None:
        cmd += ["--input", "-"]
    r = subprocess.run(cmd, input=json.dumps(data) if data is not None else None,
                       capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(f"gh api {method} {path} : {r.stderr.strip()}")
    return json.loads(r.stdout) if r.stdout.strip() else None


def gh_paginate(path):
    sep = "&" if "?" in path else "?"
    page, out = 1, []
    while True:
        items = gh_api(f"{path}{sep}per_page=100&page={page}")
        if not items:
            return out
        out += items
        if len(items) < 100:
            return out
        page += 1
