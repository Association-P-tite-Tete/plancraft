#!/usr/bin/env python3
"""Outils de publication d'une version (S25.7), appelés par .github/workflows/release.yml.

Sous-commandes :
  check-version <étiquette>        REQ-13 : l'étiquette vX.Y.Z[-pré] doit égaler la version du
                                   workspace, de l'application de bureau, de tauri.conf.json et
                                   des deux package.json ; sinon code 1, avant toute construction.
  notes --tag T [--prs F] [--unsigned-dir D] [--out F]
                                   REQ-11 : notes de version depuis les PR fusionnées depuis
                                   l'étiquette précédente, groupées par épique d'après le préfixe
                                   du titre (« S24.1 … » → E24) ; REQ-09 : liste des installateurs
                                   non signés. Sans --prs, les PR sont lues par l'API GitHub (gh).
  merge-sbom <sortie> <entrée>...  REQ-10 : un SBOM CycloneDX unique de l'application de bureau
                                   (composants Rust et npm), sans doublons.
  check-sbom <fichier>             REQ-10 : le SBOM contient des composants cargo et npm.
  latest-json --tag T --dir D --base-url U --out F [--pubkey K]
                                   S25.8/REQ-08 : manifeste de mise à jour `latest.json` (format
                                   de l'extension de mise à jour de Tauri) depuis les paquets et
                                   leurs signatures `.sig` du dossier D ; avec --pubkey, chaque
                                   signature est vérifiée par `minisign`.

Aucune dépendance hors bibliothèque standard.
"""
from __future__ import annotations

import argparse
import json
import pathlib
import re
import subprocess
import sys
import uuid

ROOT = pathlib.Path(__file__).resolve().parents[1]

# Fichiers qui portent la version publiée : (chemin, lecteur).
TAG_RE = re.compile(r"^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.]+)?)$")


def _toml_version(text: str, section: str) -> str | None:
    """Version de la section `[section]` d'un Cargo.toml (lecture simple, sans dépendance)."""
    current = None
    for line in text.splitlines():
        s = line.strip()
        if s.startswith("["):
            current = s.strip("[]").strip()
            continue
        if current == section:
            m = re.match(r'version\s*=\s*"([^"]+)"', s)
            if m:
                return m.group(1)
    return None


def versions(root: pathlib.Path = ROOT) -> dict[str, str | None]:
    """Version déclarée par chaque fichier de version."""
    read = lambda p: (root / p).read_text(encoding="utf-8")  # noqa: E731
    out = {
        "Cargo.toml": _toml_version(read("Cargo.toml"), "workspace.package"),
        "apps/desktop/Cargo.toml": _toml_version(read("apps/desktop/Cargo.toml"), "package"),
        "apps/desktop/tauri.conf.json": json.loads(read("apps/desktop/tauri.conf.json")).get("version"),
    }
    for p in ("apps/desktop/ui/package.json", "apps/web/package.json"):
        if (root / p).exists():
            out[p] = json.loads(read(p)).get("version")
    return out


def check_version(tag: str, root: pathlib.Path = ROOT) -> list[str]:
    """Écarts entre l'étiquette et les fichiers ; liste vide si tout concorde."""
    m = TAG_RE.match(tag)
    if not m:
        return [f"étiquette « {tag} » : forme attendue vX.Y.Z ou vX.Y.Z-pré"]
    want = m.group(1)
    return [
        f"{path} : version {got or 'absente'}, étiquette {want}"
        for path, got in versions(root).items()
        if got != want
    ]


# --- Notes de version -------------------------------------------------------------------------

STORY_RE = re.compile(r"^\s*S(\d{1,2})\.\d+\b")
EPIC_RE = re.compile(r"^\s*E(\d{1,2})\b")
OTHER = "Divers"


def epic_of(title: str) -> str:
    """Épique d'une PR d'après le préfixe de son titre, sinon « Divers »."""
    m = STORY_RE.match(title) or EPIC_RE.match(title)
    return f"E{int(m.group(1)):02d}" if m else OTHER


def epic_title(epic: str, root: pathlib.Path = ROOT) -> str:
    """Titre lisible d'une épique (première ligne de docs/epics/<id>.md)."""
    f = root / "docs" / "epics" / f"{epic}.md"
    if f.exists():
        first = f.read_text(encoding="utf-8").splitlines()[0].lstrip("# ").strip()
        if first:
            return first
    return epic


def notes(tag: str, prs: list[dict], unsigned: list[str], root: pathlib.Path = ROOT) -> str:
    """Texte Markdown des notes : épiques dans l'ordre, puis Divers ; installateurs non signés."""
    groups: dict[str, list[dict]] = {}
    for pr in prs:
        groups.setdefault(epic_of(pr["title"]), []).append(pr)
    keys = sorted(k for k in groups if k != OTHER) + ([OTHER] if OTHER in groups else [])
    lines = [f"# PlanCraft {tag}", ""]
    if not prs:
        lines += ["Aucune PR fusionnée depuis la version précédente.", ""]
    for k in keys:
        lines += [f"## {epic_title(k, root) if k != OTHER else OTHER}", ""]
        for pr in sorted(groups[k], key=lambda p: p["number"]):
            lines.append(f"- {pr['title'].strip()} (#{pr['number']})")
        lines.append("")
    lines += ["## Installateurs", ""]
    if unsigned:
        lines.append("Installateurs **non signés** par le système (secret de signature absent) :")
        lines += [f"- {u} : non signé" for u in sorted(unsigned)]
        lines.append("")
        lines.append("Leur intégrité se vérifie par `SHA256SUMS` et les signatures sigstore (voir SECURITY.md).")
    else:
        lines.append("Installateurs Windows et macOS signés par le système ; tous les fichiers ont une signature sigstore (voir SECURITY.md).")
    lines.append("")
    return "\n".join(lines)


def _gh(path: str) -> object:
    out = subprocess.run(["gh", "api", path], check=True, capture_output=True, text=True).stdout
    return json.loads(out)


def fetch_prs(repo: str, tag: str) -> list[dict]:
    """PR fusionnées sur main entre l'étiquette précédente et `tag` (toutes si c'est la première)."""
    tags = [t["name"] for t in _gh(f"repos/{repo}/tags?per_page=100") if TAG_RE.match(t["name"])]
    previous = next((t for t in tags if t != tag), None)
    since = None
    if previous:
        since = _gh(f"repos/{repo}/commits/{previous}")["commit"]["committer"]["date"]
    until = _gh(f"repos/{repo}/commits/{tag}")["commit"]["committer"]["date"]
    prs, page = [], 1
    while True:
        batch = _gh(f"repos/{repo}/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page={page}")
        if not batch:
            break
        for pr in batch:
            at = pr.get("merged_at")
            if at and (since is None or at > since) and at <= until:
                prs.append({"number": pr["number"], "title": pr["title"]})
        if since and all((p.get("updated_at") or "") < since for p in batch):
            break
        page += 1
    return prs


# --- SBOM -------------------------------------------------------------------------------------

def merge_sbom(inputs: list[dict], name: str, version: str) -> dict:
    """Fusionne des SBOM CycloneDX JSON (composants uniques par purl, sinon nom@version)."""
    seen, components = set(), []
    for doc in inputs:
        for c in doc.get("components", []):
            key = c.get("purl") or f"{c.get('name')}@{c.get('version')}"
            if key not in seen:
                seen.add(key)
                components.append(c)
    spec = max((d.get("specVersion", "1.5") for d in inputs), default="1.5")
    return {
        "bomFormat": "CycloneDX",
        "specVersion": spec,
        "serialNumber": f"urn:uuid:{uuid.uuid4()}",
        "version": 1,
        "metadata": {"component": {"type": "application", "name": name, "version": version}},
        "components": components,
    }


def check_sbom(doc: dict) -> list[str]:
    """Erreurs du SBOM de bureau : format CycloneDX, composants cargo et npm présents."""
    errors = []
    if doc.get("bomFormat") != "CycloneDX":
        errors.append("bomFormat différent de CycloneDX")
    purls = [c.get("purl", "") for c in doc.get("components", [])]
    for kind in ("cargo", "npm"):
        if not any(p.startswith(f"pkg:{kind}/") for p in purls):
            errors.append(f"aucun composant pkg:{kind}")
    return errors


# --- Manifeste de mise à jour (S25.8) ---------------------------------------------------------

# Paquet de mise à jour par plateforme : (clé du manifeste, suffixe du fichier).
UPDATER_PACKAGES = [
    ("linux-x86_64", ".AppImage"),
    ("windows-x86_64", "-setup.exe"),
    ("darwin-aarch64", ".app.tar.gz"),
    ("darwin-x86_64", ".app.tar.gz"),
]


def latest_json(tag: str, files: dict[str, str], base_url: str, pub_date: str) -> dict:
    """Manifeste depuis {nom de fichier: signature base64} ; une plateforme sans paquet est omise."""
    m = TAG_RE.match(tag)
    if not m:
        raise ValueError(f"étiquette « {tag} » invalide")
    platforms = {}
    for key, suffix in UPDATER_PACKAGES:
        name = next((f for f in sorted(files) if f.endswith(suffix)), None)
        if name:
            platforms[key] = {"signature": files[name].strip(), "url": f"{base_url.rstrip('/')}/{name}"}
    return {
        "version": m.group(1),
        "notes": f"https://github.com/Association-P-tite-Tete/plancraft/releases/tag/{tag}",
        "pub_date": pub_date,
        "platforms": platforms,
    }


def verify_minisign(package: pathlib.Path, signature_b64: str, pubkey_b64: str) -> None:
    """Vérifie une signature au format de Tauri (texte minisign encodé en base64) par `minisign`."""
    import base64
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        sig = pathlib.Path(d) / "paquet.minisig"
        sig.write_bytes(base64.b64decode(signature_b64))
        key_line = base64.b64decode(pubkey_b64).decode().strip().splitlines()[-1]
        subprocess.run(["minisign", "-Vm", str(package), "-x", str(sig), "-P", key_line, "-q"], check=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("check-version")
    a.add_argument("tag")
    a = sub.add_parser("notes")
    a.add_argument("--tag", required=True)
    a.add_argument("--repo", default="Association-P-tite-Tete/plancraft")
    a.add_argument("--prs", help="fichier JSON [{number, title}] (sinon API GitHub)")
    a.add_argument("--unsigned-dir", help="dossier des marqueurs unsigned-*.txt des installateurs")
    a.add_argument("--out", help="fichier de sortie (sinon sortie standard)")
    a = sub.add_parser("merge-sbom")
    a.add_argument("out")
    a.add_argument("inputs", nargs="+")
    a.add_argument("--name", default="plancraft-desktop")
    a.add_argument("--version", default="0.0.0")
    a = sub.add_parser("check-sbom")
    a.add_argument("file")
    a = sub.add_parser("latest-json")
    a.add_argument("--tag", required=True)
    a.add_argument("--dir", required=True, help="paquets et signatures <paquet>.sig")
    a.add_argument("--base-url", required=True)
    a.add_argument("--out", required=True)
    a.add_argument("--pubkey", help="clé publique de mise à jour (base64) : vérifie chaque signature")
    args = ap.parse_args(argv)

    if args.cmd == "check-version":
        errors = check_version(args.tag)
        for e in errors:
            print(f"::error::{e}")
        if not errors:
            print(f"version {args.tag} cohérente : {', '.join(versions())}")
        return 1 if errors else 0
    if args.cmd == "notes":
        prs = json.loads(pathlib.Path(args.prs).read_text()) if args.prs else fetch_prs(args.repo, args.tag)
        unsigned = []
        if args.unsigned_dir:
            for f in sorted(pathlib.Path(args.unsigned_dir).glob("unsigned-*.txt")):
                unsigned += [l.strip() for l in f.read_text().splitlines() if l.strip()]
        text = notes(args.tag, prs, unsigned)
        if args.out:
            pathlib.Path(args.out).write_text(text, encoding="utf-8")
        else:
            sys.stdout.write(text)
        return 0
    if args.cmd == "merge-sbom":
        docs = [json.loads(pathlib.Path(p).read_text(encoding="utf-8")) for p in args.inputs]
        merged = merge_sbom(docs, args.name, args.version)
        pathlib.Path(args.out).write_text(json.dumps(merged, indent=2), encoding="utf-8")
        print(f"{args.out} : {len(merged['components'])} composants")
        return 0
    if args.cmd == "latest-json":
        import datetime
        d = pathlib.Path(args.dir)
        sigs = {p.name[:-4]: p.read_text().strip() for p in d.glob("*.sig")}
        files = {n: s for n, s in sigs.items() if (d / n).exists()}
        if args.pubkey:
            for n, sig in files.items():
                verify_minisign(d / n, sig, args.pubkey)
                print(f"signature vérifiée : {n}")
        now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
        manifest = latest_json(args.tag, files, args.base_url, now)
        if not manifest["platforms"]:
            print("::error::aucun paquet de mise à jour signé")
            return 1
        pathlib.Path(args.out).write_text(json.dumps(manifest, indent=2), encoding="utf-8")
        print(f"{args.out} : {', '.join(manifest['platforms'])}")
        return 0
    if args.cmd == "check-sbom":
        errors = check_sbom(json.loads(pathlib.Path(args.file).read_text(encoding="utf-8")))
        for e in errors:
            print(f"::error::{args.file} : {e}")
        return 1 if errors else 0
    return 2


if __name__ == "__main__":
    sys.exit(main())
