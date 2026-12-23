// S24.8 : panneau Tableau, piloté avec un moteur factice qui rend les sorties des commandes
// `elec.*` (REQ-08 à REQ-14).
import { describe, it, expect } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import ElecPanel from "../../../shared/ui/panels/elec/ElecPanel.svelte";
import { svgDiagram, tree, selectedDevices } from "../../../shared/ui/panels/elec/elec.js";
import { setBackend } from "./lib/api.js";
import { appState } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

const strings = {
  "panel-elec-name": "Tableau",
  "panel-elec-place-panel": "Poser un tableau",
  "panel-elec-empty": "Aucun tableau électrique dans le projet.",
  "panel-elec-devices": "{ $count } appareil(s)",
  "panel-elec-moved": "{ $count } appareil(s) retiré(s) de leur ancien circuit.",
  "elec-circuit-usage-sockets": "Prises",
  "elec-circuit-usage-lighting": "Éclairage",
};
const t = translator(strings);

const P = "panel-1";
const RCD = "rcd-1";
const circuit = (n, usage, devices, rcd = RCD) => ({
  circuit_id: `c${n}`,
  panel_id: P,
  number: n,
  usage,
  section_mm2: usage === "lighting" ? 1.5 : 2.5,
  breaker_a: usage === "lighting" ? 16 : 20,
  rcd_id: rcd,
  devices,
  points: devices.length,
  overloaded: false,
});

/** Projet à 1 tableau, 3 circuits ; quatre prises sélectionnées. */
function project(over = {}) {
  return {
    panels: [{ id: P, name: "Tableau 1", equipment: [{ id: RCD, kind: "rcd", sensitivity_ma: 30 }], circuits: [] }],
    circuits: [circuit(1, "lighting", ["l1", "l2"]), circuit(2, "sockets", []), circuit(3, "sockets", ["s9"], null)],
    devices: ["s1", "s2", "s3", "s4", "s9", "l1", "l2"].map((id) => ({ device_id: id, kind: id[0] === "l" ? "ceiling_light" : "socket" })),
    selection: { object_ids: ["s1", "s2", "s3", "s4", "wall-1"] },
    ...over,
  };
}

function backend(p) {
  const calls = [];
  return {
    calls,
    call: async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd !== "ui_call") return null;
      switch (args.command) {
        case "elec.panel.list":
          return { panels: p.panels };
        case "elec.circuit.list":
          return { circuits: p.circuits, unassigned: [] };
        case "elec.list":
          return { symbol_set: "fr", devices: p.devices };
        case "selection.get":
          return p.selection;
        case "elec.circuit.create":
          return { circuit_id: "c4" };
        case "elec.circuit.assign":
          return { assigned: args.args.device_ids, moved_from: [{ device_id: "s9", circuit_id: "c3" }] };
        case "elec.circuit.unassign":
          return { assigned: [], moved_from: [] };
        case "elec.panel.diagram":
          return {
            view_id: P,
            paper_mm: [60, 30],
            diagram: { lines: [{ a: [0, 0], b: [10, -20] }], texts: [{ at: [2, -5], text: "C1", height_mm: 2.5 }], bbox: [-2, -22, 58, 8] },
          };
        default:
          return null;
      }
    },
    listen: async () => () => {},
  };
}

function mount(p) {
  const b = backend(p);
  setBackend(b);
  const runs = [];
  const r = render(ElecPanel, { state: appState(), t, run: (x) => runs.push(x) });
  return { ...r, b, runs };
}

const uiCalls = (b, command) => b.calls.filter(([c, a]) => c === "ui_call" && a.command === command);

describe("panneau Tableau (S24.8)", () => {
  it("REQ-08 : un tableau, 3 circuits avec leurs comptes d'appareils", async () => {
    const { container } = mount(project());
    await waitFor(() => expect(container.querySelectorAll("[data-elec-circuit]").length).toBe(3));
    const counts = [...container.querySelectorAll("[data-elec-count]")].map((e) => e.textContent);
    expect(counts).toEqual(["2 appareil(s)", "0 appareil(s)", "1 appareil(s)"]);
    // Différentiel puis circuits sans différentiel.
    expect([...container.querySelectorAll("[data-elec-rcd]")].map((e) => e.dataset.elecRcd)).toEqual([RCD, ""]);
  });

  it("REQ-09 : choisir « Prises » crée le circuit sans section imposée", async () => {
    const { container, b } = mount(project());
    await waitFor(() => expect(container.querySelector(`[data-elec-new-usage="${P}"]`)).toBeTruthy());
    const select = container.querySelector(`[data-elec-new-usage="${P}"]`);
    select.value = "sockets";
    await fireEvent.change(select);
    await waitFor(() => expect(uiCalls(b, "elec.circuit.create").length).toBe(1));
    expect(uiCalls(b, "elec.circuit.create")[0][1].args).toEqual({ panel_id: P, usage: "sockets" });
  });

  it("REQ-10 : 4 prises sélectionnées déposées sur C3 : un assign avec 4 ids, déplacement signalé", async () => {
    const { container, b } = mount(project());
    await waitFor(() => expect(container.querySelector("[data-elec-circuit=c3]")).toBeTruthy());
    await fireEvent.drop(container.querySelector("[data-elec-circuit=c3]"));
    await waitFor(() => expect(uiCalls(b, "elec.circuit.assign").length).toBe(1));
    expect(uiCalls(b, "elec.circuit.assign")[0][1].args).toEqual({ circuit_id: "c3", device_ids: ["s1", "s2", "s3", "s4"] });
    await waitFor(() => expect(container.querySelector("[role=status]")?.textContent).toContain("1 appareil(s) retiré(s)"));
  });

  it("REQ-11 : retirer une prise de C3 : un unassign avec 1 id", async () => {
    const { container, b } = mount(project());
    await waitFor(() => expect(container.querySelector("[data-elec-circuit=c3] .row")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-elec-circuit=c3] .row"));
    await fireEvent.click(container.querySelector("[data-elec-unassign=s9]"));
    await waitFor(() => expect(uiCalls(b, "elec.circuit.unassign").length).toBe(1));
    expect(uiCalls(b, "elec.circuit.unassign")[0][1].args).toEqual({ device_ids: ["s9"] });
  });

  it("REQ-12 : le schéma est dessiné depuis elec.panel.diagram, y retourné", async () => {
    const { container, b } = mount(project());
    await waitFor(() => expect(container.querySelector(`[data-elec-diagram="${P}"]`)).toBeTruthy());
    await fireEvent.click(container.querySelector(`[data-elec-diagram="${P}"]`));
    await waitFor(() => expect(container.querySelector("[data-elec-svg]")).toBeTruthy());
    expect(uiCalls(b, "elec.panel.diagram")[0][1].args).toEqual({ panel_id: P });
    const line = container.querySelector("[data-elec-svg] line");
    expect(line.getAttribute("y2")).toBe("20");
    expect(container.querySelector("[data-elec-svg] text").textContent).toBe("C1");
  });

  it("REQ-13 : survoler C1 surligne ses appareils, quitter efface", async () => {
    const { container, b } = mount(project());
    await waitFor(() => expect(container.querySelector("[data-elec-circuit=c1]")).toBeTruthy());
    await fireEvent.mouseEnter(container.querySelector("[data-elec-circuit=c1]"));
    expect(b.calls.at(-1)).toEqual(["ui_hover_ids", { ids: ["l1", "l2"] }]);
    await fireEvent.mouseLeave(container.querySelector("[data-elec-circuit=c1]"));
    expect(b.calls.at(-1)).toEqual(["ui_hover_ids", { ids: [] }]);
  });

  it("REQ-14 : sans tableau, bouton « Poser un tableau » qui prend l'outil Tableau", async () => {
    const { container, b } = mount(project({ panels: [], circuits: [] }));
    await waitFor(() => expect(container.querySelector("[data-elec-place-panel]")).toBeTruthy());
    expect(container.querySelector("[data-elec-place-panel]").textContent).toContain("Poser un tableau");
    expect(container.querySelector("[data-elec-circuit]")).toBeNull();
    await fireEvent.click(container.querySelector("[data-elec-place-panel]"));
    expect(b.calls.at(-1)).toEqual(["ui_set_tool", { name: "panel" }]);
  });

  it("fonctions : arbre, sélection filtrée, retournement du schéma", () => {
    const p = project();
    expect(tree(p.panels[0], p.circuits).map((g) => g.circuits.map((c) => c.number))).toEqual([[1, 2], [3]]);
    expect(selectedDevices(p.selection, p.devices)).toEqual(["s1", "s2", "s3", "s4"]);
    const s = svgDiagram({ lines: [], texts: [], bbox: [0, -10, 50, 5] });
    expect(s.viewBox).toBe("0 -5 50 15");
  });
});
