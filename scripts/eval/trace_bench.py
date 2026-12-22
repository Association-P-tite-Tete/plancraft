#!/usr/bin/env python3
"""Banc d'évaluation du décalque (S13.1/REQ-07, REQ-08).

Pour chaque cas de tests/eval/trace/ : lance le serveur MCP de PlanCraft (`plancraft-cli mcp`,
spécification 2026-07-28, stdio), crée un projet, fait décalquer le plan par un agent, puis
compare le résultat au projet de référence avec `model.compare` et écrit un rapport.

Agents :
- `claude` : un modèle Claude pilote PlanCraft par les outils MCP (boucle d'outils de l'API
  Messages). Il voit le plan (image ou PDF), les consignes du cas et le guide
  plancraft://guides/trace-from-plan. `model.compare` ne lui est pas donné. Clé d'API : variable
  ANTHROPIC_API_KEY (ou `ant auth login`). Le banc coûte des appels de modèle : il tourne la nuit,
  pas à chaque PR.
- `scripted` : agent témoin sans IA, déterministe : échelle connue du cas, détection des murs
  (`underlay.detect_lines`), un mur par candidat sûr. Il mesure ce que la détection seule apporte
  et vérifie la chaîne sans clé d'API (les ouvertures ne sont pas tracées ; le croquis, sans
  échelle, est sauté).

Un cas est réussi (REQ-08) si tous les murs et ouvertures de la référence ont un homologue et si
l'écart maximal (`max_deviation_mm`) est inférieur à 20 mm.

Usage :
  python3 scripts/eval/trace_bench.py --agent scripted
  python3 scripts/eval/trace_bench.py --agent claude [--model claude-opus-5-5] [--case scan]
Sortie : <--out>/rapport.json et <--out>/rapport.md (par défaut target/eval-trace/).
"""
import argparse
import base64
import datetime
import json
import pathlib
import sys
import tempfile
import time

from mcp_agent import Mcp, api_tools, claude_loop, mcp_to_blocks, tool_name

ROOT = pathlib.Path(__file__).resolve().parents[2]
CASES = ROOT / "tests" / "eval" / "trace"
THRESHOLD_MM = 20.0

# Outils donnés à l'agent : lecture du fond, dessin, contrôle visuel. Pas `model.compare`.
AGENT_TOOLS = [
    "level.list",
    "underlay.import",
    "underlay.calibrate",
    "underlay.update",
    "underlay.detect_lines",
    "underlay.read_dimensions",
    "wall.create",
    "wall.update",
    "wall.delete",
    "wall.list",
    "door.place",
    "window.place",
    "opening.update",
    "opening.delete",
    "opening.list",
    "dimension.temporary",
    "view.render",
    "history.undo",
]


def compare(mcp, doc, case_dir, case):
    out = mcp.ok("model.compare", {"doc": doc, "reference_path": str(case_dir / case["reference"])})
    matched_ref = len(out["pairs"])
    missing = len(out["unmatched"]["reference"])
    extra = len(out["unmatched"]["ours"])
    passed = missing == 0 and out["max_deviation_mm"] < THRESHOLD_MM
    return {
        "max_deviation_mm": out["max_deviation_mm"],
        "pairs": matched_ref,
        "missing_reference": missing,
        "extra": extra,
        "passed": passed,
        "compare": out,
    }


# --- Agent témoin --------------------------------------------------------------------------


def scripted_agent(mcp, doc, level, case_dir, case, log):
    if not case.get("scale"):
        return "sauté : croquis sans échelle, seules les cotes font foi"
    plan = str(case_dir / case["plan"])
    vector = case["kind"] == "pdf_vector"
    # Échelle connue : pixels de référence à 150 points par pouce, plan au 1:scale.
    mm_per_px = case["scale"] * 25.4 / 150.0
    u = mcp.ok(
        "underlay.import",
        {"doc": doc, "level_id": level, "path": plan, "lines": vector, "mm_per_px": mm_per_px},
    )["underlay_id"]
    d = mcp.ok("underlay.detect_lines", {"doc": doc, "underlay_id": u, "angle_snap_deg": 90})
    walls = [w for w in d["wall_candidates"] if w["confidence"] >= 0.5]
    if not walls:
        return "aucun candidat sûr"
    # Angle sud-ouest des axes à l'origine : décalage du fond.
    xs = [p[0] for w in walls for p in w["axis"]]
    ys = [p[1] for w in walls for p in w["axis"]]
    dx, dy = -min(xs), -min(ys)
    for w in walls:
        pts = [[p[0] + dx, p[1] + dy] for p in w["axis"]]
        thickness = max(50.0, round(w["thickness_mm"] / 10.0) * 10.0)
        r = mcp.tool(
            "wall.create",
            {"doc": doc, "level_id": level, "points": pts, "thickness": thickness},
        )
        log.append({"tool": "wall.create", "input": pts, "error": r.get("isError")})
    return f"{len(walls)} murs tracés depuis {len(d['wall_candidates'])} candidats"


# --- Agent Claude --------------------------------------------------------------------------


def claude_agent(mcp, doc, level, case_dir, case, log, model, max_turns, effort):
    listed = {t["name"]: t for t in mcp.call("tools/list")["tools"]}
    tools = api_tools(listed, AGENT_TOOLS)
    by_api_name = {tool_name(n): n for n in AGENT_TOOLS}
    guide = mcp.call("resources/read", {"uri": "plancraft://guides/trace-from-plan"})["contents"][0]["text"]
    plan_path = case_dir / case["plan"]
    data = base64.standard_b64encode(plan_path.read_bytes()).decode()
    if case["media_type"] == "application/pdf":
        attachment = {"type": "document", "source": {"type": "base64", "media_type": "application/pdf", "data": data}}
    else:
        attachment = {"type": "image", "source": {"type": "base64", "media_type": case["media_type"], "data": data}}
    instructions = case["instructions"].format(doc=doc, level=level, path=plan_path)
    system = (
        "Tu pilotes le logiciel de plans PlanCraft par ses outils. Tu travailles seul, sans "
        "pouvoir poser de question : fais des choix raisonnables et note-les dans ton bilan.\n\n"
        + guide
    )

    def run_tool(api_name, args):
        name = by_api_name.get(api_name)
        if name is None:
            return "outil inconnu", True
        if "doc" in listed[name]["inputSchema"].get("properties", {}):
            args.setdefault("doc", doc)
        r = mcp.tool(name, args)
        log.append({"tool": name, "input": args, "error": bool(r.get("isError"))})
        return mcp_to_blocks(r), bool(r.get("isError"))

    content = [attachment, {"type": "text", "text": instructions}]
    return claude_loop(model, system, content, tools, run_tool, max_turns, effort)


# --- Banc ----------------------------------------------------------------------------------


def run_case(args, case_dir):
    case = json.loads((case_dir / "case.json").read_text())
    with tempfile.TemporaryDirectory() as data_dir:
        mcp = Mcp(args.cli, data_dir, "plancraft-banc-decalque")
        try:
            doc = mcp.ok("project.new", {"name": f"Décalque {case['name']}"})["doc"]
            level = mcp.ok("level.list", {"doc": doc})["levels"][0]["level_id"]
            log = []
            started = time.time()
            if args.agent == "scripted":
                agent = {"summary": scripted_agent(mcp, doc, level, case_dir, case, log)}
                if not case.get("scale"):
                    return {"case": case["name"], "kind": case["kind"], "skipped": True, "agent": agent}
            else:
                agent = claude_agent(mcp, doc, level, case_dir, case, log, args.model, args.max_turns, args.effort)
            result = compare(mcp, doc, case_dir, case)
            return {
                "case": case["name"],
                "kind": case["kind"],
                "seconds": round(time.time() - started, 1),
                "tool_calls": len(log),
                "tool_errors": sum(1 for e in log if e["error"]),
                "agent": agent,
                **result,
            }
        finally:
            mcp.close()


def markdown(report):
    lines = [
        f"# Banc du décalque — agent {report['agent']}",
        "",
        f"{report['date']} · modèle : {report.get('model') or '—'} · seuil : {THRESHOLD_MM:.0f} mm",
        "",
        "| Cas | Type | Résultat | Écart max (mm) | Appariés | Manquants | En trop | Appels |",
        "| --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    for r in report["cases"]:
        if r.get("skipped"):
            lines.append(f"| {r['case']} | {r['kind']} | sauté | — | — | — | — | — |")
            continue
        verdict = "réussi" if r["passed"] else "échoué"
        lines.append(
            f"| {r['case']} | {r['kind']} | {verdict} | {r['max_deviation_mm']} | {r['pairs']} | "
            f"{r['missing_reference']} | {r['extra']} | {r['tool_calls']} |"
        )
    return "\n".join(lines) + "\n"


def main():
    ap = argparse.ArgumentParser(description="Banc d'évaluation du décalque (S13.1)")
    ap.add_argument("--agent", choices=["claude", "scripted"], default="scripted")
    ap.add_argument("--cli", default=str(ROOT / "target" / "release" / "plancraft-cli"))
    ap.add_argument("--case", action="append", help="cas à lancer (tous par défaut)")
    ap.add_argument("--model", default="claude-opus-5-5")
    ap.add_argument("--effort", default="high", choices=["low", "medium", "high", "xhigh", "max"])
    ap.add_argument("--max-turns", type=int, default=80)
    ap.add_argument("--out", default=str(ROOT / "target" / "eval-trace"))
    args = ap.parse_args()
    dirs = sorted(p for p in CASES.iterdir() if (p / "case.json").exists())
    if args.case:
        dirs = [d for d in dirs if d.name in args.case]
    report = {
        "agent": args.agent,
        "model": args.model if args.agent == "claude" else None,
        "date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "threshold_mm": THRESHOLD_MM,
        "cases": [],
    }
    for d in dirs:
        print(f"{d.name}…", file=sys.stderr)
        try:
            report["cases"].append(run_case(args, d))
        except Exception as e:  # un cas en échec n'arrête pas le banc
            report["cases"].append({"case": d.name, "kind": "?", "passed": False, "error": str(e),
                                    "max_deviation_mm": None, "pairs": 0, "missing_reference": None,
                                    "extra": None, "tool_calls": 0})
    out = pathlib.Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    (out / "rapport.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    (out / "rapport.md").write_text(markdown(report))
    print(markdown(report))
    failed = [r for r in report["cases"] if not r.get("skipped") and not r.get("passed")]
    if args.agent == "claude" and failed:
        sys.exit(1)


if __name__ == "__main__":
    main()
