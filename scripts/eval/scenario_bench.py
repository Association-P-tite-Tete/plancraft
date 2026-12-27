#!/usr/bin/env python3
"""Banc d'évaluation du pilotage IA (S13.7) : dix parcours métier de bout en bout.

Pour chaque scénario de tests/eval/scenarios/<id>/ : lance le serveur MCP de PlanCraft
(`plancraft-cli mcp`, spécification 2026-07-28, stdio, sans `initialize` ni session), prépare le
projet de départ, fait jouer la consigne par un agent, puis calcule chaque critère par une
commande de lecture du registre et note le scénario de 0 à 100 (part des critères réussis).

Agents :
- `scripted` : témoin déterministe, sans clé ni réseau : il joue `scripted.json` (REQ-03).
- `claude` : un modèle Claude pilote PlanCraft par les outils MCP (REQ-04). Clé d'API :
  variable ANTHROPIC_API_KEY (ou `ant auth login`). Tourne la nuit, jamais sur les PR.

Les deux agents passent par la même porte : un appel direct à une commande modifiante (`write`)
est refusé, toute modification passe par `proposal.create` puis `proposal.apply` (REQ-06). Un
scénario est arrêté à 60 appels d'outils ou 15 minutes, et noté sur les critères atteints
(REQ-10).

Usage :
  python3 scripts/eval/scenario_bench.py --agent scripted
  python3 scripts/eval/scenario_bench.py --agent claude [--model claude-opus-5-5] [--scenario prises]
  python3 scripts/eval/scenario_bench.py --agent scripted --previous ancien/rapport.json
Sortie : <--out>/rapport.json et <--out>/rapport.md (par défaut target/eval-scenarios/).
"""
import argparse
import datetime
import json
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time
import uuid

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

from mcp_agent import PROTOCOL, Mcp, Stop, api_tools, claude_loop, mcp_to_blocks, tool_name  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCENARIOS = ROOT / "tests" / "eval" / "scenarios"
SCHEMA = SCENARIOS / "scenario.schema.json"
MAX_TOOL_CALLS = 60
MAX_SECONDS = 15 * 60
REGRESSION_POINTS = 20

# Outils toujours donnés à l'agent Claude : découverte des commandes, lecture du projet,
# propositions. Les commandes modifiantes ne s'appellent que dans les étapes d'une proposition.
BASE_TOOLS = [
    "command.list",
    "command.describe",
    "project.describe",
    "level.list",
    "view.render",
    "proposal.create",
    "proposal.preview",
    "proposal.apply",
    "proposal.discard",
]


# --- Scénarios -----------------------------------------------------------------------------


def load_schema():
    return json.loads(SCHEMA.read_text(encoding="utf-8"))


def validate(scenario, schema=None):
    """Erreurs de validation d'un scénario contre scenario.schema.json (liste vide si valide)."""
    import jsonschema

    v = jsonschema.Draft202012Validator(schema or load_schema())
    return [f"{'/'.join(map(str, e.path)) or '.'} : {e.message}" for e in v.iter_errors(scenario)]


def scenario_dirs(only=None):
    dirs = sorted(p for p in SCENARIOS.iterdir() if (p / "scenario.json").exists())
    if only:
        dirs = [d for d in dirs if d.name in only]
    return dirs


# --- Variables -----------------------------------------------------------------------------

VAR = re.compile(r"\$\{([a-z0-9_:.-]+)\}")


def stable_uuid(name):
    """Identifiant stable d'un nom (`${uuid:mur-sud}`) : les étapes d'une proposition peuvent
    s'y référer avant que l'objet existe."""
    return str(uuid.uuid5(uuid.NAMESPACE_URL, f"plancraft-eval:{name}"))


def resolve(value, env):
    """Remplace `${nom}` par la variable (valeur entière si la chaîne n'est que la variable)."""
    if isinstance(value, str):
        def lookup(name):
            if name.startswith("uuid:"):
                return stable_uuid(name[5:])
            if name not in env:
                raise KeyError(f"variable inconnue : {name}")
            return env[name]

        m = VAR.fullmatch(value)
        if m:
            return lookup(m.group(1))
        return VAR.sub(lambda m: str(lookup(m.group(1))), value)
    if isinstance(value, list):
        return [resolve(v, env) for v in value]
    if isinstance(value, dict):
        return {k: resolve(v, env) for k, v in value.items()}
    return value


def select(value, path):
    """Valeur au chemin pointé (`levels.0.rooms`, `*` aplatit une liste)."""
    if not path:
        return value
    items = [value]
    flat = False
    for part in path.split("."):
        out = []
        for v in items:
            if part == "*":
                out.extend(v if isinstance(v, list) else [])
                continue
            if isinstance(v, list):
                if part.isdigit():
                    if int(part) < len(v):
                        out.append(v[int(part)])
                else:
                    out.extend(x.get(part) for x in v if isinstance(x, dict) and part in x)
            elif isinstance(v, dict) and part in v:
                out.append(v[part])
        if part == "*":
            flat = True
        items = out
    if flat:
        return items
    return items[0] if items else None


def matches(item, where):
    for field, want in where.items():
        got = select(item, field)
        if isinstance(want, dict):
            if not compare(got, want["op"], want.get("value"), want.get("tolerance", 0)):
                return False
        elif isinstance(want, list):
            if got not in want:
                return False
        elif got != want:
            return False
    return True


def aggregate(value, agg):
    if agg is None:
        return value
    items = value if isinstance(value, list) else ([] if value is None else [value])
    name, _, field = agg.partition(":")
    vals = [select(i, field) for i in items] if field else items
    if name == "count":
        return len(items)
    if name == "distinct":
        return len({json.dumps(v, sort_keys=True) for v in vals if v is not None})
    if name == "longest":
        return max((len(v) for v in vals if isinstance(v, list)), default=0)
    nums = [v for v in vals if isinstance(v, (int, float))]
    if name == "sum":
        return sum(nums)
    if name == "min":
        return min(nums) if nums else None
    if name == "max":
        return max(nums) if nums else None
    raise ValueError(f"agrégat inconnu : {agg}")


def compare(got, op, want, tolerance=0):
    if op == "exists":
        return got is not None
    if op == "ne":
        return got != want
    if got is None:
        return False
    if op == "eq":
        return got == want
    if op == "approx":
        return abs(got - want) <= tolerance
    if op == "between":
        return want[0] <= got <= want[1]
    if op == "ge":
        return got >= want
    if op == "le":
        return got <= want
    if op == "gt":
        return got > want
    if op == "lt":
        return got < want
    if op == "contains":
        return want in got
    raise ValueError(f"opérateur inconnu : {op}")


# --- Critères ------------------------------------------------------------------------------


def pdf_text(path):
    """Texte d'un PDF par `pdftotext` (poppler) : le PDF doit être lisible."""
    exe = shutil.which("pdftotext")
    if not exe:
        raise RuntimeError("pdftotext absent (paquet poppler-utils)")
    return subprocess.run([exe, "-layout", str(path), "-"], capture_output=True, text=True, check=True).stdout


def with_doc(input, env):
    """Entrée d'une lecture, `doc` du scénario par défaut."""
    return resolve({"doc": "${doc}", **(input or {})}, env)


def evaluate(criterion, read, env, commands):
    """Calcule un critère par une commande de lecture du registre.

    `read(name, input)` appelle la commande et rend sa sortie ; `commands` = noms publiés par le
    serveur (`command.list`), pour basculer sur `fallback` quand la commande manque.
    Rend `{id, passed, value, command}` (et `error` si la commande échoue)."""
    c = criterion
    if c["command"] not in commands and "fallback" in c:
        c = {**c["fallback"], "id": criterion["id"], "label": criterion.get("label", "")}
    out = {"id": c["id"], "command": c["command"]}
    try:
        if "foreach" in c:
            f = c["foreach"]
            found = select(read(f["command"], with_doc(f.get("input"), env)), f["select"]) or []
            if "where" in f:
                found = [i for i in found if matches(i, resolve(f["where"], env))]
            ids = [select(i, f["id"]) for i in found] if "id" in f else found
            raw = [read(c["command"], with_doc(c.get("input"), {**env, f.get("as", "item"): i})) for i in ids]
        else:
            raw = read(c["command"], with_doc(c.get("input"), env))
        value = select(raw, c.get("select"))
        if c.get("transform") == "pdf_text":
            value = pdf_text(value)
        if "where" in c:
            value = [i for i in (value or []) if matches(i, resolve(c["where"], env))]
        value = aggregate(value, c.get("agg"))
        out["value"] = value if not isinstance(value, str) or len(value) < 200 else value[:200] + "…"
        out["passed"] = bool(compare(value, c["op"], c.get("value"), c.get("tolerance", 0)))
    except Exception as e:  # critère non calculable : non atteint
        out["passed"] = False
        out["error"] = str(e)
    return out


def score(criteria):
    """Note de 0 à 100 : part des critères réussis (REQ-07)."""
    if not criteria:
        return 0
    return round(100 * sum(1 for c in criteria if c["passed"]) / len(criteria))


# --- Porte des outils ----------------------------------------------------------------------


class Gate:
    """Porte unique des appels d'outils d'un agent : journal, limites (REQ-10) et passage
    obligé par les propositions (REQ-06)."""

    def __init__(self, mcp, kinds, doc, max_calls=MAX_TOOL_CALLS, max_seconds=MAX_SECONDS, clock=time.monotonic):
        self.mcp = mcp
        self.kinds = kinds
        self.doc = doc
        self.max_calls = max_calls
        self.max_seconds = max_seconds
        self.clock = clock
        self.started = clock()
        self.log = []
        self.stopped = None

    def call(self, name, args):
        """Résultat MCP brut d'un appel d'outil ; lève `Stop` à la limite."""
        if len(self.log) >= self.max_calls:
            self.stopped = f"arrêt : {self.max_calls} appels d'outils atteints"
            raise Stop(self.stopped)
        if self.clock() - self.started > self.max_seconds:
            self.stopped = f"arrêt : {self.max_seconds // 60} minutes dépassées"
            raise Stop(self.stopped)
        args = dict(args)
        if name not in self.kinds:
            result = {"isError": True, "structuredContent": {"error": {"code": "unknown_tool"}}}
        elif self.kinds[name] == "write":
            result = {
                "isError": True,
                "structuredContent": {
                    "error": {
                        "code": "proposal_required",
                        "message": "Modification refusée hors proposition : passer par proposal.create puis proposal.apply.",
                    }
                },
            }
        else:
            args.setdefault("doc", self.doc)
            if name == "proposal.apply":
                # Banc sans utilisateur : l'accord est donné par le banc, choix par défaut.
                args.setdefault("confirm", "auto")
            result = self.mcp.tool(name, args)
        self.log.append({"tool": name, "error": bool(result.get("isError"))})
        return result

    def ok(self, name, args):
        r = self.call(name, args)
        if r.get("isError"):
            raise RuntimeError(f"{name} : {json.dumps(r.get('structuredContent'), ensure_ascii=False)}")
        return r.get("structuredContent")


# --- Agent témoin --------------------------------------------------------------------------


def point_in(poly, p):
    x, y = p
    inside = False
    for i in range(len(poly)):
        (x1, y1), (x2, y2) = poly[i], poly[i - 1]
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            inside = not inside
    return inside


def scripted_agent(gate, script, env):
    """Joue `scripted.json` : propositions (`propose`), lectures (`tool`) et repérage d'une
    pièce par un point (`find_room`). `save` garde une valeur de la sortie dans une variable ;
    `when` / `unless` jouent une étape seulement si le serveur publie (ou non) une commande."""
    for step in script["steps"]:
        # Étape conditionnelle : selon que le serveur publie une commande (stories en cours).
        if "when" in step and step["when"] not in gate.kinds:
            continue
        if "unless" in step and step["unless"] in gate.kinds:
            continue
        if "propose" in step:
            steps = resolve(step["steps"], env)
            created = gate.ok("proposal.create", {"title": step["propose"], "steps": steps})
            gate.ok("proposal.apply", {"proposal_id": created["proposal_id"]})
            out = created
        elif "find_room" in step:
            rooms = gate.ok("room.list", resolve(step.get("input", {}), env))["rooms"]
            p = resolve(step["find_room"], env)
            found = [r["room_id"] for r in rooms if point_in(r["polygon"][0], p)]
            if not found:
                raise RuntimeError(f"aucune pièce au point {p}")
            env[step["as"]] = found[0]
            continue
        else:
            out = gate.ok(step["tool"], resolve(step.get("input", {}), env))
        for var, path in step.get("save", {}).items():
            env[var] = select(out, path)
    return "script joué"


# --- Agent Claude --------------------------------------------------------------------------


def claude_agent(gate, scenario, env, listed, model, effort):
    names = [n for n in BASE_TOOLS + scenario.get("tools", []) if n in listed]
    names = list(dict.fromkeys(names))
    tools = api_tools(listed, names)
    by_api_name = {tool_name(n): n for n in names}
    system = (
        "Tu pilotes le logiciel de plans PlanCraft par ses outils MCP. Tu travailles seul, sans "
        "pouvoir poser de question : fais des choix raisonnables et note-les dans ton bilan. "
        "Toute modification passe par une proposition : proposal.create avec la suite des "
        "commandes modifiantes (schémas par command.describe), puis proposal.apply. Les "
        "identifiants créés dans une proposition sont gardés à l'application ; une étape peut "
        "fixer à l'avance l'identifiant d'un objet (champ *_id optionnel) pour que les étapes "
        f"suivantes s'y réfèrent. Au plus {gate.max_calls} appels d'outils."
    )
    instructions = resolve(scenario["instructions"], env)

    def run_tool(api_name, args):
        name = by_api_name.get(api_name)
        if name is None:
            return "outil inconnu", True
        r = gate.call(name, args)
        return mcp_to_blocks(r), bool(r.get("isError"))

    content = [{"type": "text", "text": instructions}]
    return claude_loop(model, system, content, tools, run_tool, max_turns=gate.max_calls + 10, effort=effort)


# --- Banc ----------------------------------------------------------------------------------


def run_scenario(args, sdir):
    scenario = json.loads((sdir / "scenario.json").read_text(encoding="utf-8"))
    errors = validate(scenario)
    if errors:
        raise ValueError("scénario invalide : " + " ; ".join(errors))
    limits = scenario.get("limits", {})
    with tempfile.TemporaryDirectory() as tmp:
        mcp = Mcp(args.cli, pathlib.Path(tmp) / "data", "plancraft-banc-scenarios")
        try:
            listed = {t["name"]: t for t in mcp.call("tools/list")["tools"]}
            kinds = {n: (t.get("_meta") or {}).get("plancraft/kind", "read") for n, t in listed.items()}
            start = scenario["start"]
            doc = mcp.ok("project.new", {"name": scenario["title"], **start.get("project", {})})["doc"]
            env = {"doc": doc, "tmp": tmp}
            env["level"] = mcp.ok("level.list", {"doc": doc})["levels"][0]["level_id"]
            # Projet de départ : étapes jouées directement par le banc, hors agent.
            for step in start.get("setup", []):
                out = mcp.ok(step["command"], resolve({"doc": doc, **step.get("input", {})}, env))
                for var, path in step.get("save", {}).items():
                    env[var] = select(out, path)
            gate = Gate(
                mcp,
                kinds,
                doc,
                max_calls=min(limits.get("max_tool_calls", MAX_TOOL_CALLS), MAX_TOOL_CALLS),
                max_seconds=min(limits.get("max_seconds", MAX_SECONDS), MAX_SECONDS),
            )
            started = time.time()
            try:
                if args.agent == "scripted":
                    script = json.loads((sdir / "scripted.json").read_text(encoding="utf-8"))
                    agent = {"summary": scripted_agent(gate, script, dict(env))}
                else:
                    agent = claude_agent(gate, scenario, env, listed, args.model, args.effort)
            except Stop as e:
                agent = {"summary": str(e)}
            except Exception as e:  # l'agent a échoué : les critères disent ce qui est atteint
                agent = {"summary": f"erreur : {e}"}
            commands = set(listed)
            criteria = [evaluate(c, lambda n, i: mcp.ok(n, i), env, commands) for c in scenario["criteria"]]
            return {
                "scenario": scenario["id"],
                "title": scenario["title"],
                "score": score(criteria),
                "seconds": round(time.time() - started, 1),
                "tool_calls": len(gate.log),
                "tool_errors": sum(1 for e in gate.log if e["error"]),
                "stopped": gate.stopped,
                "agent": agent,
                "tools": [e["tool"] for e in gate.log],
                "criteria": criteria,
                "protocol": protocol_report(mcp.requests),
            }
        finally:
            mcp.close()


def protocol_report(requests):
    """Résumé du journal des requêtes MCP (REQ-05)."""
    return {
        "requests": len(requests),
        "versions": sorted({r["protocol"] for r in requests}),
        "methods": sorted({r["method"] for r in requests}),
    }


def regressions(report, previous):
    """Scénarios dont la note baisse de plus de 20 points depuis le rapport précédent (REQ-09)."""
    if not previous:
        return []
    before = {s["scenario"]: s.get("score") for s in previous.get("scenarios", [])}
    out = []
    for s in report["scenarios"]:
        old = before.get(s["scenario"])
        if old is not None and s.get("score") is not None and old - s["score"] > REGRESSION_POINTS:
            out.append({"scenario": s["scenario"], "before": old, "after": s["score"]})
    return out


def markdown(report):
    lines = []
    for r in report.get("regressions", []):
        lines.append(f"**Régression** : {r['scenario']} passe de {r['before']} à {r['after']}.")
    if lines:
        lines.append("")
    lines += [
        f"# Banc des scénarios — agent {report['agent']}",
        "",
        f"{report['date']} · modèle : {report.get('model') or '—'} · MCP {PROTOCOL} · "
        f"moyenne : {report['mean']}",
        "",
        "| Scénario | Note | Critères | Appels | Erreurs d'outil | Durée (s) | Remarque |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for s in report["scenarios"]:
        if "error" in s:
            lines.append(f"| {s['scenario']} | 0 | — | — | — | — | {s['error']} |")
            continue
        ok = sum(1 for c in s["criteria"] if c["passed"])
        missed = ", ".join(c["id"] for c in s["criteria"] if not c["passed"])
        note = s["stopped"] or (f"manqués : {missed}" if missed else "")
        lines.append(
            f"| {s['scenario']} | {s['score']} | {ok}/{len(s['criteria'])} | {s['tool_calls']} | "
            f"{s['tool_errors']} | {s['seconds']} | {note} |"
        )
    return "\n".join(lines) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description="Banc d'évaluation du pilotage IA (S13.7)")
    ap.add_argument("--agent", choices=["claude", "scripted"], default="scripted")
    ap.add_argument("--cli", default=str(ROOT / "target" / "release" / "plancraft-cli"))
    ap.add_argument("--scenario", action="append", help="scénario à lancer (tous par défaut)")
    ap.add_argument("--model", default="claude-opus-5-5")
    ap.add_argument("--effort", default="high", choices=["low", "medium", "high", "xhigh", "max"])
    ap.add_argument("--previous", help="rapport.json de la nuit précédente (comparaison)")
    ap.add_argument("--out", default=str(ROOT / "target" / "eval-scenarios"))
    args = ap.parse_args(argv)
    report = {
        "agent": args.agent,
        "model": args.model if args.agent == "claude" else None,
        "date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "protocol": PROTOCOL,
        "scenarios": [],
    }
    for d in scenario_dirs(args.scenario):
        print(f"{d.name}…", file=sys.stderr)
        try:
            report["scenarios"].append(run_scenario(args, d))
        except Exception as e:  # un scénario en échec n'arrête pas le banc
            report["scenarios"].append({"scenario": d.name, "score": 0, "error": str(e)})
    scores = [s["score"] for s in report["scenarios"]]
    report["mean"] = round(sum(scores) / len(scores)) if scores else 0
    previous = None
    if args.previous and pathlib.Path(args.previous).exists():
        previous = json.loads(pathlib.Path(args.previous).read_text(encoding="utf-8"))
        if previous.get("agent") != report["agent"]:
            previous = None
    report["regressions"] = regressions(report, previous)
    out = pathlib.Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    (out / "rapport.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (out / "rapport.md").write_text(markdown(report), encoding="utf-8")
    print(markdown(report))
    # Le témoin doit tout réussir : il vérifie la chaîne. La note de l'agent Claude ne fait
    # jamais échouer le job (nuit seulement, suivi par le rapport).
    if args.agent == "scripted" and any(s["score"] < 100 for s in report["scenarios"]):
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
