#!/usr/bin/env python3
"""Valide docs/backlog.yaml et vérifie que docs/epics et docs/stories sont à jour.

Usage : python3 scripts/checks/backlog_lint.py
"""
import contextlib
import filecmp
import io
import pathlib
import re
import shutil
import sys
import tempfile

from common import ROOT, Report, load_backlog, load_config


def lint(backlog, cfg):
    """Renvoie la liste des erreurs de structure du backlog."""
    b = cfg["backlog"]
    sid, eid = re.compile(cfg["ids"]["story"]), re.compile(cfg["ids"]["epic"])
    errors, seen = [], set()
    for e in backlog.get("epics") or []:
        e_id = e.get("id", "?")
        if not eid.match(str(e_id)):
            errors.append(f"épique « {e_id} » : id invalide")
        if e_id in seen:
            errors.append(f"id « {e_id} » en double")
        seen.add(e_id)
        for key in ("titre", "but"):
            if not e.get(key):
                errors.append(f"épique {e_id} : champ « {key} » manquant")
        for s in e.get("stories") or []:
            s_id = s.get("id", "?")
            if not sid.match(str(s_id)):
                errors.append(f"story « {s_id} » : id invalide")
            elif s_id.split(".")[0][1:] != str(e_id)[1:]:
                errors.append(f"story {s_id} rangée dans l'épique {e_id}")
            if s_id in seen:
                errors.append(f"id « {s_id} » en double")
            seen.add(s_id)
            if not s.get("titre"):
                errors.append(f"story {s_id} : titre manquant")
            if s.get("priorite") not in b["priorities"]:
                errors.append(f"story {s_id} : priorité « {s.get('priorite')} » hors de {b['priorities']}")
            if s.get("mode") not in b["modes"]:
                errors.append(f"story {s_id} : mode « {s.get('mode')} » hors de {b['modes']}")
            if not s.get("ca"):
                errors.append(f"story {s_id} : aucun critère d'acceptation")
    return errors


def stale_docs(root=ROOT):
    """Fichiers de docs/epics et docs/stories qui diffèrent de ce que génère scripts/backlog.py docs.

    La génération se fait dans une copie : les stories affinées (en-tête YAML) y sont copiées telles
    quelles, car backlog.py ne les réécrit jamais et s'en sert pour la colonne État des épiques."""
    from story_ready import backlog_module

    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        shutil.copytree(root / "docs/stories", tmp / "docs/stories")
        gen = backlog_module(root)
        gen.ROOT, gen.STORIES = tmp, tmp / "docs/stories"
        with contextlib.redirect_stdout(io.StringIO()):
            gen.docs()
        stale = []
        for sub in ("epics", "stories"):
            for f in sorted((tmp / "docs" / sub).glob("*.md")):
                real = root / "docs" / sub / f.name
                if not real.exists() or not filecmp.cmp(f, real, shallow=False):
                    stale.append(f"docs/{sub}/{f.name}")
        return stale


def main():
    cfg = load_config()
    rep = Report("Cohérence du backlog")
    try:
        backlog = load_backlog(cfg)
    except Exception as exc:  # YAML illisible
        rep.error("backlog.yaml", f"illisible : {exc}")
        return rep.publish()
    errs = lint(backlog, cfg)
    for e in errs:
        rep.error("backlog.yaml", e)
    if not errs:
        rep.ok("backlog.yaml valide")
    if cfg["backlog"].get("generated_docs", True):
        stale = stale_docs()
        if stale:
            rep.error("docs générés", f"{len(stale)} fichier(s) pas à jour ({', '.join(stale[:5])}"
                      f"{'…' if len(stale) > 5 else ''}) : lancer `python3 scripts/backlog.py docs`")
        else:
            rep.ok("docs/epics et docs/stories à jour")
    return rep.publish()


if __name__ == "__main__":
    sys.exit(main())
