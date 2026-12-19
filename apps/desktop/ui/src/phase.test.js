// S14.12 : légende des phases (REQ-01, REQ-03, REQ-04), état de l'outil (REQ-05) et de l'objet
// sélectionné (REQ-06).
import { describe, it, expect } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, phasesFixture, wallForm } from "./fixtures.js";

function withPhases(phases, over = {}) {
  const s = appState(over);
  s.status = { ...s.status, phases, tool_state: null, ...(over.status ?? {}) };
  return s;
}

describe("légende des phases", () => {
  it("visible si le projet a un objet démoli ou neuf, repliée sinon (REQ-01)", async () => {
    setBackend(fakeBackend(withPhases(phasesFixture())));
    const { container, unmount } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-phase-legend=open]")).toBeTruthy());
    const states = [...container.querySelectorAll("[data-phase-state]")].map((b) => b.dataset.phaseState);
    expect(states).toEqual(["kept", "demolished", "new", "overlay"]);
    expect(container.querySelector("[data-phase-state=demolished]").textContent).toContain("À démolir");
    unmount();

    const allKept = phasesFixture({ shown: false });
    setBackend(fakeBackend(withPhases(allKept)));
    const r = render(App, { panel: "toolbar" });
    await waitFor(() => expect(r.container.querySelector("[data-phase-legend=folded]")).toBeTruthy());
    expect(r.container.querySelector("[data-phase-state]")).toBeNull();
    await fireEvent.click(r.container.querySelector("[data-phase-show]"));
    expect(r.container.querySelector("[data-phase-legend=open]")).toBeTruthy();
  });

  it("dessine chaque état dans le style du projet, contour à l'encre pour le jaune (REQ-02, REQ-03)", async () => {
    const phases = phasesFixture();
    phases.states[2] = { ...phases.states[2], color: "#0000AA" };
    setBackend(fakeBackend(withPhases(phases)));
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-swatch=new]")).toBeTruthy());
    const rect = (s) => container.querySelector(`[data-swatch=${s}] rect`);
    expect(rect("new").getAttribute("stroke")).toBe("#0000AA");
    expect(rect("new").getAttribute("stroke-dasharray")).toBeNull();
    expect(rect("demolished").getAttribute("stroke")).toBe("var(--ink)");
    expect(rect("demolished").getAttribute("stroke-dasharray")).toBe("4 2");
    expect(rect("demolished").getAttribute("fill")).toBe("url(#hatch-demolished)");
    expect(rect("kept").getAttribute("fill")).toBe("none");
  });

  it("un clic sur « À démolir » appelle phase.view avec demolition (REQ-04)", async () => {
    const backend = fakeBackend(withPhases(phasesFixture()));
    setBackend(backend);
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-phase-state=demolished]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-phase-state=demolished]"));
    expect(backend.calls).toContainEqual(["ui_set_view_phase", { phase: "demolition" }]);
    await fireEvent.click(container.querySelector("[data-phase-state=overlay]"));
    expect(backend.calls).toContainEqual(["ui_set_view_phase", { phase: "overlay" }]);
  });

  it("montre l'état que portera l'objet créé par l'outil actif (REQ-05)", async () => {
    const s = withPhases(phasesFixture(), { status: { tool: "wall", tool_state: "new" } });
    setBackend(fakeBackend(s));
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-tool-state=new]")).toBeTruthy());
    expect(container.querySelector("[data-tool-state=new]").textContent).toContain("Objet créé : Neuf");
  });

  it("l'inspecteur montre l'état de l'objet avec le même échantillon (REQ-06)", async () => {
    const s = withPhases(phasesFixture(), { inspector: { ...wallForm, phase: "new" } });
    setBackend(fakeBackend(s));
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-object-phase=new]")).toBeTruthy());
    const p = container.querySelector("[data-object-phase=new]");
    expect(p.textContent).toContain("État : Neuf");
    const rect = p.querySelector("[data-swatch=new] rect");
    expect(rect.getAttribute("stroke")).toBe("#D62828");
    expect(rect.getAttribute("fill")).toBe("#D62828");
    expect(rect.getAttribute("stroke-dasharray")).toBeNull();
  });
});
