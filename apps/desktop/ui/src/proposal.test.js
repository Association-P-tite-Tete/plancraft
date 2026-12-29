// S14.13 : bandeau de proposition et champ de demande.
import { describe, expect, it } from "vitest";
import { fireEvent, render, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

const strings = {
  "commandbar-ask": "Demander",
  "commandbar-dictate": "Dicter",
  "proposal-banner-source-agent": "Proposé par un agent connecté",
  "proposal-banner-source-assistant": "Proposé par l'assistant",
  "proposal-banner-conflict": "Objets en conflit : { $count }",
  "proposal-banner-length": "Longueur",
  "inspector-field-width": "Largeur",
  "assistant-help": "Aucun assistant n'est connecté.",
};

const param = (name, text, over = {}) => ({
  name, kind: "number", description: "", value: 0, text, editable: true, choices: [], ...over,
});
const card = (over = {}) => ({
  id: "P1", title: "Cloison et porte", request: null, source: "agent", pending: 1, conflicts: 0,
  steps: [
    { command: "wall.create", params: [param("length", "2,57 m")] },
    { command: "door.place", params: [param("width", "0,83 m"), param("level_id", "Rez-de-chaussée", { editable: false })] },
  ],
  ...over,
});
const READY = { provider: "anthropic", model: "auto", configured: true };
const band = (over = {}) => ({
  height: 190, open: false, busy: false, question: null, error: null, assistant: READY, available: true,
  proposal: null, ...over,
});

function mount(proposal, panel = "commandbar") {
  const state = appState();
  state.strings = { ...state.strings, ...strings };
  state.proposal = proposal;
  const backend = fakeBackend(state);
  const calls = [];
  const call = backend.call;
  backend.call = async (cmd, args) => {
    if (cmd === "ui_state") return call(cmd, args);
    calls.push([cmd, args]);
    return backend.over?.[cmd]?.(args) ?? null;
  };
  let notify = () => {};
  backend.listen = async (_name, handler) => {
    notify = handler;
    return () => {};
  };
  backend.refresh = () => notify({ payload: null });
  setBackend(backend);
  return { ...render(App, { panel }), backend, state, calls };
}

const ready = (c, sel) => waitFor(() => expect(c.querySelector(sel)).toBeTruthy()).then(() => c.querySelector(sel));

describe("proposition en attente (S14.13)", () => {
  it("liste chaque commande et ses paramètres lisibles (REQ-02)", async () => {
    const { container } = mount(band({ proposal: card() }));
    await ready(container, "[data-proposal=P1]");
    const steps = [...container.querySelectorAll("[data-step]")];
    expect(steps.map((s) => s.querySelector("code").textContent)).toEqual(["wall.create", "door.place"]);
    expect(steps[0].querySelector("[data-param=length]").textContent).toMatch(/Longueur\s*2,57 m/);
    expect(steps[1].querySelector("[data-param=width]").textContent).toMatch(/Largeur\s*0,83 m/);
  });

  it("valide au clic et à Entrée, rejette au clic et à Échap (REQ-04, REQ-06)", async () => {
    const { container, calls } = mount(band({ proposal: card() }));
    const el = await ready(container, "[data-proposal=P1]");
    await fireEvent.click(container.querySelector("[data-apply-proposal]"));
    await fireEvent.keyDown(el, { key: "Enter" });
    await fireEvent.keyDown(el, { key: "Enter", repeat: true });
    await fireEvent.click(container.querySelector("[data-discard-proposal]"));
    await fireEvent.keyDown(el, { key: "Escape" });
    await waitFor(() => expect(calls.length).toBe(4));
    expect(calls.map(([c]) => c)).toEqual([
      "ui_apply_proposal", "ui_apply_proposal", "ui_discard_proposal", "ui_discard_proposal",
    ]);
    expect(calls.every(([, a]) => a.id === "P1")).toBe(true);
  });

  it("modifie un paramètre : la valeur saisie part à l'application (REQ-05)", async () => {
    const { container, calls, backend } = mount(band({ proposal: card() }));
    await ready(container, "[data-proposal=P1]");
    expect(container.querySelector("[data-param=length] input")).toBeNull();
    await fireEvent.click(container.querySelector("[data-edit-proposal]"));
    const input = container.querySelector("[data-param=length] input");
    expect(container.querySelector("[data-param=level_id] input")).toBeNull();
    await fireEvent.input(input, { target: { value: "3,00" } });
    await fireEvent.change(input);
    await waitFor(() => expect(calls).toEqual([
      ["ui_revise_proposal", { id: "P1", step: 0, name: "length", value: "3,00" }],
    ]));
    // Refusée : l'ancienne valeur revient, l'erreur s'affiche.
    backend.over = { ui_revise_proposal: () => Promise.reject({ code: "invalid_input", message: "Valeur refusée : abc" }) };
    await fireEvent.input(input, { target: { value: "abc" } });
    await fireEvent.change(input);
    await waitFor(() => expect(container.querySelector("[data-proposal] [role=alert]").textContent).toContain("abc"));
    expect(container.querySelector("[data-param=length] input").value).toBe("2,57 m");
  });

  it("garde la proposition en conflit et le dit (REQ-09)", async () => {
    const { container } = mount(band({ proposal: card({ conflicts: 1 }) }));
    const p = await ready(container, "[data-conflict]");
    expect(p.textContent).toContain("Objets en conflit : 1");
    expect(container.querySelector("[data-apply-proposal]")).toBeTruthy();
  });

  it("même bandeau pour un agent et pour l'assistant, origine indiquée (REQ-12)", async () => {
    const shape = [];
    for (const [source, text] of [["agent", "agent connecté"], ["assistant", "l'assistant"]]) {
      const { container, unmount } = mount(band({ proposal: card({ source }) }));
      const el = await ready(container, "[data-source]");
      expect(el.textContent).toContain(text);
      shape.push([...container.querySelectorAll("[data-proposal] button")].map((b) => b.textContent.trim()));
      unmount();
    }
    expect(shape[0]).toEqual(shape[1]);
  });

  it("ne vole pas le focus pour une proposition venue d'ailleurs", async () => {
    const { container } = mount(band({ proposal: card() }));
    const el = await ready(container, "[data-proposal=P1]");
    expect(document.activeElement).not.toBe(el);
  });
});

describe("demande à l'assistant (S14.13)", () => {
  it("les boutons Demander et Dicter ouvrent le champ", async () => {
    const { container, calls } = mount(band({ height: 0 }));
    await fireEvent.click(await ready(container, "[data-ask-button]"));
    await fireEvent.click(container.querySelector("[data-dictate-button]"));
    await waitFor(() => expect(calls).toEqual([["ui_open_ask", { open: true }], ["ui_open_ask", { open: true }]]));
  });

  it("la dictée remplit le champ, rien ne part avant Entrée (REQ-10)", async () => {
    const { container, calls } = mount(band({ open: true }));
    const input = await ready(container, "[data-ask]");
    await waitFor(() => expect(document.activeElement).toBe(input));
    await fireEvent.click(container.querySelector("[data-dictate-button]"));
    await ready(container, "[data-dictate]");
    await fireEvent.input(input, { target: { value: "ajoute une porte" } });
    await fireEvent.keyDown(input, { key: "Enter", isComposing: true });
    expect(calls.filter(([c]) => c === "ui_ask")).toEqual([]);
    await fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(calls.filter(([c]) => c === "ui_ask")).toEqual([["ui_ask", { text: "ajoute une porte" }]]));
  });

  it("donne le focus à la proposition reçue en réponse", async () => {
    const { container, state, backend } = mount(band({ open: true }));
    const input = await ready(container, "[data-ask]");
    backend.over = { ui_ask: () => { state.proposal = band({ open: true, busy: true }); } };
    await fireEvent.input(input, { target: { value: "ajoute une porte" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    await ready(container, "[data-busy]");
    state.proposal = band({ proposal: card({ source: "assistant" }) });
    backend.refresh();
    const el = await ready(container, "[data-proposal=P1]");
    await waitFor(() => expect(document.activeElement).toBe(el));
  });

  it("montre la question de l'assistant", async () => {
    const { container } = mount(band({ open: true, question: "Quelle longueur ?" }));
    expect((await ready(container, "[data-question]")).textContent).toBe("Quelle longueur ?");
  });

  it("rien de connecté : renvoie au panneau Assistant (REQ-08, S14.25)", async () => {
    const { container, calls } = mount(band({ open: true, assistant: null }));
    expect((await ready(container, "[data-assistant-help]")).textContent).toContain("Aucun assistant");
    expect(container.querySelector("[data-ask]")).toBeNull();
    await fireEvent.click(container.querySelector("[data-connect-ai]"));
    await waitFor(() => expect(calls.at(-1)[1].command).toBe("ui.layout.set"));
    expect(calls.at(-1)[1].args.active.right).toBe("assistant");
  });

  it("Demander ouvre aussi le panneau Assistant tant que rien n'est connecté (S14.25)", async () => {
    for (const [assistant, panel] of [[null, true], [READY, false]]) {
      const { container, calls, unmount } = mount(band({ assistant }));
      await fireEvent.click(await ready(container, "[data-ask-button]"));
      await waitFor(() => expect(calls.some(([c]) => c === "ui_open_ask")).toBe(true));
      await new Promise((r) => setTimeout(r, 20));
      expect(calls.some(([, a]) => a?.command === "ui.layout.set")).toBe(panel);
      unmount();
    }
  });

  it("dans le navigateur, renvoie à l'application de bureau", async () => {
    const { container } = mount(band({ open: true, assistant: null, available: false }), "proposal");
    await ready(container, "[data-assistant-help]");
    expect(container.querySelector("form")).toBeNull();
    expect(container.querySelector(".commandbar")).toBeNull();
  });
});
