#!/usr/bin/env python3
"""Outils de publication d'une version (S25.7), appelés par .github/workflows/release.yml.

Sous-commandes :
  check-version <étiquette>        REQ-13 : l'étiquette vX.Y.Z[-pré] doit égaler la version du
                                   workspace, de l'application de bureau, de tauri.conf.json et
                                   des deux package.json ; sinon code 1, avant toute construction.
  set-version <X.Y.Z>              Écrit la version dans les fichiers ci-dessus, dans les dépendances
                                   entre crates et dans les verrous Cargo et npm.
  notes --tag T [--prs F] [--unsigned-dir D] [--out F]
                                   REQ-11 : notes de version depuis les PR fusionnées depuis
                                   l'étiquette précédente, groupées par épique d'après le préfixe
                                   du titre (« S24.1 … » → E24) ; REQ-09 : liste des installateurs
                                   non signés. Sans --prs, les PR sont lues par l'API GitHub (gh).
                                   docs/releases/<étiquette>.md, s'il existe, est mis en tête.
  merge-sbom <sortie> <entrée>...  REQ-10 : un SBOM CycloneDX unique de l'application de bureau
                                   (composants Rust et npm), sans doublons.
  check-sbom <fichier>             REQ-10 : le SBOM contient des composants cargo et npm.
  update-manifest <étiquette> --sigs D [--dist D] [--out F]
                                   S25.8/REQ-08 : contrôle la signature de chaque paquet de mise à
                                   jour (outil `minisign`), puis écrit latest.json, que lit
                                   l'application installée.

Aucune dépendance hors bibliothèque standard, sauf `minisign` pour update-manifest.
"""
from __future__ import annotations

import argparse
import base64
import datetime
import json
import pathlib
import re
import subprocess
import sys
import tempfile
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


def set_version(new: str, root: pathlib.Path = ROOT) -> list[str]:
    """Remplace la version du workspace partout où elle est écrite ; rend les fichiers modifiés."""
    if not TAG_RE.match(f"v{new}"):
        raise ValueError(f"version « {new} » : forme attendue X.Y.Z ou X.Y.Z-pré")
    old = re.escape(versions(root)["Cargo.toml"] or "")
    # Manifeste : version du paquet, puis dépendance vers une crate du dépôt.
    toml = [
        (rf'(?m)^(version\s*=\s*"){old}(")', 0),
        (rf'(?m)^(plancraft-[\w-]+\s*=\s*\{{[^}}\n]*version\s*=\s*"){old}(")', 0),
    ]
    lock = [(rf'(name = "plancraft-[\w-]+"\nversion = "){old}(")', 0)]
    conf = [(rf'(?m)^(  "version":\s*"){old}(")', 1)]
    # Verrou npm : la version du paquet y est écrite deux fois, en tête du fichier.
    npm = [(rf'("name": "plancraft-[\w-]+",\n\s*"version":\s*"){old}(")', 2)]
    jobs = [(f, toml) for f in [root / "Cargo.toml", root / "apps/desktop/Cargo.toml", *sorted(root.glob("crates/*/Cargo.toml"))]]
    jobs += [(root / d / "Cargo.lock", lock) for d in (".", "apps/desktop", "fuzz")]
    jobs += [(root / "apps/desktop/tauri.conf.json", conf)]
    for d in ("apps/desktop/ui", "apps/web"):
        jobs += [(root / d / "package.json", conf), (root / d / "package-lock.json", npm)]
    changed = []
    for path, rules in jobs:
        if not path.exists():
            continue
        before = after = path.read_text(encoding="utf-8")
        for pattern, count in rules:
            after = re.sub(pattern, rf"\g<1>{new}\g<2>", after, count=count)
        if after != before:
            path.write_text(after, encoding="utf-8")
            changed.append(str(path.relative_to(root)))
    return changed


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
    intro = root / "docs" / "releases" / f"{tag}.md"
    if intro.exists():
        lines += [intro.read_text(encoding="utf-8").strip(), "", "# Liste des changements", ""]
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
        if any("macOS" in u for u in unsigned):
            lines.append(
                "macOS bloque la première ouverture : essayer d'ouvrir PlanCraft, puis cliquer sur « Ouvrir quand même » "
                "dans Réglages Système, Confidentialité et sécurité (bouton affiché environ une heure)."
            )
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


# --- Mises à jour de l'application (S25.8) ------------------------------------------------------

# Clé du manifeste → fin du nom du paquet. L'application cherche d'abord la clé de
# son paquet (`windows-x86_64-msi`), puis celle du système. Le DEB prend la clé du système : il
# annonce la version, sans l'installer.
UPDATE_PACKAGES = {
    "linux-x86_64": ".AppImage",
    "windows-x86_64": "-setup.exe",
    "windows-x86_64-nsis": "-setup.exe",
    "windows-x86_64-msi": ".msi",
    "darwin-aarch64": "_universal.app.tar.gz",
    "darwin-x86_64": "_universal.app.tar.gz",
}


def update_pubkey(text: str | None = None) -> str:
    """Clé publique des mises à jour (`text`, sinon celle de tauri.conf.json), en base64 ; vide sans
    clé. ValueError si ce n'est pas une clé publique : la clé privée se présente presque pareil."""
    if text is None:
        conf = json.loads((ROOT / "apps/desktop/tauri.conf.json").read_text(encoding="utf-8"))
        text = conf["plugins"]["updater"]["pubkey"]
    if not text:
        return ""
    try:
        lines = base64.b64decode(text, validate=True).decode("ascii").splitlines()
        comment, key = lines
        raw = base64.b64decode(key, validate=True)
    except ValueError:
        raise ValueError("pubkey : illisible, clé publique de Tauri attendue") from None
    # 42 octets : « Ed », identifiant de 8 octets, clé Ed25519 de 32 octets.
    if not comment.startswith("untrusted comment: minisign public key") or len(raw) != 42 or raw[:2] != b"Ed":
        raise ValueError("pubkey : ce n'est pas une clé publique ; si c'est la clé privée, elle est à remplacer")
    return text


def _minisign(package: pathlib.Path, signature: bytes, pubkey: bytes) -> str:
    """Contrôle une signature et rend son commentaire signé ; ValueError si elle est fausse."""
    with tempfile.TemporaryDirectory() as tmp:
        sig, pub = pathlib.Path(tmp, "sig"), pathlib.Path(tmp, "pub")
        sig.write_bytes(signature)
        pub.write_bytes(pubkey)
        r = subprocess.run(["minisign", "-V", "-Q", "-p", pub, "-x", sig, "-m", package],
                           capture_output=True, text=True)
    if r.returncode != 0:
        raise ValueError(f"{package.name} : signature de mise à jour refusée ({r.stderr.strip()})")
    return r.stdout.strip()


def update_manifest(tag: str, repo: str, dist: pathlib.Path, sigs: pathlib.Path, pubkey: str,
                    now: datetime.datetime | None = None, verify=_minisign) -> dict:
    """Manifeste de `tag` ; `pubkey` : clé publique de l'application, en base64. ValueError si un paquet ou une signature manque, est en double, ne
    correspond pas à la clé publique de l'application ou a été signé pour une autre version."""
    m = TAG_RE.match(tag)
    if not m:
        raise ValueError(f"étiquette « {tag} » : attendu vX.Y.Z")
    version = m.group(1)
    platforms, done = {}, {}
    for key, suffix in UPDATE_PACKAGES.items():
        found = sorted(dist.glob(f"*{suffix}"))
        if len(found) != 1:
            raise ValueError(f"{key} : un paquet « *{suffix} » attendu, {len(found)} trouvé(s)")
        package = found[0]
        if package not in done:
            sig = sigs / f"{package.name}.sig"
            if not sig.is_file():
                raise ValueError(f"{key} : {sig.name} manque")
            text = sig.read_text(encoding="ascii").strip()
            comment = verify(package, base64.b64decode(text), base64.b64decode(pubkey))
            # Version signée avec le paquet : l'application refuse un ancien paquet annoncé sous un
            # numéro plus récent.
            if f"version:{version}" not in comment.split():
                raise ValueError(f"{package.name} : signé pour une autre version ({comment})")
            done[package] = text
        platforms[key] = {
            "signature": done[package],
            "url": f"https://github.com/{repo}/releases/download/{tag}/{package.name}",
        }
    now = now or datetime.datetime.now(datetime.timezone.utc)
    return {
        "version": version,
        "notes": f"https://github.com/{repo}/releases/tag/{tag}",
        "pub_date": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": platforms,
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("check-version")
    a.add_argument("tag")
    a = sub.add_parser("set-version")
    a.add_argument("version")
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
    a = sub.add_parser("update-manifest")
    a.add_argument("tag")
    a.add_argument("--repo", default="Association-P-tite-Tete/plancraft")
    a.add_argument("--dist", default="dist", help="dossier des paquets publiés")
    a.add_argument("--sigs", required=True, help="dossier des .sig")
    a.add_argument("--pubkey", help="fichier de la clé publique d'un essai (sinon celle de tauri.conf.json)")
    a.add_argument("--out", default="latest.json")
    args = ap.parse_args(argv)

    if args.cmd == "check-version":
        errors = check_version(args.tag)
        for e in errors:
            print(f"::error::{e}")
        if not errors:
            print(f"version {args.tag} cohérente : {', '.join(versions())}")
        return 1 if errors else 0
    if args.cmd == "set-version":
        try:
            changed = set_version(args.version)
        except ValueError as e:
            print(f"::error::{e}")
            return 1
        print("\n".join(changed))
        return 0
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
    if args.cmd == "check-sbom":
        errors = check_sbom(json.loads(pathlib.Path(args.file).read_text(encoding="utf-8")))
        for e in errors:
            print(f"::error::{args.file} : {e}")
        return 1 if errors else 0
    if args.cmd == "update-manifest":
        if args.pubkey:
            pubkey = pathlib.Path(args.pubkey).read_text(encoding="ascii").strip()
        else:
            pubkey = None
        try:
            pubkey = update_pubkey(pubkey)
            manifest = update_manifest(args.tag, args.repo, pathlib.Path(args.dist), pathlib.Path(args.sigs), pubkey)
        except ValueError as e:
            print(f"::error::{e}")
            return 1
        pathlib.Path(args.out).write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        print(f"{args.out} : version {manifest['version']}, {', '.join(manifest['platforms'])}")
        return 0
    return 2


if __name__ == "__main__":
    sys.exit(main())
