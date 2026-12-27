// S24.3 : barre des onglets de vues, pilotée avec un moteur factice.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import TradeFilter from "../../../shared/ui/views/TradeFilter.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, viewTabs } from "./fixtures.js";

let backend;
beforeEach(() => {
  backend = fakeBackend(appState());
  setBackend(backend);
});

function uiCalls(command) {
  return backend.calls.filter(([c, a]) => c === "ui_call" && a.command === command).map(([, a]) => a.args);
}

describe("onglets de vues (S24.3)", () => {
  it("REQ-01 : un onglet par vue ouverte, le plan en premier, les deux moitiés actives", async () => {
    const { container } = render(App, { panel: "views" });
    await waitFor(() => expect(container.querySelector("[data-view-tabs]")).toBeTruthy());
    const tabs = [...container.querySelectorAll("[data-view-tab]")].map((e) => e.dataset.viewTab);
    expect(tabs).toEqual(["plan", "3d", "S1"]);
    expect(container.querySelector("[data-view-tab=plan]").textContent).toContain("Plan");
    expect(container.querySelector("[data-view-tab=S1]").textContent).toContain("Coupe AA");
    const selected = [...container.querySelectorAll("[data-view-tab] [aria-pressed=true]")].map((e) => e.parentElement.dataset.viewTab);
    expect(selected).toEqual(["plan", "3d"]);
    // Le plan ne se ferme pas.
    expect(container.querySelector("[data-view-close=plan]")).toBeNull();
  });

  it("REQ-02, REQ-05 : activer un onglet l'ouvre, la croix le ferme, par le registre", async () => {
    const { container } = render(App, { panel: "views" });
    await waitFor(() => expect(container.querySelector("[data-view-tab=S1]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-view-tab=S1] .pick"));
    expect(uiCalls("ui.views.open")).toEqual([{ view: { kind: "section", id: "S1" } }]);
    await fireEvent.click(container.querySelector("[data-view-close=S1]"));
    expect(uiCalls("ui.views.close")).toEqual([{ tab_id: "S1" }]);
  });

  it("REQ-07 : le bouton Partager bascule la vue partagée", async () => {
    const { container } = render(App, { panel: "views" });
    await waitFor(() => expect(container.querySelector("[data-view-split]")).toBeTruthy());
    expect(container.querySelector("[data-view-split]").getAttribute("aria-pressed")).toBe("true");
    await fireEvent.click(container.querySelector("[data-view-split]"));
    expect(uiCalls("ui.views.split")).toEqual([{ split: false }]);
  });

  it("propose d'ouvrir la 3D quand elle n'est pas ouverte", async () => {
    const s = appState();
    s.views = { tabs: [{ tab_id: "plan", kind: "plan", title: "Plan", pane: "left" }], split: false, ratio: 0.5, active: { left: "plan" } };
    setBackend((backend = fakeBackend(s)));
    const { container } = render(App, { panel: "views" });
    await waitFor(() => expect(container.querySelector("[data-view-open-3d]")).toBeTruthy());
    expect(container.querySelector("[data-view-split]").disabled).toBe(true);
    await fireEvent.click(container.querySelector("[data-view-open-3d]"));
    expect(uiCalls("ui.views.open")).toEqual([{ view: { kind: "3d" } }]);
  });
});

describe("plan par métier (S24.21)", () => {
  const toggle = (c, id) => c.querySelector(`[data-trade-toggle=${id}]`);
  const sets = () => uiCalls("view.visibility.set").map((a) => a.trades);
  async function band() {
    const { container } = render(App, { panel: "views" });
    await waitFor(() => expect(container.querySelector("[data-trade-filter]")).toBeTruthy());
    return container;
  }

  it("REQ-01, REQ-11 : « Tout » puis six métiers nommés, état dit sans la couleur", async () => {
    const c = await band();
    const names = [...c.querySelectorAll("[data-trade-filter] button")].map((b) => b.textContent.trim());
    expect(names).toEqual(["Tout", "Murs", "Pièces", "Électricité", "Eau", "Aménagement", "Cotes"]);
    expect(toggle(c, "water").getAttribute("aria-pressed")).toBe("false");
    expect(toggle(c, "rooms").getAttribute("aria-pressed")).toBe("true");
    expect(c.querySelector("[data-trade-all]").getAttribute("aria-pressed")).toBe("false");
  });

  it("REQ-02, REQ-03 : un clic bascule un métier, « Tout » les montre tous", async () => {
    const c = await band();
    await fireEvent.click(toggle(c, "electricity"), { detail: 1 });
    await fireEvent.click(toggle(c, "water"), { detail: 1 });
    await fireEvent.click(c.querySelector("[data-trade-all]"));
    expect(sets()).toEqual([
      ["structure", "rooms", "kitchen_bath", "dimensions"],
      ["structure", "rooms", "electricity", "water", "kitchen_bath", "dimensions"],
      ["structure", "rooms", "electricity", "water", "kitchen_bath", "dimensions"],
    ]);
  });

  it("bande inactive quand aucune moitié ne montre le plan", async () => {
    const views = viewTabs();
    views.active.left = "S1";
    const { container, rerender } = render(TradeFilter, { views, t: (k) => k, call: () => {} });
    const states = () => [...container.querySelectorAll("button")].map((b) => b.disabled);
    expect(states()).toEqual(Array(7).fill(true));
    expect(toggle(container, "water").title).toBe("views-trades-idle");
    // Le navigateur dessine toujours le plan.
    await rerender({ views: { ...views, plan_only: true } });
    expect(states()).toEqual(Array(7).fill(false));
  });

  it("REQ-04 : double-clic ou Maj isole le métier avec les murs et les pièces", async () => {
    const c = await band();
    // Second clic du double-clic : sans effet propre.
    await fireEvent.click(toggle(c, "water"), { detail: 2 });
    await fireEvent.dblClick(toggle(c, "water"));
    await fireEvent.click(toggle(c, "dimensions"), { shiftKey: true });
    expect(sets()).toEqual([
      ["structure", "rooms", "water"],
      ["structure", "rooms", "dimensions"],
    ]);
  });
});
