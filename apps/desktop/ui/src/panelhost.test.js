// S24.2 : hôte de panneaux déclarés et appel générique, pilotés avec un moteur factice.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend, api } from "./lib/api.js";
import { appState, fakeBackend, declaredPanels, defaultLayout } from "./fixtures.js";
import { PANELS, loader } from "../../../shared/ui/panels/registry.js";
import { panelsOf, close, open, showsInspector } from "../../../shared/ui/panels/layout.js";
import panelsData from "../../../../data/ui/panels.json";

let backend;
beforeEach(() => {
  backend = fakeBackend(appState());
  setBackend(backend);
});

describe("hôte de panneaux (S24.2)", () => {
  it("REQ-08 : un onglet par panneau déclaré dans l'emplacement droit", async () => {
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-slot=right]")).toBeTruthy());
    const tabs = [...container.querySelectorAll("[data-panel-tab]")].map((e) => e.dataset.panelTab);
    expect(tabs).toEqual(["outline", "inspector", "library", "journal"]);
    expect(container.querySelector("[data-panel-tab=outline] .pick").getAttribute("aria-selected")).toBe("true");
    await waitFor(() => expect(container.querySelector("[data-panel-id=library] [aria-label]")).toBeTruthy());
  });

  it("REQ-08 : cliquer un onglet montre son panneau seul", async () => {
    // Le moteur factice garde la disposition reçue, comme l'application.
    const state = appState();
    backend = fakeBackend(state);
    const call = backend.call;
    backend.call = (name, args) => {
      if (args?.command === "ui.layout.set") state.layout = args.args;
      return call(name, args);
    };
    setBackend(backend);
    const { container } = render(App, { panel: "side" });
    const visible = () => [...container.querySelectorAll("[data-panel-id]:not([hidden])")].map((e) => e.dataset.panelId);
    await waitFor(() => expect(visible()).toEqual(["outline"]));
    for (const id of ["library", "journal", "inspector"]) {
      await fireEvent.click(container.querySelector(`[data-panel-tab=${id}] .pick`));
      await waitFor(() => expect(visible()).toEqual([id]));
    }
  });

  it("flèches, Début et Fin passent d'un onglet à l'autre", async () => {
    const state = appState();
    backend = fakeBackend(state);
    const call = backend.call;
    backend.call = (name, args) => {
      if (args?.command === "ui.layout.set") state.layout = args.args;
      return call(name, args);
    };
    setBackend(backend);
    const { container } = render(App, { panel: "side" });
    const tab = (id) => container.querySelector(`[data-panel-tab=${id}] [role=tab]`);
    await waitFor(() => expect(tab("inspector")).toBeTruthy());
    for (const [key, id] of [["ArrowRight", "inspector"], ["End", "journal"], ["ArrowRight", "outline"], ["ArrowLeft", "journal"], ["Home", "outline"]]) {
      await fireEvent.keyDown(container.querySelector("[role=tab][aria-selected=true]"), { key });
      await waitFor(() => expect(tab(id).getAttribute("aria-selected")).toBe("true"));
      expect(document.activeElement).toBe(tab(id));
      expect(container.querySelector(`#${tab(id).getAttribute("aria-controls")}`).hidden).toBe(false);
    }
  });

  it("deux flèches rapides avancent de deux onglets, avant que la disposition soit relue", async () => {
    const { container } = render(App, { panel: "side" });
    const tab = (id) => container.querySelector(`[data-panel-tab=${id}] [role=tab]`);
    await waitFor(() => expect(tab("inspector")).toBeTruthy());
    tab("outline").focus();
    // Le moteur factice ne rend pas la nouvelle disposition : l'onglet actif ne change pas.
    await fireEvent.keyDown(document.activeElement, { key: "ArrowRight" });
    await fireEvent.keyDown(document.activeElement, { key: "ArrowRight" });
    expect(document.activeElement).toBe(tab("library"));
    const sets = backend.calls.filter(([c, a]) => c === "ui_call" && a.command === "ui.layout.set");
    expect(sets.map(([, a]) => a.args.active.right)).toEqual(["inspector", "library"]);
  });

  it("choisir un objet ramène l'inspecteur depuis Bibliothèque ou Journal, pas après une création", () => {
    const shown = declaredPanels().filter((p) => ["inspector", "library", "outline"].includes(p.id));
    const none = appState({ selection_count: 0, inspector: null });
    const one = appState();
    expect(showsInspector(none, one, "library", shown)).toBe(true);
    expect(showsInspector(none, one, "outline", shown)).toBe(false);
    expect(showsInspector(one, one, "library", shown)).toBe(false);
    expect(showsInspector(one, none, "library", shown)).toBe(false);
    expect(showsInspector(null, one, "library", shown)).toBe(false);
    expect(showsInspector(none, one, "library", [])).toBe(false);
    // Maj+clic : l'objet s'ajoute à la sélection, la Bibliothèque reste.
    expect(showsInspector(one, appState({ selection_count: 2 }), "library", shown)).toBe(false);
    expect(showsInspector(none, appState({ selection_count: 3 }), "library", shown)).toBe(true);
    const placed = { ...one, status: { ...one.status, history_len: 5, history_applied: 5 } };
    expect(showsInspector(none, placed, "library", shown)).toBe(false);
    const drawing = { ...one, status: { ...one.status, tool: "place" } };
    expect(showsInspector(none, drawing, "library", shown)).toBe(false);
  });

  it("onglet actif masqué par le mode : le premier panneau visible prend sa place", async () => {
    const s = appState();
    s.layout = { ...defaultLayout(), active: { right: "elec" } };
    setBackend((backend = fakeBackend(s)));
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-panel-id=outline]:not([hidden])")).toBeTruthy());
  });

  it("REQ-09 : fermer le Journal enregistre la disposition par ui.layout.set", async () => {
    const s = appState();
    s.layout = { ...defaultLayout(), active: { right: "journal" } };
    setBackend((backend = fakeBackend(s)));
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-panel-close=journal]")).toBeTruthy());
    // S24.25/REQ-07 : un seul bouton « fermer », sur l'onglet actif.
    expect(container.querySelectorAll("[data-panel-close]")).toHaveLength(1);
    await fireEvent.click(container.querySelector("[data-panel-close=journal]"));
    const set = backend.calls.find(([c, a]) => c === "ui_call" && a.command === "ui.layout.set");
    expect(set[1].args.slots.right).toEqual(["outline", "inspector", "library"]);
  });

  it("rouvre un panneau fermé par le menu Panneaux", async () => {
    const s = appState();
    s.layout = close(defaultLayout(), "library");
    setBackend((backend = fakeBackend(s)));
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-panels-menu]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-panels-menu]"));
    await fireEvent.click(container.querySelector("[data-panel-open=library]"));
    const set = backend.calls.find(([c, a]) => c === "ui_call" && a.command === "ui.layout.set");
    expect(set[1].args.slots.right).toEqual(["outline", "inspector", "journal", "library"]);
    expect(set[1].args.active.right).toBe("library");
  });

  it("REQ-11 : un panneau inconnu de la disposition est ignoré", () => {
    const layout = { slots: { right: ["ancien-panneau", "inspector"] }, active: {} };
    expect(panelsOf("right", declaredPanels(), layout).map((p) => p.id)).toEqual(["inspector"]);
  });

  it("REQ-03 : chaque panneau déclaré a son composant", () => {
    for (const p of panelsData.panels) expect(loader(p.component), p.id).toBeTypeOf("function");
    expect(loader("foo")).toBeNull();
    expect(Object.keys(PANELS).sort()).toEqual(panelsData.panels.map((p) => p.component).sort());
  });

  it("déplace un panneau vers un autre emplacement", () => {
    const l = open(defaultLayout(), "journal", "bottom");
    expect(l.slots.right).toEqual(["outline", "inspector", "library"]);
    expect(l.slots.bottom).toEqual(["journal"]);
    expect(l.active.bottom).toBe("journal");
  });

  it("REQ-04 : api.call passe par ui_call", async () => {
    await api.call("level.list", {});
    expect(backend.calls.at(-1)).toEqual(["ui_call", { command: "level.list", args: {} }]);
  });
});
