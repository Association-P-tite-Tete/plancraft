// S24.14 : panneau Matériaux, piloté par un moteur factice qui répond à `ui_call`.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import Materials from "../../../shared/ui/panels/materials/Materials.svelte";
import { groups, m2, current } from "../../../shared/ui/panels/materials/materials.js";

const M = (material_id, name, family, origin, color = "#aa8866") => ({ material_id, name, family, origin, color, roughness: 0.5, license: { spdx: "CC0-1.0", author: "PlanCraft", source_url: "" } });
const LIST = {
  families: [
    { family: "paint", name: "Peintures" },
    { family: "tile", name: "Carrelage et faïence" },
    { family: "flooring", name: "Revêtements de sol" },
  ],
  materials: [
    M("tile", "Carrelage", "tile", "builtin"),
    M("wood-flooring", "Parquet", "flooring", "builtin"),
    M("p1", "Enduit ocre", "paint", "project"),
    M("p2", "Carreau ciment", "tile", "project"),
  ],
};
const t = (k, p = {}) => (k === "material-panel-area" ? `${p.area} m²` : k);

function engine(over = {}) {
  const calls = [];
  let tool = { tool: "select", params: {} };
  const replies = {
    "material.list": () => LIST,
    "material.areas": () => ({ materials: [{ material_id: "wood-flooring", area_m2: 12.345, faces: 1 }, { material_id: "p1", area_m2: 3, faces: 2 }] }),
    "tool.get": () => tool,
    "tool.set": (a) => (tool = { tool: a.tool, params: a.params ?? {} }),
    "material.create": () => ({ material_id: "p3" }),
    ...over,
  };
  const call = async (command, args = {}) => {
    calls.push([command, args]);
    return replies[command]?.(args) ?? {};
  };
  const reads = ["material.list", "material.areas", "tool.get"];
  return { calls, call, writes: () => calls.filter(([c]) => !reads.includes(c)), setTool: (t2) => (tool = t2) };
}

const ready = (c) => waitFor(() => expect(c.querySelectorAll("[data-material]").length).toBeGreaterThan(0));

describe("calculs du panneau (materials.js)", () => {
  it("REQ-01 : projet puis bibliothèque, par famille", () => {
    const g = groups(LIST);
    expect(g.map((x) => `${x.origin}:${x.family}`)).toEqual(["project:paint", "project:tile", "builtin:tile", "builtin:flooring"]);
  });
  it("REQ-02 : au moins 2 caractères, nom ou famille", () => {
    expect(groups(LIST, "c").length).toBe(4);
    const ids = groups(LIST, "car").flatMap((g) => g.materials.map((m) => m.material_id));
    expect(ids.sort()).toEqual(["p2", "tile"]);
    expect(groups(LIST, "faience").flatMap((g) => g.materials.map((m) => m.material_id)).sort()).toEqual(["p2", "tile"]);
  });
  it("REQ-08 : m² à deux décimales", () => {
    expect(m2(12.345, "fr")).toBe("12,35");
    expect(current({ tool: "brush", params: { material_id: "tile" } })).toBe("tile");
    expect(current({ tool: "select", params: {} })).toBeNull();
  });
});

describe("panneau Matériaux (S24.14)", () => {
  let e;
  beforeEach(() => (e = engine()));

  it("REQ-01, REQ-08 : groupes, pastilles et surfaces", async () => {
    const { container } = render(Materials, { call: e.call, t, lang: "fr" });
    await waitFor(() => expect(container.querySelector("[data-material=wood-flooring] [data-area]")).toBeTruthy());
    const groupsShown = [...container.querySelectorAll("[data-material-group]")].map((h) => `${h.dataset.materialGroup}:${h.dataset.family}`);
    expect(groupsShown).toEqual(["project:paint", "project:tile", "builtin:tile", "builtin:flooring"]);
    expect(container.querySelector("[data-material=wood-flooring] [data-area]").textContent).toBe("12,35 m²");
    expect(container.querySelector("[data-material=p1] .swatch").style.background).toBeTruthy();
  });

  it("REQ-02 : « car » ne garde que les carrelages", async () => {
    const { container } = render(Materials, { call: e.call, t, lang: "fr" });
    await ready(container);
    await fireEvent.input(container.querySelector("[data-material-search]"), { target: { value: "car" } });
    await waitFor(() => expect([...container.querySelectorAll("[data-material]")].map((l) => l.dataset.material).sort()).toEqual(["p2", "tile"]));
  });

  it("REQ-03 : choisir un matériau active le Pinceau avec lui", async () => {
    const { container } = render(Materials, { call: e.call, t, lang: "fr" });
    await ready(container);
    await fireEvent.click(container.querySelector("[data-material=wood-flooring] button"));
    await waitFor(() => expect(e.writes()).toEqual([["tool.set", { tool: "brush", params: { material_id: "wood-flooring" } }]]));
    await waitFor(() => expect(container.querySelector("[data-material=wood-flooring]").getAttribute("aria-current")).toBe("true"));
  });

  it("REQ-05 : matériau rendu par la Pipette surligné", async () => {
    e.setTool({ tool: "brush", params: { material_id: "p1" } });
    const { container } = render(Materials, { call: e.call, t, lang: "fr" });
    await waitFor(() => expect(container.querySelector("[data-material=p1]")?.getAttribute("aria-current")).toBe("true"));
    await fireEvent.click(container.querySelector("[data-material-eyedropper]"));
    await waitFor(() => expect(e.writes().at(-1)).toEqual(["tool.set", { tool: "eyedropper" }]));
  });

  it("REQ-06 : Nouveau matériau → material.create et liste relue", async () => {
    const { container } = render(Materials, { call: e.call, t, lang: "fr" });
    await ready(container);
    await fireEvent.click(container.querySelector("[data-material-add]"));
    await fireEvent.input(container.querySelector("[data-new-name]"), { target: { value: "Enduit ocre" } });
    const n = e.calls.filter(([c]) => c === "material.list").length;
    await fireEvent.click(container.querySelector("[data-new-ok]"));
    await waitFor(() => expect(e.writes()).toEqual([["material.create", { name: "Enduit ocre", family: "paint", color: "#c8b89a" }]]));
    await waitFor(() => expect(e.calls.filter(([c]) => c === "material.list").length).toBeGreaterThan(n));
  });

  it("REQ-07 : Retirer active le Pinceau sans matériau", async () => {
    const { container } = render(Materials, { call: e.call, t, lang: "fr" });
    await ready(container);
    await fireEvent.click(container.querySelector("[data-material-remove]"));
    await waitFor(() => expect(e.writes()).toEqual([["tool.set", { tool: "brush", params: { material_id: null } }]]));
  });

  it("liste vide du projet et recherche sans résultat", async () => {
    e = engine({ "material.list": () => ({ families: LIST.families, materials: [LIST.materials[0]] }) });
    const { container } = render(Materials, { call: e.call, t, lang: "fr" });
    await ready(container);
    expect(container.querySelector("[data-material-empty]")).toBeTruthy();
    await fireEvent.input(container.querySelector("[data-material-search]"), { target: { value: "zzz" } });
    await waitFor(() => expect(container.querySelector("[data-material-none]")).toBeTruthy());
  });
});
