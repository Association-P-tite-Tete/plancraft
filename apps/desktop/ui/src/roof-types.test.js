// S15.10 : choix du type de lucarne ou de fenêtre de toit par petits dessins.
import { describe, it, expect, vi } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import InspectorPanel from "./panels/InspectorPanel.svelte";
import { setBackend } from "./lib/api.js";
import { appState } from "./fixtures.js";
import { showsInspector } from "../../../shared/ui/panels/layout.js";
import { changes } from "../../../shared/ui/roof/roof.js";
import RoofTypes from "../../../shared/ui/roof/RoofTypes.svelte";

const type = (field, value, prefix, icon) => ({ [field]: value, name_key: `${prefix}-${value}`, icon });
const TYPES = {
  dormers: ["gable", "hip", "shed", "reverse"].map((k) => type("kind", k, "dormer-kind", `dormer-${k}`)),
  placements: ["roof", "wall", "hanging"].map((k) => ({
    ...type("placement", k, "dormer-placement", `dormer-on-${k}`),
    ...(k === "wall" && { action_key: "dormer-placement-wall-action" }),
  })),
  windows: ["pivot", "top_hung", "fixed"].map((k) => type("operation", k, "roof-window-operation", `roof-window-${k.replace("_", "-")}`)),
};

async function mount(command, values = {}) {
  const set = vi.fn();
  const { container } = render(RoofTypes, { command, values, set, t: (k) => k, call: async () => TYPES });
  await waitFor(() => expect(container.querySelector("[data-roof-types]")).toBeTruthy());
  const radios = (field) => [...container.querySelectorAll(`[data-type-group=${field}] [role=radio]`)];
  return { container, set, radios };
}

describe("types par petits dessins (S15.10)", () => {
  it("montre un dessin et un nom par type rendu par la commande (REQ-02, REQ-04, REQ-11)", async () => {
    const { container, radios } = await mount("dormer.create", { kind: "hip" });
    expect(radios("kind").map((r) => r.dataset.type)).toEqual(["gable", "hip", "shed", "reverse"]);
    expect(radios("placement").map((r) => r.dataset.type)).toEqual(["roof", "wall", "hanging"]);
    for (const r of container.querySelectorAll("[role=radio]")) {
      expect(r.querySelector("svg:not([data-fallback])")).toBeTruthy();
      expect(r.textContent.trim()).toMatch(/^dormer-(kind|placement)-/);
    }
    expect(container.querySelectorAll("[role=radiogroup][aria-label]").length).toBe(2);
    expect(radios("kind").map((r) => r.getAttribute("aria-checked"))).toEqual(["false", "true", "false", "false"]);
    expect(radios("placement")[0].getAttribute("aria-checked")).toBe("true");
  });

  it("garde les dimensions tapées et rend la pente d'office (REQ-02)", () => {
    const item = (value, width_mm, height_mm) => ({ value, size: { width_mm, height_mm } });
    const kinds = { field: "kind", items: [item("gable", 1200, 1000), item("shed", 1800, 900)] };
    const values = { kind: "gable", width_mm: 1500, height_mm: 1000, slope_deg: 50 };
    expect(changes("dormer.create", kinds, "shed", values)).toEqual([
      ["kind", "shed"],
      ["height_mm", 900],
      ["slope_deg", null],
    ]);
    expect(changes("dormer.update", kinds, "shed", values)).toEqual([["kind", "shed"]]);
    // Hauteur laissée vide : elle suit la fenêtre, la forme ne l'écrit pas.
    expect(changes("dormer.create", kinds, "shed", { kind: "gable", width_mm: 1200 })).toEqual([
      ["kind", "shed"],
      ["width_mm", 1800],
    ]);
  });

  it("lucarne posée : l'aplomb du mur est un bouton, pas un état coché (REQ-04)", async () => {
    const { container, set, radios } = await mount("dormer.update", { kind: "gable", placement: "roof" });
    expect(radios("placement").map((r) => r.dataset.type)).toEqual(["roof", "hanging"]);
    const action = container.querySelector("[data-type-action=wall]");
    expect(action.textContent.trim()).toBe("dormer-placement-wall-action");
    await fireEvent.click(action);
    expect(set.mock.calls).toEqual([["placement", "wall"]]);
  });

  it("choisit au clic", async () => {
    const { set, radios } = await mount("roof_window.update", { operation: "fixed" });
    await fireEvent.click(radios("operation")[1]);
    expect(set.mock.calls).toEqual([["operation", "top_hung"]]);
  });

  it("parcourt aux flèches sans rien changer, Entrée choisit (REQ-10)", async () => {
    const { set, radios } = await mount("dormer.create", { kind: "gable" });
    const kinds = radios("kind");
    expect(kinds.map((r) => r.tabIndex)).toEqual([0, -1, -1, -1]);
    kinds[0].focus();
    const outer = vi.fn();
    document.addEventListener("keydown", outer);
    await fireEvent.keyDown(kinds[0], { key: "ArrowRight" });
    expect(document.activeElement).toBe(kinds[1]);
    await fireEvent.keyDown(kinds[1], { key: "End" });
    expect(document.activeElement).toBe(kinds[3]);
    await fireEvent.keyDown(kinds[3], { key: "ArrowRight" });
    expect(document.activeElement).toBe(kinds[0]);
    document.removeEventListener("keydown", outer);
    expect(outer).not.toHaveBeenCalled();
    expect(set).not.toHaveBeenCalled();
    await fireEvent.keyDown(kinds[0], { key: "ArrowRight" });
    // Entrée sur un bouton : clic du navigateur.
    await fireEvent.click(document.activeElement);
    expect(set.mock.calls).toEqual([["kind", "hip"]]);
  });

  it("rien pour une autre commande", async () => {
    const { container } = render(RoofTypes, { command: "wall.create", t: (k) => k, set: () => {}, call: async () => TYPES });
    await new Promise((r) => setTimeout(r, 0));
    expect(container.querySelector("[data-roof-types]")).toBeNull();
  });

  const bar = { tool: "dormer", command: "dormer.create", fields: [{ name: "kind", value: "hip" }] };
  const withBar = (command_bar) => {
    const s = appState();
    return { ...s, status: { ...s.status, command_bar } };
  };

  it("inspecteur : les dessins de l'outil actif règlent la pose, largeur de départ comprise", async () => {
    const calls = [];
    const types = { ...TYPES, dormers: TYPES.dormers.map((x) => ({ ...x, width_mm: 1800, height_mm: 900 })) };
    setBackend({
      call: async (cmd, args) => {
        calls.push([cmd, args]);
        return args?.command === "roof_opening.types" ? types : {};
      },
      listen: async () => () => {},
    });
    const { container } = render(InspectorPanel, { state: withBar(bar), t: (k) => k, run: (p) => p });
    await waitFor(() => expect(container.querySelector("[data-type=shed]")).toBeTruthy());
    expect(container.querySelector("[data-type=hip]").getAttribute("aria-checked")).toBe("true");
    await fireEvent.click(container.querySelector("[data-type=shed]"));
    await waitFor(() => expect(calls.filter(([c]) => c === "ui_set_tool_param").length).toBe(2));
    expect(calls.filter(([c]) => c === "ui_set_tool_param").map(([, a]) => [a.name, a.value])).toEqual([
      ["kind", "shed"],
      ["width_mm", 1800],
    ]);
  });

  it("inspecteur : les dessins changent le type de l'objet choisi, sans répéter le champ (REQ-08)", async () => {
    const calls = [];
    setBackend({
      call: async (cmd, args) => {
        calls.push([cmd, args]);
        return args?.command === "roof_opening.types" ? TYPES : {};
      },
      listen: async () => () => {},
    });
    const field = (name, kind, value) => ({ name, kind, value, choices: [], description: name });
    const inspector = {
      object_id: "d1",
      category: "dormer",
      command: "dormer.update",
      fields: [field("kind", "text", "gable"), field("placement", "text", "roof"), field("width_mm", "number", 1200)],
    };
    const state = { ...withBar(null), inspector, selection_count: 1 };
    const { container } = render(InspectorPanel, { state, t: (k) => k, run: (p) => p });
    await waitFor(() => expect(container.querySelector("[data-type=hip]")).toBeTruthy());
    expect(container.querySelector("[data-type=gable]").getAttribute("aria-checked")).toBe("true");
    expect([...container.querySelectorAll("[data-field]")].map((x) => x.dataset.field)).toEqual(["width_mm"]);
    await fireEvent.click(container.querySelector("[data-type=hip]"));
    const sent = calls.filter(([c]) => c === "ui_set_property").map(([, a]) => [a.name ?? a.field, a.value]);
    expect(sent).toEqual([["kind", "hip"]]);
    expect(container.querySelector("[data-first-only]")).toBeNull();
    const two = render(InspectorPanel, { state: { ...state, selection_count: 2 }, t: (k) => k, run: (p) => p });
    expect(two.container.querySelector("[data-first-only]").textContent).toBe("inspector-first-only");
  });

  it("dit pourquoi une ouverture sortie de son pan refuse ses réglages (ticket 719)", () => {
    const state = withBar(null);
    const show = (undrawn) => {
      state.levels = { ...state.levels, roof: { notices: [], undrawn } };
      return render(InspectorPanel, { state: { ...state }, t: (k) => k, run: (p) => p }).container.querySelector("[data-undrawn]");
    };
    expect(show("window").textContent).toBe("levels-undrawn-window");
    expect(show("dormer").textContent).toBe("levels-undrawn-dormer");
    expect(show(null)).toBeNull();
  });

  it("propose l'autre emprise du toit choisi (ticket 726)", async () => {
    const calls = [];
    setBackend({ call: async (cmd, args) => void calls.push([cmd, args]), listen: async () => () => {} });
    const state = withBar(null);
    state.levels = { ...state.levels, roof: { notices: [], choices: [{ roof_id: "R1", key: "follow", wall_ids: ["W1", "W2"] }] } };
    const { container } = render(InspectorPanel, { state, t: (k) => k, run: (p) => p });
    const box = container.querySelector("[data-roof-choice=follow]");
    expect(box.textContent).toContain("levels-choice-roof-follow");
    await fireEvent.click(box.querySelector("button"));
    expect(calls.filter(([, a]) => a?.command === "roof.update")).toEqual([["ui_call", { command: "roof.update", args: { roof_id: "R1", wall_ids: ["W1", "W2"] } }]]);
  });

  it("choisir l'outil montre l'inspecteur, une seule fois (REQ-02)", () => {
    const shown = [{ id: "inspector" }, { id: "rooms" }];
    const [off, on] = [withBar(null), withBar(bar)];
    expect(showsInspector(off, on, "rooms", shown)).toBe(true);
    expect(showsInspector(off, on, "inspector", shown)).toBe(false);
    expect(showsInspector(on, withBar(bar), "rooms", shown)).toBe(false);
    expect(showsInspector(off, on, "rooms", [{ id: "rooms" }])).toBe(false);
  });
});
