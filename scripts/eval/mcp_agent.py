"""Client MCP et boucle d'agent Claude communs aux bancs d'évaluation (S13.1, S13.7).

- `Mcp` : client MCP 2026-07-28 minimal sur stdio (`plancraft-cli mcp`) : une requête JSON-RPC
  par ligne, `_meta` complet à chaque requête (pas de session, pas d'`initialize`). Chaque requête
  est notée dans `requests` (méthode, version du protocole, outil) pour que le banc prouve le
  respect de la spécification (S13.7/REQ-05).
- `claude_loop` : boucle d'outils de l'API Messages ; le banc donne les outils, la consigne et la
  fonction qui exécute un appel d'outil.
"""
import json
import os
import subprocess

PROTOCOL = "2026-07-28"


class Mcp:
    """Client MCP 2026-07-28 minimal sur stdio."""

    def __init__(self, cli, data_dir, client_name="plancraft-banc"):
        env = dict(os.environ, PLANCRAFT_DATA_DIR=str(data_dir))
        self.proc = subprocess.Popen(
            [cli, "mcp"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            env=env,
        )
        self.client_name = client_name
        self.next_id = 0
        self.requests = []

    def call(self, method, params=None):
        self.next_id += 1
        params = dict(params or {})
        params["_meta"] = {
            "io.modelcontextprotocol/protocolVersion": PROTOCOL,
            "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": {"name": self.client_name, "version": "1"},
        }
        msg = {"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params}
        self.requests.append({"method": method, "protocol": PROTOCOL, "name": params.get("name")})
        self.proc.stdin.write(json.dumps(msg) + "\n")
        self.proc.stdin.flush()
        while True:
            line = self.proc.stdout.readline()
            if not line:
                raise RuntimeError("serveur MCP arrêté")
            r = json.loads(line)
            if r.get("id") == self.next_id:
                if "error" in r:
                    raise RuntimeError(f"{method} : {r['error']}")
                return r["result"]

    def tool(self, name, arguments):
        """Résultat brut de `tools/call`."""
        return self.call("tools/call", {"name": name, "arguments": arguments})

    def ok(self, name, arguments):
        r = self.tool(name, arguments)
        if r.get("isError"):
            raise RuntimeError(f"{name} : {json.dumps(r.get('structuredContent'), ensure_ascii=False)}")
        return r.get("structuredContent")

    def close(self):
        self.proc.stdin.close()
        self.proc.wait(timeout=30)


def tool_name(name):
    """Nom d'outil accepté par l'API Messages (`[a-zA-Z0-9_-]`)."""
    return name.replace(".", "__")


def mcp_to_blocks(result):
    """Contenu d'un résultat MCP en blocs de `tool_result` : texte et images."""
    blocks = []
    for c in result.get("content", []):
        if c.get("type") == "image":
            blocks.append(
                {"type": "image", "source": {"type": "base64", "media_type": c["mimeType"], "data": c["data"]}}
            )
        elif c.get("type") == "text":
            blocks.append({"type": "text", "text": c["text"]})
    if not blocks:
        blocks.append({"type": "text", "text": json.dumps(result.get("structuredContent"), ensure_ascii=False)})
    return blocks


def api_tools(listed, names):
    """Outils MCP `names` (dans `listed`, issu de `tools/list`) au format de l'API Messages."""
    tools = []
    for name in names:
        t = listed[name]
        tools.append(
            {
                "name": tool_name(name),
                "description": t.get("description") or t.get("title") or name,
                "input_schema": t["inputSchema"],
            }
        )
    return tools


class Stop(Exception):
    """Arrêt demandé par le banc pendant un appel d'outil (limite atteinte)."""


def claude_loop(model, system, content, tools, run_tool, max_turns, effort):
    """Boucle d'outils de l'API Messages.

    `run_tool(api_name, args)` exécute un appel et rend `(blocs, is_error)` ; elle peut lever
    `Stop` pour arrêter l'agent. Rend `{"summary", "usage"}`.
    """
    import anthropic

    client = anthropic.Anthropic()
    messages = [{"role": "user", "content": content}]
    usage = {"input_tokens": 0, "output_tokens": 0}
    summary = ""
    for _ in range(max_turns):
        response = client.beta.messages.create(
            model=model,
            max_tokens=32000,
            system=system,
            tools=tools,
            messages=messages,
            thinking={"type": "adaptive"},
            output_config={"effort": effort},
            betas=["server-side-fallback-2026-07-01"],
            fallbacks="default",
        )
        usage["input_tokens"] += response.usage.input_tokens
        usage["output_tokens"] += response.usage.output_tokens
        content = list(response.content)
        # Repli côté serveur : ce qui précède le bloc `fallback` vient du modèle qui a refusé.
        kinds = [b.type for b in content]
        if "fallback" in kinds:
            i = kinds.index("fallback")
            content = [b for b in content[:i] if b.type not in ("thinking", "tool_use")] + content[i:]
        if response.stop_reason == "refusal":
            summary = f"refus : {response.stop_details}"
            break
        if response.stop_reason == "pause_turn":
            messages.append({"role": "assistant", "content": content})
            continue
        tool_uses = [b for b in content if b.type == "tool_use"]
        messages.append({"role": "assistant", "content": content})
        if response.stop_reason != "tool_use" or not tool_uses:
            summary = "\n".join(b.text for b in content if b.type == "text")
            break
        results = []
        try:
            for b in tool_uses:
                args = dict(b.input) if isinstance(b.input, dict) else {}
                blocks, is_error = run_tool(b.name, args)
                results.append({"type": "tool_result", "tool_use_id": b.id, "content": blocks, "is_error": is_error})
        except Stop as e:
            summary = str(e)
            break
        messages.append({"role": "user", "content": results})
    else:
        summary = f"arrêt après {max_turns} tours"
    return {"summary": summary, "usage": usage}
