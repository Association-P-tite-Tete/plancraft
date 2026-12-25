// S24.6 : panneau Niveaux et calques, piloté par un moteur factice qui répond à `ui_call`.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import Levels from "../../../shared/ui/levels/LevelsPanel.svelte";
import { propose, parseLength, parseElevation, sortDesc, ghostChoice, meters } from "../../../shared/ui/levels/levels.js";

const L = (level_id, name, kind, elevation, storey_height = 2700, floor_thickness = 200, clear_height = 2500) => ({
  level_id, name, kind, elevation, storey_height, floor_thickness, clear_height, underground: elevation < 0,
});
const LEVELS = [L("C", "Cave", "cellar", -2500), L("RDC", "RDC", "ground_floor", 0), L("R1", "R+1", "storey", 2800, 2700, 200, 2500)];
const LAYERS = [
  { layer_id: "LW", name: "Murs", color: "#333333", locked: false, object_count: 12, hidden_in: [] },
  { layer_id: "LD", name: "Cotes", color: "#0055ff", locked: false, object_count: 3, hidden_in: [] },
  { layer_id: "LF", name: "Mobilier", color: null, locked: true, object_count: 0, hidden_in: ["plan"] },
];
const t = (k, p = {}) => (Object.keys(p).length ? `${k} ${JSON.stringify(p)}` : k);

function engine(over = {}) {
  const calls = [];
  const replies = {
    "level.list": () => ({ levels: LEVELS }),
    "layer.list": () => ({ layers: LAYERS }),
    "view.get": () => ({ ghost: null }),
    "selection.get": () => ({ object_ids: ["a", "b", "c", "d"] }),
    ...over,
  };
  const call = async (command, args = {}) => {
    calls.push([command, args]);
    const r = replies[command];
    if (typeof r === "function") return r(args);
    return {};
  };
  return { calls, call, writes: () => calls.filter(([c]) => !["level.list", "layer.list", "view.get", "selection.get"].includes(c)) };
}

const mount = (e, props = {}) => render(Levels, { call: e.call, t, lang: "fr", active: "R1", ...props });
const ready = (c) => waitFor(() => expect(c.querySelectorAll("[data-level]").length).toBe(3));

describe("calculs du panneau (levels.js)", () => {
  it("REQ-03 : altitude proposée au-dessus = altitude + sous plafond + plancher", () => {
    expect(propose(LEVELS[2], "above").elevation).toBe(5500);
    expect(propose(LEVELS[1], "below")).toMatchObject({ elevation: -2700, kind: "basement" });
  });
  it("REQ-12 : longueurs saisies", () => {
    expect(parseLength("2,60")).toBe(2600);
    expect(parseLength("2.6 m")).toBe(2600);
    expect(parseLength("260cm")).toBe(2600);
    expect(parseLength("-2")).toBeNull();
    expect(parseLength("abc")).toBeNull();
    expect(parseLength("0")).toBeNull();
    expect(parseElevation("-2,5")).toBe(-2500);
    expect(parseElevation("0")).toBe(0);
    expect(meters(2600, "fr")).toBe("2,60");
  });
  it("REQ-01 : du plus haut au plus bas ; REQ-08 : fantôme lu dans la vue", () => {
    expect(sortDesc(LEVELS).map((l) => l.name)).toEqual(["R+1", "RDC", "Cave"]);
    expect(ghostChoice({ ghost: "RDC" }, LEVELS, "R1")).toBe("below");
    expect(ghostChoice({ ghost: null }, LEVELS, "R1")).toBe("none");
  });
});

describe("panneau Niveaux (S24.6)", () => {
  let e;
  beforeEach(() => (e = engine()));

  it("REQ-01 : trois lignes, R+1 en haut, valeurs en m", async () => {
    const { container } = mount(e);
    await ready(container);
    const rows = [...container.querySelectorAll("[data-level]")];
    expect(rows.map((r) => r.dataset.levelName)).toEqual(["R+1", "RDC", "Cave"]);
    expect(rows[0].querySelector("[data-field=elevation]").textContent.trim()).toBe("2,80");
    expect(rows[0].querySelector("[data-field=clear_height]").textContent.trim()).toBe("2,50");
  });

  it("S24.23/REQ-01, REQ-02 : la toiture en tête du panneau, absente sans toit", async () => {
    const picked = [];
    const { container } = mount(e, { roof: { available: true, shown: true }, setLevel: (id) => picked.push(id) });
    await ready(container);
    const roof = container.querySelector("[data-pick=roof]");
    expect(container.querySelector(".levels tbody tr").contains(roof)).toBe(true);
    expect(container.querySelectorAll("tr.active")).toHaveLength(1);
    expect(roof.closest("tr").classList.contains("active")).toBe(true);
    await fireEvent.click(roof);
    expect(picked).toEqual(["roof"]);
    const none = mount(e, { roof: { available: false, shown: false } });
    await ready(none.container);
    expect(none.container.querySelector("[data-pick=roof]")).toBeNull();
  });

  it("REQ-02 : clic sur un niveau → niveau actif", async () => {
    const picked = [];
    const { container } = mount(e, { setLevel: (id) => picked.push(id) });
    await ready(container);
    await fireEvent.click(container.querySelector("[data-pick=RDC]"));
    expect(picked).toEqual(["RDC"]);
  });

  it("REQ-03 : ajouter au-dessus de R+1 propose 5,50 et crée", async () => {
    const { container } = mount(e);
    await ready(container);
    await fireEvent.click(container.querySelector("[data-level-add=above]"));
    expect(container.querySelector("[data-new-elevation]").value).toBe("5,50");
    await fireEvent.input(container.querySelector("[data-new-name]"), { target: { value: "Combles" } });
    await fireEvent.click(container.querySelector("[data-new-ok]"));
    await waitFor(() => expect(e.writes()).toHaveLength(1));
    expect(e.writes()[0]).toEqual(["level.create", { name: "Combles", kind: "storey", elevation: 5500, storey_height: 2700, floor_thickness: 200 }]);
  });

  it("REQ-04, REQ-05 : hauteur changée en 2,60, avec la case de propagation", async () => {
    const { container } = mount(e);
    await ready(container);
    const cell = container.querySelector("[data-level=RDC] [data-field=storey_height] button");
    await fireEvent.dblClick(cell);
    const input = container.querySelector("[data-edit=storey_height]");
    await fireEvent.input(input, { target: { value: "2,60" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(e.writes()).toHaveLength(1));
    expect(e.writes()[0]).toEqual(["level.update", { level_id: "RDC", storey_height: 2600, propagate: true }]);
    await fireEvent.click(container.querySelector("[data-propagate]"));
    await fireEvent.dblClick(container.querySelector("[data-level=RDC] [data-field=storey_height] button"));
    const again = container.querySelector("[data-edit=storey_height]");
    await fireEvent.input(again, { target: { value: "2,70" } });
    await fireEvent.keyDown(again, { key: "Enter" });
    await waitFor(() => expect(e.writes()).toHaveLength(2));
    expect(e.writes()[1][1].propagate).toBe(false);
  });

  it("REQ-04 : renommer n'envoie que le nom ; Échap annule", async () => {
    const { container } = mount(e);
    await ready(container);
    await fireEvent.dblClick(container.querySelector("[data-pick=RDC]"));
    let input = container.querySelector("[data-edit=name]");
    await fireEvent.input(input, { target: { value: "Rez" } });
    await fireEvent.keyDown(input, { key: "Escape" });
    expect(container.querySelector("[data-edit=name]")).toBeNull();
    await fireEvent.dblClick(container.querySelector("[data-pick=RDC]"));
    input = container.querySelector("[data-edit=name]");
    await fireEvent.input(input, { target: { value: "Rez" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(e.writes()).toEqual([["level.update", { level_id: "RDC", name: "Rez" }]]));
  });

  it("REQ-12 : « -2 » et « abc » refusés sans appel", async () => {
    const { container } = mount(e);
    await ready(container);
    for (const text of ["-2", "abc"]) {
      await fireEvent.dblClick(container.querySelector("[data-level=RDC] [data-field=floor_thickness] button"));
      const input = container.querySelector("[data-edit=floor_thickness]");
      await fireEvent.input(input, { target: { value: text } });
      await fireEvent.keyDown(input, { key: "Enter" });
      expect(container.querySelector("[data-edit=floor_thickness]").getAttribute("aria-invalid")).toBe("true");
      await fireEvent.keyDown(container.querySelector("[data-edit=floor_thickness]"), { key: "Escape" });
    }
    expect(e.writes()).toEqual([]);
  });

  it("REQ-06 : niveau occupé → confirmation avec le nombre d'objets ; annuler n'envoie rien", async () => {
    e = engine({
      "level.delete": (a) => {
        if (a.force) return {};
        throw { code: "level_not_empty", message: "Le niveau « R+1 » contient 12 objet(s) : confirmez la suppression." };
      },
    });
    const { container } = mount(e);
    await ready(container);
    await fireEvent.click(container.querySelector("[data-level-delete=R1]"));
    await waitFor(() => expect(container.querySelector("[data-level-confirm]").textContent).toContain("12 objet"));
    await fireEvent.click(container.querySelector("[data-confirm-cancel]"));
    expect(e.writes().filter(([, a]) => a.force)).toEqual([]);
    await fireEvent.click(container.querySelector("[data-level-delete=R1]"));
    await waitFor(() => expect(container.querySelector("[data-confirm-ok]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-confirm-ok]"));
    await waitFor(() => expect(e.writes().at(-1)).toEqual(["level.delete", { level_id: "R1", force: true }]));
  });

  it("REQ-07 : seul niveau → message traduit de level.delete", async () => {
    e = engine({
      "level.list": () => ({ levels: [LEVELS[1]] }),
      "level.delete": () => {
        throw { code: "last_level", message: "Le niveau « RDC » est le seul du projet : il ne peut pas être supprimé." };
      },
    });
    const { container } = mount(e, { active: "RDC" });
    await waitFor(() => expect(container.querySelector("[data-level-delete=RDC]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-level-delete=RDC]"));
    await waitFor(() => expect(container.querySelector("[role=alert]").textContent).toContain("seul du projet"));
  });

  it("REQ-08 : « dessous » sur R+1 → fantôme RDC dans la vue plan", async () => {
    const { container } = mount(e);
    await ready(container);
    await fireEvent.click(container.querySelector("[data-ghost-choice=below]"));
    await waitFor(() => expect(e.writes()).toEqual([["view.set_ghost_level", { view_id: "plan", ghost_level_id: "RDC" }]]));
    await fireEvent.click(container.querySelector("[data-ghost-choice=none]"));
    await waitFor(() => expect(e.writes().at(-1)).toEqual(["view.set_ghost_level", { view_id: "plan", ghost_level_id: null }]));
  });

  it("REQ-13 : relu quand l'état de l'application change", async () => {
    const { container, rerender } = mount(e, { stamp: 1 });
    await ready(container);
    const n = e.calls.filter(([c]) => c === "level.list").length;
    await rerender({ stamp: 2 });
    await waitFor(() => expect(e.calls.filter(([c]) => c === "level.list").length).toBeGreaterThan(n));
  });
});

describe("onglet Calques (S24.6)", () => {
  let e;
  beforeEach(() => (e = engine()));
  const layersTab = async (container) => {
    await ready(container);
    await fireEvent.click(container.querySelector("[data-levels-tab=layers]"));
    await waitFor(() => expect(container.querySelectorAll("[data-layer]").length).toBe(3));
  };

  it("REQ-09 : couleur, nombre, cases", async () => {
    const { container } = mount(e);
    await layersTab(container);
    const rows = [...container.querySelectorAll("[data-layer]")];
    expect(rows.map((r) => r.querySelector("[data-count]").textContent)).toEqual(["12", "3", "0"]);
    expect(rows[2].querySelector("[data-layer-visible]").checked).toBe(false);
    expect(rows[2].querySelector("[data-layer-locked]").checked).toBe(true);
  });

  it("REQ-10 : décocher la visibilité de Cotes", async () => {
    const { container } = mount(e);
    await layersTab(container);
    await fireEvent.click(container.querySelector("[data-layer=LD] [data-layer-visible]"));
    await waitFor(() => expect(e.writes()).toEqual([["layer.update", { layer_id: "LD", visibility: { plan: false } }]]));
    await fireEvent.click(container.querySelector("[data-layer=LD] [data-layer-locked]"));
    await waitFor(() => expect(e.writes().at(-1)).toEqual(["layer.update", { layer_id: "LD", locked: true }]));
  });

  it("REQ-11 : 4 objets sélectionnés rangés sur Mobilier en un appel", async () => {
    const { container } = mount(e);
    await layersTab(container);
    await fireEvent.drop(container.querySelector("[data-layer=LF]"));
    await waitFor(() => expect(e.writes()).toEqual([["object.set_layer", { layer_id: "LF", object_ids: ["a", "b", "c", "d"] }]]));
  });
});
