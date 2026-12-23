// S24.3 : barre des onglets de vues, pilotée avec un moteur factice.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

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
