#!/usr/bin/env python3
"""Banc du cas de référence (S13.5) : un agent MCP produit le dossier complet d'une maison.

Le banc ouvre un projet vide sur le serveur MCP de PlanCraft (`plancraft-cli mcp`, spécification
2026-07-28, stdio), envoie à l'agent les demandes de `scenario.md` une par une, puis mesure le
résultat : écarts avec le relevé (`model.compare`), contrôles, surface habitable, livrables, IFC.
La porte des outils, les critères et l'agent témoin sont ceux du banc des scénarios (S13.7).

Cas : `tests/eval/<cas>/case.json`. Le cas réel (`maison-reelle`), quand il existe, passe en premier
et la maison fictive (`maison-r1`) reste le second cas (REQ-14).

Agents :
- `scripted` : témoin déterministe, sans clé ni réseau ; il joue `scripted.json` et vérifie la chaîne.
- `claude` : un modèle Claude lit les plans et pilote PlanCraft par les outils MCP. Clé d'API :
  variable ANTHROPIC_API_KEY. Tourne la nuit ou à la demande, jamais sur les PR.

Usage :
  python3 scripts/eval/house_bench.py --agent scripted [--case maison-r1]
  python3 scripts/eval/house_bench.py --agent claude [--model claude-opus-5-5]
Sortie, par cas : <--out>/<cas>/livrables/, captures/, journal.json, rapport.json, rapport.md et
rapport.html (un seul fichier, images comprises).
"""
import argparse
import base64
import datetime
import html
import json
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

from mcp_agent import PROTOCOL, Mcp, Stop, api_tools, claude_loop, mcp_to_blocks, tool_name  # noqa: E402
from scenario_bench import BASE_TOOLS, Gate, evaluate, pdf_text, protocol_report, resolve, scripted_agent  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]
CASES = ROOT / "tests" / "eval"
# Ordre du banc : le cas réel d'abord, la maison fictive ensuite (REQ-14).
CASE_ORDER = ["maison-reelle", "maison-r1"]
STEP = re.compile(r"^## (\d+)\. (.+)$", re.M)
# Points de PDF par millimètre, et tolérance sur le format d'une page.
PT_PER_MM = 72 / 25.4
PAGE_TOLERANCE_MM = 1.0


# --- Cas -----------------------------------------------------------------------------------


def case_dirs(only=None, root=CASES):
    dirs = [root / n for n in CASE_ORDER if (root / n / "case.json").exists()]
    return [d for d in dirs if not only or d.name in only]


def parse_scenario(text):
    """Étapes `{n, title, request}` d'un `scenario.md` ; numéros de 1 à n, sans trou (REQ-02)."""
    found = list(STEP.finditer(text))
    steps = []
    for i, m in enumerate(found):
        end = found[i + 1].start() if i + 1 < len(found) else len(text)
        steps.append({"n": int(m.group(1)), "title": m.group(2).strip(), "request": text[m.end() : end].strip()})
    if [s["n"] for s in steps] != list(range(1, len(steps) + 1)) or not steps:
        raise ValueError("scenario.md : étapes attendues numérotées de 1 à n, sans trou")
    return steps


def survey_area(survey):
    """Surface habitable du relevé, recalculée depuis les cotes intérieures : planchers des pièces
    habitables, moins l'emprise de l'escalier au RDC et la trémie de l'étage (m²)."""
    floors = stairs = 0.0
    for level in survey["niveaux"]:
        rooms = [r for r in level["pieces"] if r["habitable"]]
        floors += sum(a * b for r in rooms for a, b in r["rectangles_mm"])
        box = level.get("escalier", {}).get("emprise") or level.get("tremie")
        if rooms and box:
            (x0, y0), (x1, y1) = box
            stairs += (x1 - x0) * (y1 - y0)
    return (floors - stairs) / 1e6


# --- Agents --------------------------------------------------------------------------------


class Journal(Gate):
    """Porte des outils qui garde aussi l'entrée de chaque appel et l'étape en cours."""

    step = None

    def call(self, name, args):
        result = super().call(name, args)
        self.log[-1].update(step=self.step, input=args, at=round(self.clock() - self.started, 2))
        return result

    def commands(self):
        """Commandes jouées par l'agent : étapes des propositions appliquées et appels directs."""
        n = 0
        for e in self.log:
            if e["error"]:
                continue
            if e["tool"] == "proposal.create":
                n += len(e["input"].get("steps", []))
            elif not e["tool"].startswith("proposal."):
                n += 1
        return n


def play_scripted(gate, case_dir, case, steps, env):
    script = json.loads((case_dir / case["script"]).read_text(encoding="utf-8"))["steps"]
    if sorted(script, key=int) != [str(s["n"]) for s in steps]:
        raise ValueError("le script du témoin n'a pas les mêmes étapes que scenario.md")
    done = []
    for s in steps:
        gate.step = s["n"]
        scripted_agent(gate, {"steps": script[str(s["n"])]}, env)
        done.append({"step": s["n"], "summary": "script joué"})
    return done


def play_claude(gate, case_dir, case, steps, env, listed, model, effort):
    """Une conversation par étape : plans, cahier des charges, bilans précédents, demande."""
    names = [n for n in dict.fromkeys(BASE_TOOLS + case["outils"]) if n in listed]
    tools = api_tools(listed, names)
    by_api_name = {tool_name(n): n for n in names}
    survey = json.loads((case_dir / case["releve"]).read_text(encoding="utf-8"))
    brief = (case_dir / case["cahier_des_charges"]).read_text(encoding="utf-8")
    plans = []
    for level in survey["niveaux"]:
        data = base64.standard_b64encode((case_dir / level["plan"]).read_bytes()).decode()
        plans.append(
            {"type": "document", "source": {"type": "base64", "media_type": "application/pdf", "data": data}}
        )
    system = (
        "Tu pilotes le logiciel de plans PlanCraft par ses outils MCP. Tu travailles seul, sans "
        "pouvoir poser de question : fais des choix raisonnables et note-les dans ton bilan. "
        "Toute modification passe par une proposition : proposal.create avec la suite des commandes "
        "modifiantes (noms par command.list, schémas par command.describe), puis proposal.apply. Une "
        "étape peut fixer à l'avance l'identifiant d'un objet (champ *_id optionnel) pour que les "
        "suivantes s'y réfèrent. Termine chaque demande par un court bilan : ce qui est fait, les "
        "identifiants utiles à la suite, ce qui manque.\n\n" + brief
    )

    def run_tool(api_name, args):
        name = by_api_name.get(api_name)
        if name is None:
            return "outil inconnu", True
        r = gate.call(name, args)
        return mcp_to_blocks(r), bool(r.get("isError"))

    done = []
    for s in steps:
        gate.step = s["n"]
        past = "\n\n".join(f"Bilan de l'étape {d['step']} : {d['summary']}" for d in done)
        text = f"{past}\n\nÉtape {s['n']} : {s['title']}\n\n{resolve(s['request'], env)}".strip()
        content = plans + [{"type": "text", "text": text}]
        out = claude_loop(model, system, content, tools, run_tool, max_turns=gate.max_calls, effort=effort)
        done.append({"step": s["n"], **out})
        if gate.stopped:
            break
    return done


# --- Mesures -------------------------------------------------------------------------------


def deviations(read, doc, reference, max_mm):
    """Écarts des murs et ouvertures avec le relevé, niveau par niveau (REQ-05)."""
    rows = []
    for level in read("level.list", {"doc": doc})["levels"]:
        c = read(
            "model.compare", {"doc": doc, "level_id": level["level_id"], "reference_path": str(reference)}
        )
        kinds = [p["kind"] for p in c["pairs"]]
        rows.append(
            {
                "level": level["name"],
                "walls": kinds.count("wall"),
                "openings": kinds.count("opening"),
                "max_deviation_mm": c["max_deviation_mm"],
                "max_height_deviation_mm": max((p.get("height_deviation_mm") or 0 for p in c["pairs"]), default=0),
                "missing": len(c["unmatched"]["reference"]),
                "added": len(c["unmatched"]["ours"]),
            }
        )
    worst = max((r["max_deviation_mm"] for r in rows), default=None)
    passed = bool(rows) and all(r["missing"] == 0 and r["walls"] > 0 for r in rows) and worst < max_mm
    return {"levels": rows, "max_deviation_mm": worst, "limit_mm": max_mm, "passed": passed}


def surfaces(read, doc, expected, pct):
    """Surface habitable de l'existant comparée au relevé (REQ-07), et celle du projet."""
    existing = read("surface.report", {"doc": doc, "phase": "existing"})
    projected = read("surface.report", {"doc": doc, "phase": "projected"})
    got = existing["totals"]["habitable_mm2"] / 1e6
    gap = 100 * abs(got - expected) / expected
    return {
        "survey_m2": round(expected, 2),
        "existing_m2": round(got, 2),
        "projected_m2": round(projected["totals"]["habitable_mm2"] / 1e6, 2),
        "gap_pct": round(gap, 3),
        "limit_pct": pct,
        "rooms": [
            {"level": x["name"], "room": r["name"], "habitable_m2": round((r.get("habitable_mm2") or 0) / 1e6, 2)}
            for x in projected["levels"]
            for r in x["rooms"]
        ],
        "passed": gap <= pct,
    }


def page_size_mm(path):
    out = subprocess.run(["pdfinfo", str(path)], capture_output=True, text=True, check=True).stdout
    m = re.search(r"Page size:\s+([\d.]+) x ([\d.]+)", out)
    return [round(float(v) / PT_PER_MM, 1) for v in m.groups()]


# Premiers octets des livrables ni PDF ni IFC.
SIGNATURES = {".png": b"\x89PNG\r\n\x1a\n", ".docx": b"PK\x03\x04"}


def deliverable(spec, out):
    """Présence, format et texte d'un livrable (REQ-04)."""
    path = out / spec["fichier"]
    row = {"id": spec["id"], "label": spec["label"], "file": spec["fichier"], "passed": False}
    if not path.is_file() or path.stat().st_size == 0:
        return {**row, "error": "fichier absent"}
    row["bytes"] = path.stat().st_size
    try:
        if path.suffix == ".pdf":
            row["format_mm"] = page_size_mm(path)
            if any(abs(a - b) > PAGE_TOLERANCE_MM for a, b in zip(row["format_mm"], spec["format_mm"])):
                return {**row, "error": f"format attendu {spec['format_mm']} mm"}
            text = pdf_text(path)
            lost = [t for t in spec.get("textes", []) if t not in text]
            if lost:
                return {**row, "error": "texte absent : " + ", ".join(lost)}
        elif path.suffix in SIGNATURES:
            if not path.read_bytes().startswith(SIGNATURES[path.suffix]):
                return {**row, "error": f"fichier {path.suffix} illisible"}
        elif not path.read_text(encoding="utf-8", errors="replace").startswith("ISO-10303-21;"):
            return {**row, "error": "en-tête STEP absent"}
    except Exception as e:  # fichier illisible : livrable non conforme
        return {**row, "error": str(e)}
    return {**row, "passed": True}


def check_ids(path):
    """Validation IFC4, IDS du dépôt et géométrie par l'outil de la CI (REQ-08)."""
    if not path.is_file():
        return {"passed": False, "summary": "fichier absent"}
    r = subprocess.run(
        [sys.executable, str(ROOT / "scripts" / "ci" / "check_ifc.py"), str(path)], capture_output=True, text=True
    )
    # Le rapport IDS colore ses lignes : les codes de couleur sont retirés avant de les lire.
    lines = re.sub(r"\x1b\[[\d;]*m", "", r.stdout).splitlines()
    keep = [x for x in lines if x.startswith(("Schéma", "IDS", "Géométrie"))]
    return {
        "passed": r.returncode == 0,
        "summary": " ; ".join(keep) or r.stderr.strip()[-300:],
    }


def captures(mcp, doc, spec, out, dest):
    """Images du dossier : chaque PDF livré, et la maquette 3D si le rendu est possible (REQ-09)."""
    dest.mkdir(parents=True, exist_ok=True)
    found = []
    if shutil.which("pdftoppm"):
        for d in spec:
            pdf = out / d["fichier"]
            if pdf.suffix == ".pdf" and pdf.is_file():
                # Grand côté de 1600 pixels, quel que soit le format.
                subprocess.run(
                    ["pdftoppm", "-png", "-singlefile", "-scale-to", "1600", str(pdf), str(dest / d["id"])], check=False
                )
                if (dest / f"{d['id']}.png").is_file():
                    found.append({"label": d["label"], "file": f"{d['id']}.png"})
    r = mcp.tool("view.render", {"doc": doc, "view": "3d", "width": 1600, "height": 1000})
    for c in r.get("content", []):
        if c.get("type") == "image" and not r.get("isError"):
            (dest / "3d.png").write_bytes(base64.b64decode(c["data"]))
            found.append({"label": "Vue 3D", "file": "3d.png"})
            break
    return found


# --- Rapport -------------------------------------------------------------------------------


def verdicts(r):
    """Lignes du rapport `(exigence, contrôle, mesure, réussi)`."""
    fr = lambda v: str(v).replace(".", ",")  # noqa: E731
    dev, area = r["deviations"], r["surfaces"]
    missing = sum(x["missing"] for x in dev["levels"])
    delivered = sum(d["passed"] for d in r["deliverables"])
    rows = [
        ("REQ-03", "Projet produit par l'agent MCP, sans l'interface", f"{r['ui_calls']} appel d'interface", r["ui_calls"] == 0),
        ("REQ-04", "Livrables présents, au bon format, lisibles", f"{delivered} sur {len(r['deliverables'])}", delivered == len(r["deliverables"])),
        ("REQ-05", f"Écart des murs et ouvertures inférieur à {dev['limit_mm']} mm", f"{fr(dev['max_deviation_mm'])} mm, {missing} élément manquant", dev["passed"]),
        ("REQ-07", f"Surface habitable à {area['limit_pct']} % du relevé", f"{fr(area['existing_m2'])} m² pour {fr(area['survey_m2'])} m² ({fr(area['gap_pct'])} %)", area["passed"]),
        ("REQ-08", "Validation IFC4 et IDS", r["ids"]["summary"], r["ids"]["passed"]),
    ]
    rows += [
        ("REQ-06" if "check" in c["id"] else "Travaux", c["label"], fr(c.get("error") or c.get("value")), c["passed"])
        for c in r["criteria"]
    ]
    return rows


WITNESS = (
    "Agent témoin, sans IA : ses coordonnées sont écrites d'avance. Ce rapport prouve que les commandes MCP "
    "produisent le dossier et que les mesures fonctionnent, pas qu'une IA sait lire les plans."
)


def facts(r):
    return [
        ("Agent", r["model"] or "témoin (script)"),
        ("Durée", f"{r['seconds']:.1f} s".replace(".", ",")),
        ("Commandes jouées", str(r["commands"])),
        ("Appels d'outils", f"{r['tool_calls']}, dont {r['tool_errors']} en erreur"),
        ("Protocole", f"MCP {', '.join(r['protocol']['versions'])}"),
        ("Date", r["date"]),
    ]


def markdown(r):
    lines = [f"# {r['title']} : {'réussi' if r['passed'] else 'échoué'}", ""]
    lines += [f"- {k} : {v}" for k, v in facts(r)]
    if r["agent"] == "scripted":
        lines.append(f"- {WITNESS}")
    if r.get("stopped") or r.get("error"):
        lines.append(f"- Arrêt : {r.get('stopped') or r['error']}")
    lines += ["", "| Exigence | Contrôle | Mesure | Résultat |", "| --- | --- | --- | --- |"]
    lines += [f"| {a} | {b} | {c} | {'réussi' if ok else '**échoué**'} |" for a, b, c, ok in verdicts(r)]
    lines += ["", "| Livrable | Fichier | Taille | État |", "| --- | --- | --- | --- |"]
    lines += [
        f"| {d['label']} | {d['file']} | {d.get('bytes', 0) // 1024} Ko | {d.get('error', 'conforme')} |"
        for d in r["deliverables"]
    ]
    return "\n".join(lines) + "\n"


CSS = """
:root{--ink:#1d2733;--soft:#5b6875;--line:#d8dee4;--ok:#1b6e3c;--bad:#a3261b}
*{box-sizing:border-box}body{font:15px/1.5 system-ui,sans-serif;color:var(--ink);background:#fff;margin:0 auto;padding:32px 24px;max-width:1040px}
h1{font-size:26px;margin:0 0 4px}h2{font-size:18px;margin:32px 0 8px;break-after:avoid}p{margin:0 0 8px}
table{border-collapse:collapse;width:100%}th,td{text-align:left;padding:6px 10px 6px 0;border-bottom:1px solid var(--line);vertical-align:top}
th{color:var(--soft);font-weight:600}.ok{color:var(--ok);font-weight:600}.bad{color:var(--bad);font-weight:600}
figure{margin:0 0 24px;break-inside:avoid}figcaption{color:var(--soft);margin-bottom:6px}img{width:100%;border:1px solid var(--line)}
@media print{body{padding:0;max-width:none;font-size:12px}tr{break-inside:avoid}}@page{size:A4;margin:14mm}
"""


def html_report(r, images):
    """Rapport en un seul fichier : verdicts, écarts, surfaces, livrables, captures (REQ-09)."""
    e = lambda v: html.escape(str(v))  # noqa: E731
    fr = lambda v: e(v).replace(".", ",")  # noqa: E731
    mark = lambda ok: f'<td class="{"ok" if ok else "bad"}">{"réussi" if ok else "échoué"}</td>'  # noqa: E731

    def table(head, rows):
        h = "".join(f"<th>{e(x)}</th>" for x in head)
        return f"<table><thead><tr>{h}</tr></thead><tbody>{''.join(f'<tr>{x}</tr>' for x in rows)}</tbody></table>"

    cells = lambda *v: "".join(f"<td>{x}</td>" for x in v)  # noqa: E731
    parts = [
        '<!doctype html><html lang="fr"><head><meta charset="utf-8">',
        '<meta name="viewport" content="width=device-width,initial-scale=1">',
        f"<title>Rapport du cas de référence</title><style>{CSS}</style></head><body>",
        f"<h1>{e(r['title'])}</h1>",
        f'<p>Résultat du banc : <span class="{"ok" if r["passed"] else "bad"}">{"réussi" if r["passed"] else "échoué"}</span></p>',
        f"<p>{e(WITNESS) if r['agent'] == 'scripted' else ''}</p>",
        f"<p>{e(r.get('stopped') or r.get('error') or '')}</p>",
        table(["Exécution", ""], [cells(e(k), e(v)) for k, v in facts(r)]),
        "<h2>Contrôles</h2>",
        table(["Exigence", "Contrôle", "Mesure", "Résultat"], [cells(e(a), e(b), e(c)) + mark(ok) for a, b, c, ok in verdicts(r)]),
        "<h2>Écarts avec le relevé, par niveau</h2>",
        table(
            ["Niveau", "Murs appariés", "Ouvertures appariées", "Écart max", "Écart de hauteur", "Manquants", "Ajoutés par les travaux"],
            [
                cells(e(x["level"]), x["walls"], x["openings"], f"{fr(x['max_deviation_mm'])} mm",
                      f"{fr(x['max_height_deviation_mm'])} mm", x["missing"], x["added"])
                for x in r["deviations"]["levels"]
            ],
        ),
        "<h2>Surfaces habitables après travaux</h2>",
        table(["Niveau", "Pièce", "Surface"], [cells(e(x["level"]), e(x["room"]), f"{fr(x['habitable_m2'])} m²") for x in r["surfaces"]["rooms"]]
              + [cells("", "Total", f"{fr(r['surfaces']['projected_m2'])} m²")]),
        "<h2>Livrables</h2>",
        table(["Livrable", "Fichier", "Taille", "État"],
              [cells(e(d["label"]), e(d["file"]), f"{d.get('bytes', 0) // 1024} Ko", e(d.get("error", "conforme"))) for d in r["deliverables"]]),
    ]
    parts.append("<h2>Captures</h2>")
    for c in r["captures"]:
        data = base64.b64encode((images / c["file"]).read_bytes()).decode()
        parts.append(f'<figure><figcaption>{e(c["label"])}</figcaption><img alt="{e(c["label"])}" src="data:image/png;base64,{data}"></figure>')
    parts.append("</body></html>")
    return "\n".join(parts)


# --- Banc ----------------------------------------------------------------------------------


def run_case(args, case_dir):
    case = json.loads((case_dir / "case.json").read_text(encoding="utf-8"))
    survey = json.loads((case_dir / case["releve"]).read_text(encoding="utf-8"))
    steps = parse_scenario((case_dir / case["scenario"]).read_text(encoding="utf-8"))
    base = pathlib.Path(args.out).resolve() / case["id"]
    shutil.rmtree(base, ignore_errors=True)
    out = base / "livrables"
    out.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        mcp = Mcp(args.cli, pathlib.Path(tmp) / "data", "plancraft-banc-maison")
        try:
            listed = {t["name"]: t for t in mcp.call("tools/list")["tools"]}
            kinds = {n: (t.get("_meta") or {}).get("plancraft/kind", "read") for n, t in listed.items()}
            doc = mcp.ok("project.new", {"name": case["titre"]})["doc"]
            level = mcp.ok("level.list", {"doc": doc})["levels"][0]["level_id"]
            env = {"doc": doc, "level": level, "out": str(out), "plans": str(case_dir / "plans")}
            limits = case["limites"]
            gate = Journal(mcp, kinds, doc, limits["max_tool_calls"], limits["max_seconds"])
            started, error, done = time.time(), None, []
            try:
                if args.agent == "scripted":
                    done = play_scripted(gate, case_dir, case, steps, dict(env))
                else:
                    done = play_claude(gate, case_dir, case, steps, env, listed, args.model, args.effort)
            except Stop as e:
                error = str(e)
            except Exception as e:  # l'agent a échoué : les mesures disent ce qui est atteint
                error = f"étape {gate.step} : {e}"
            seconds = round(time.time() - started, 1)
            tol = case["tolerances"]
            reference = (case_dir / survey["reference"]).resolve()
            criteria = []
            for c in case["criteres"]:
                criteria.append({**evaluate(c, mcp.ok, env, set(listed)), "label": c["label"]})
            report = {
                "case": case["id"],
                "title": case["titre"],
                "agent": args.agent,
                "model": args.model if args.agent == "claude" else None,
                "date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
                "seconds": seconds,
                "commands": gate.commands(),
                "tool_calls": len(gate.log),
                "tool_errors": sum(e["error"] for e in gate.log),
                # Commandes d'état de l'interface : aucune n'est attendue d'un agent (REQ-03).
                "ui_calls": sum(e["tool"].startswith(("ui.", "tool.", "tour.")) for e in gate.log),
                "stopped": gate.stopped,
                "error": error,
                "steps": done,
                "protocol": protocol_report(mcp.requests),
                "deviations": deviations(mcp.ok, doc, reference, tol["ecart_max_mm"]),
                "surfaces": surfaces(mcp.ok, doc, survey_area(survey), tol["surface_pct"]),
                "criteria": criteria,
                "deliverables": [deliverable(d, out) for d in case["livrables"]],
                "ids": check_ids(next(out / d["fichier"] for d in case["livrables"] if d["fichier"].endswith(".ifc"))),
                "captures": captures(mcp, doc, case["livrables"], out, base / "captures"),
            }
        finally:
            mcp.close()
    report["passed"] = not error and all(ok for *_, ok in verdicts(report))
    dump = lambda v: json.dumps(v, ensure_ascii=False, indent=2) + "\n"  # noqa: E731
    (base / "journal.json").write_text(dump(gate.log), encoding="utf-8")
    (base / "rapport.json").write_text(dump(report), encoding="utf-8")
    (base / "rapport.md").write_text(markdown(report), encoding="utf-8")
    (base / "rapport.html").write_text(html_report(report, base / "captures"), encoding="utf-8")
    return report


def main(argv=None):
    ap = argparse.ArgumentParser(description="Banc du cas de référence (S13.5)")
    ap.add_argument("--agent", choices=["claude", "scripted"], default="scripted")
    ap.add_argument("--cli", default=str(ROOT / "target" / "release" / "plancraft-cli"))
    ap.add_argument("--case", action="append", help="cas à lancer (tous par défaut)")
    ap.add_argument("--model", default="claude-opus-5-5")
    ap.add_argument("--effort", default="high", choices=["low", "medium", "high", "xhigh", "max"])
    ap.add_argument("--out", default=str(ROOT / "target" / "eval-maison"))
    args = ap.parse_args(argv)
    dirs = case_dirs(args.case)
    if not dirs:
        ap.error("aucun cas à lancer")
    ok = True
    for d in dirs:
        print(f"{d.name}…", file=sys.stderr)
        report = run_case(args, d)
        print(markdown(report))
        ok = ok and report["passed"]
    # Le témoin doit tout réussir. La note d'un modèle est suivie par le rapport, sans échec du job.
    return 0 if ok or args.agent == "claude" else 1


if __name__ == "__main__":
    sys.exit(main())
