// S14.25 : panneau Assistant, piloté avec un moteur factice qui répond aux commandes.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { fireEvent, render, waitFor } from "@testing-library/svelte";
import AssistantPanel from "../../../shared/ui/panels/assistant/AssistantPanel.svelte";
import catalogue from "../../../../data/assistant/providers.json";
import panelData from "../../../../data/ui/panels.json";
import { setBackend } from "./lib/api.js";

const panels = panelData.panels;
const t = (key, params = {}) => [key, ...Object.values(params)].join(" ");

const PROVIDERS = catalogue.providers.map(({ id, name, kind, cost_cents, key_url, pricing_url, billing_url, download_url }) => ({
  id, name, kind, key_url, pricing_url, billing_url, download_url,
  cost_estimate: cost_cents && { min_cents: cost_cents[0], max_cents: cost_cents[1] },
  estimated_on: cost_cents && catalogue.estimated_on,
  available: kind !== "local", configured: false,
}));
const OLLAMA = {
  available: true, configured: true,
  models: [{ id: "petit", tools: false, size_bytes: 4e9 }, { id: "grand", tools: true, size_bytes: 9e9 }],
};

function mount({ status = null, usage = null, available = true, ollama = null, test = { ok: true, model: "m", tools: true } } = {}) {
  const calls = [];
  const app = { lang: "fr", proposal: { assistant: status, available, usage, provider_name: "Mistral" } };
  let task;
  setBackend({
    listen: async () => () => {},
    call: async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === "ui_task_start") {
        task = args.command;
        return { state: "running" };
      }
      if (cmd !== "ui_task_status") return null;
      if (task === "assistant.providers") {
        const providers = PROVIDERS.map((p) => (p.id === "ollama" && ollama ? { ...p, ...ollama } : p));
        return { state: "done", output: { providers } };
      }
      return test.reason
        ? { state: "failed", error: { code: "assistant_failed", message: "brut" }, reason: test.reason }
        : { state: "done", output: test };
    },
  });
  const view = render(AssistantPanel, { state: app, t, run: async (p) => { await p; } });
  const q = (sel) => view.container.querySelector(sel);
  return { ...view, q, calls, sent: (name) => calls.map(([, a]) => a).filter((a) => a?.command === name).map((a) => a.args) };
}
const seen = (q, sel) => waitFor(() => expect(q(sel)).toBeTruthy()).then(() => q(sel));

async function keyStep(options) {
  const v = mount(options);
  await fireEvent.click(await seen(v.q, '[data-way="key"]'));
  await seen(v.q, "[data-provider]");
  return v;
}

// `.body` d'un panneau porte aussi son identifiant : une règle générale du même nom le teinterait.
it("aucune règle générale ne porte le nom d'un panneau", () => {
  const css = readFileSync("src/app.css", "utf8");
  const names = [...css.matchAll(/(?:^|[,}])\s*\.([\w-]+)\s*(?=[,{])/gm)].map((m) => m[1]);
  expect(names).toContain("error");
  expect(panels.map((p) => p.id).filter((id) => names.includes(id))).toEqual([]);
});

describe("panneau Assistant (S14.25)", () => {
  it("propose une clé ou l'ordinateur, sans interroger personne avant un choix", async () => {
    const { q, container, calls } = mount();
    await seen(q, '[data-way="key"]');
    expect([...container.querySelectorAll("[data-way]")].map((b) => b.dataset.way)).toEqual(["key", "local"]);
    expect(calls).toEqual([]);
  });

  it("dit ce qui part, chez qui et à quel coût avant la clé (REQ-12)", async () => {
    const { q, container } = await keyStep();
    expect([...container.querySelectorAll("[data-provider]")].map((l) => l.dataset.provider))
      .toEqual(["mistral", "google", "openai", "anthropic", "custom"]);
    expect(q("[data-key]").value).toBe("");
    expect(q("[data-privacy]").textContent).toContain("assistant-sent Mistral");
    expect(q('[data-provider="mistral"]').textContent).toContain("assistant-cost 5 15");
    expect(q("[data-cost]")).toBeTruthy();
    await fireEvent.click(q('[data-provider="openai"] input'));
    expect(q("[data-privacy]").textContent).toContain("assistant-sent OpenAI");
  });

  it("teste, puis enregistre, et vide la clé", async () => {
    const { q, sent } = await keyStep();
    expect(q("[data-key]").type).toBe("password");
    await fireEvent.input(q("[data-key]"), { target: { value: " cle-de-test " } });
    await fireEvent.submit(q("form"));
    const input = { provider: "mistral", model: "auto", api_key: "cle-de-test" };
    await waitFor(() => expect(sent("assistant.configure")).toEqual([input]));
    expect(sent("assistant.test")).toEqual([input]);
    await waitFor(() => expect(q("[data-key]")).toBeNull());
  });

  it("met le clavier sur le titre à chaque étape, pas à l'ouverture", async () => {
    const { q, unmount } = mount();
    await seen(q, '[data-way="key"]');
    expect(document.activeElement).not.toBe(q("h2"));
    await fireEvent.click(q('[data-way="key"]'));
    await waitFor(() => expect(document.activeElement).toBe(q("h2")));
    await fireEvent.click(q("[data-back]"));
    await waitFor(() => expect(q("[data-way]")).toBeTruthy());
    await waitFor(() => expect(document.activeElement).toBe(q("h2")));
    unmount();
  });

  it("changer de fournisseur efface la clé collée (REQ-06)", async () => {
    const { q } = await keyStep();
    await fireEvent.input(q("[data-key]"), { target: { value: "cle-de-test" } });
    await fireEvent.click(q('[data-provider="google"] input'));
    expect(q("[data-key]").value).toBe("");
  });

  it("nomme la cause et l'action, sans rien enregistrer (REQ-11)", async () => {
    const texts = new Set();
    for (const reason of ["auth", "billing", "network", "model", "context"]) {
      const { q, sent, calls, unmount } = await keyStep({ test: { reason } });
      await fireEvent.input(q("[data-key]"), { target: { value: "cle-de-test" } });
      await fireEvent.submit(q("form"));
      const box = await seen(q, `[data-failure="${reason}"]`);
      expect(box.textContent).toContain(`assistant-fail-${reason}-do`);
      texts.add(box.textContent);
      expect(sent("assistant.configure")).toEqual([]);
      if (reason === "billing") {
        await fireEvent.click(q("[data-billing]"));
        expect(calls.at(-1)).toEqual(["ui_open_url", { url: PROVIDERS[0].billing_url }]);
      }
      unmount();
    }
    expect(texts.size).toBe(5);
  });

  it("autre adresse : envoyée avec sa clé", async () => {
    const { q, sent } = await keyStep();
    await fireEvent.click(q('[data-provider="custom"] input'));
    await fireEvent.input(q("[data-address]"), { target: { value: "https://exemple.org/v1" } });
    await fireEvent.input(q("[data-key]"), { target: { value: "cle-de-test" } });
    await fireEvent.submit(q("form"));
    const input = { provider: "custom", model: "auto", base_url: "https://exemple.org/v1", api_key: "cle-de-test" };
    await waitFor(() => expect(sent("assistant.configure")).toEqual([input]));
    expect(sent("assistant.test")).toEqual([input]);
  });

  it("sur l'ordinateur : modèles installés, sans clé (REQ-03, REQ-04)", async () => {
    const { q, sent } = mount({ ollama: OLLAMA });
    await fireEvent.click(await seen(q, '[data-way="local"]'));
    await seen(q, '[data-model="grand"]');
    expect(q('[data-model="petit"] input').disabled).toBe(true);
    expect(q('[data-model="grand"] input').checked).toBe(true);
    expect(q("[data-key]")).toBeNull();
    expect(q('[data-download="lmstudio"]')).toBeTruthy();
    await waitFor(() => expect(q("[data-connect]").disabled).toBe(false));
    await fireEvent.click(q("[data-connect]"));
    await waitFor(() => expect(sent("assistant.configure")).toEqual([{ provider: "ollama", model: "grand" }]));
  });

  it("aucune IA ouverte : le dit, et rien à connecter", async () => {
    const { q, container } = mount();
    await fireEvent.click(await seen(q, '[data-way="local"]'));
    await waitFor(() => expect(container.textContent).toContain("assistant-local-none"));
    expect(q("[data-connect]").disabled).toBe(true);
  });

  it("connectée : dernière demande, changer, retirer la clé (REQ-14)", async () => {
    const { q, sent } = mount({
      status: { provider: "mistral", model: "auto", configured: true },
      usage: { input_tokens: 1200, output_tokens: 80, cost_cents: 0.2 },
    });
    expect((await seen(q, "[data-connected]")).textContent).toContain("Mistral");
    expect(q("[data-usage]").textContent.replace(/\s/g, " ")).toContain("1 280");
    expect(q("[data-usage]").textContent).toContain("0,2");
    await fireEvent.click(q("[data-forget]"));
    expect(sent("assistant.configure")).toEqual([{ provider: "mistral", api_key: "" }]);
    await fireEvent.click(q("[data-change]"));
    expect(await seen(q, '[data-way="local"]')).toBeTruthy();
  });

  it("dans le navigateur, renvoie à l'application de bureau", async () => {
    const { q } = mount({ available: false });
    expect(await seen(q, "[data-assistant-web]")).toBeTruthy();
  });
});
