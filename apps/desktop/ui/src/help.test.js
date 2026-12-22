// S25.4 : panneau Aide et touche F1, avec un moteur factice qui répond à help.topic et help.search.
import { describe, it, expect } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import HelpPanel from "../../../shared/ui/help/HelpPanel.svelte";
import { INDEX, isGuideUrl, focusedPanel, linkTarget, visit, back } from "../../../shared/ui/help/help.js";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

const t = (k) => k;
const PAGES = {
  "guide.index": { title: "Guide utilisateur", html: '<p><a href="help:guide.walls">Murs</a></p><p class="help-online"><a href="https://plancraft.ptitetete.org/guide/">En ligne</a></p>' },
  "guide.walls": { title: "Tracer des murs", html: "<p>Outil Mur.</p>" },
  "guide.sheets": { title: "Mettre en page", html: "<p>Feuilles.</p>" },
};

function setup(over = {}) {
  const state = appState(over);
  const base = fakeBackend(state);
  const backend = {
    ...base,
    call: async (cmd, args) => {
      base.calls.push([cmd, args]);
      if (cmd === "ui_call" && args.command === "help.topic") {
        const p = PAGES[args.args.id];
        if (!p) throw { code: "help_not_found", message: "Page absente" };
        return { help_id: args.args.id, language: args.args.language ?? "fr", url: "https://plancraft.ptitetete.org/guide/", ...p };
      }
      if (cmd === "ui_call" && args.command === "help.search") {
        return { results: [{ help_id: "guide.sheets", title: "Mettre en page", score: 3 }] };
      }
      if (cmd === "ui_open_url") return null;
      return base.call(cmd, args);
    },
  };
  setBackend(backend);
  return { state, backend };
}
const asked = (backend, command) =>
  backend.calls.filter(([c, a]) => c === "ui_call" && a.command === command).map(([, a]) => a.args);

describe("aide contextuelle : fonctions pures (S25.4)", () => {
  it("panneau qui a le focus, sinon la zone de la fenêtre (REQ-02)", () => {
    document.body.innerHTML = '<div data-panel-id="sheets"><input id="x" /></div><input id="y" />';
    expect(focusedPanel(document.getElementById("x"), "side")).toBe("sheets");
    expect(focusedPanel(document.getElementById("y"), "toolbar")).toBe("toolbar");
    expect(focusedPanel(null)).toBe(null);
  });
  it("liens : interne, guide en ligne, autre ignoré (REQ-08)", () => {
    expect(linkTarget("help:guide.walls#outil")).toEqual({ help: "guide.walls" });
    expect(linkTarget("https://plancraft.ptitetete.org/guide/walls/")).toEqual({ url: "https://plancraft.ptitetete.org/guide/walls/" });
    expect(linkTarget("https://exemple.org/")).toBe(null);
    expect(linkTarget("help:")).toBe(null);
    expect(isGuideUrl("https://plancraft.ptitetete.org.evil/")).toBe(false);
  });
  it("historique : pas de doublon, retour", () => {
    let h = visit([], INDEX);
    h = visit(h, INDEX);
    h = visit(h, "guide.walls");
    expect(h).toEqual([INDEX, "guide.walls"]);
    expect(back(h)).toEqual({ history: [INDEX], id: INDEX });
    expect(back([INDEX]).id).toBe(null);
  });
});

describe("panneau Aide (S25.4)", () => {
  it("ouvre le sommaire dans la langue de l'interface, suit un lien et revient (REQ-03, REQ-04)", async () => {
    const { state, backend } = setup();
    const { container } = render(HelpPanel, { state, t });
    await waitFor(() => expect(container.textContent).toContain("Murs"));
    expect(asked(backend, "help.topic")[0]).toEqual({ id: INDEX, language: state.lang });
    await fireEvent.click(container.querySelector('a[href="help:guide.walls"]'));
    await waitFor(() => expect(container.textContent).toContain("Outil Mur."));
    const backBtn = container.querySelector("[data-help-back]");
    expect(backBtn.disabled).toBe(false);
    await fireEvent.click(backBtn);
    await waitFor(() => expect(container.textContent).toContain("Murs"));
  });

  it("F1 : ouvre la page demandée par le moteur (REQ-02)", async () => {
    const { state, backend } = setup({ help: { help_id: "guide.sheets", topic: "panel:sheets", seq: 1 } });
    const { container } = render(HelpPanel, { state, t });
    await waitFor(() => expect(container.textContent).toContain("Feuilles."));
    expect(asked(backend, "help.topic")[0].id).toBe("guide.sheets");
  });

  it("recherche, puis lien en ligne ouvert par le système (REQ-05, REQ-08)", async () => {
    const { state, backend } = setup();
    const { container } = render(HelpPanel, { state, t });
    await waitFor(() => expect(container.textContent).toContain("Murs"));
    const input = container.querySelector("[data-help-search]");
    await fireEvent.input(input, { target: { value: "feuille" } });
    await fireEvent.submit(input.closest("form"));
    await waitFor(() => expect(container.querySelector('[data-help-result="guide.sheets"]')).toBeTruthy());
    expect(asked(backend, "help.search")[0].text).toBe("feuille");
    await fireEvent.click(container.querySelector('[data-help-result="guide.sheets"]'));
    await waitFor(() => expect(container.textContent).toContain("Feuilles."));
    await fireEvent.click(container.querySelector("[data-help-home]"));
    await waitFor(() => expect(container.textContent).toContain("En ligne"));
    await fireEvent.click(container.querySelector(".help-online a"));
    expect(backend.calls).toContainEqual(["ui_open_url", { url: "https://plancraft.ptitetete.org/guide/" }]);
  });
});
