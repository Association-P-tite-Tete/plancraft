// Panneau Objets (S24.22) : arbre, clavier, recherche, œil.
import { cleanup, fireEvent, render, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import OutlinePanel from "../../../shared/ui/outline/OutlinePanel.svelte";
import { objectIds, pathTo, press, rows } from "../../../shared/ui/outline/outline.js";
import { appState, fakeBackend } from "./fixtures.js";
import { setBackend } from "./lib/api.js";

const leaf = (id, label, extra = {}) => ({ id, object_id: id, label, trade: "electricity", count: 0, visible: true, ...extra });
const NODES = [
  {
    id: "electricity", label: "Électricité", trade: "electricity", count: 3, visible: true,
    children: [
      { id: "electricity/sockets", label: "Prises", trade: "electricity", count: 2, visible: true, children: [leaf("A", "Prise ×2 · Séjour", { detail: "C8" }), leaf("B", "Prise · WC")] },
      { id: "electricity/lights", label: "Éclairages", trade: "electricity", count: 1, visible: false, children: [leaf("C", "Applique", { visible: false })] },
    ],
  },
  {
    id: "roof", label: "Toiture", trade: "structure", count: 2, visible: true,
    children: [leaf("R", "Toit", { count: 1, children: [{ ...leaf("D", "Lucarne"), object_id: "R" }] })],
  },
];
const t = (key, args) => (args?.name ? `${key} ${args.name}` : key);

afterEach(cleanup);

/** Panneau relié à un moteur factice ; `calls` : commandes reçues. */
function panel(state = appState()) {
  const calls = [];
  let selected = [];
  setBackend({
    ...fakeBackend(state),
    call: async (cmd, { command, args } = {}) => {
      if (cmd !== "ui_call") return null;
      calls.push([command, args]);
      if (command === "project.tree") return { nodes: args.query === "rien" ? [] : NODES };
      if (command === "selection.set") selected = args.mode === "toggle" ? [...selected, ...args.object_ids] : args.object_ids;
      if (command.startsWith("selection.")) return { object_ids: selected };
      return {};
    },
  });
  const run = vi.fn(async (p) => { await p; });
  const view = render(OutlinePanel, { state, t, run });
  return { ...view, calls, select: (ids) => (selected = ids) };
}
const row = (c, id) => c.querySelector(`[data-outline-row="${id}"]`);

describe("fonctions de l'arbre", () => {
  it("lignes dépliées, chemin d'un objet, objets d'une branche", () => {
    expect(rows(NODES, new Set()).map((r) => r.node.id)).toEqual(["electricity", "roof"]);
    const open = new Set(["electricity", "electricity/sockets"]);
    expect(rows(NODES, open).map((r) => [r.node.id, r.level, r.pos, r.size])).toEqual([
      ["electricity", 1, 1, 2], ["electricity/sockets", 2, 1, 2], ["A", 3, 1, 2], ["B", 3, 2, 2], ["electricity/lights", 2, 2, 2], ["roof", 1, 2, 2],
    ]);
    expect(rows(NODES, new Set(), true)).toHaveLength(9);
    expect(pathTo(NODES, "B")).toEqual(["electricity", "electricity/sockets"]);
    expect(pathTo(NODES, "Z")).toBeNull();
    // Une lucarne n'a pas d'œil : elle suit son toit.
    expect(objectIds(NODES[1])).toEqual(["R"]);
  });

  it("flèches du modèle ARIA (REQ-10)", () => {
    const shut = rows(NODES, new Set());
    expect(press("ArrowRight", shut, 0)).toEqual({ open: "electricity" });
    expect(press("ArrowUp", shut, 0)).toEqual({ at: 0 });
    expect(press("End", shut, 0)).toEqual({ at: 1 });
    const open = rows(NODES, new Set(["electricity"]));
    expect(press("ArrowRight", open, 0)).toEqual({ at: 1 });
    expect(press("ArrowLeft", open, 0)).toEqual({ close: "electricity" });
    expect(press("ArrowLeft", open, 1)).toEqual({ at: 0 });
    // Pendant une recherche, rien ne se replie : la flèche gauche remonte.
    const found = rows(NODES, new Set(), true);
    expect(press("ArrowLeft", found, 1, true)).toEqual({ at: 0 });
    expect(press("ArrowLeft", found, 2, true)).toEqual({ at: 1 });
    expect(press("a", open, 1)).toBeNull();
    expect(press("ArrowDown", [], 0)).toBeNull();
  });
});

describe("panneau Objets", () => {
  it("range par catégorie le niveau actif, par pièce tout le projet", async () => {
    const { container, calls } = panel();
    await waitFor(() => expect(row(container, "electricity")).toBeTruthy());
    const asked = () => calls.filter(([c]) => c === "project.tree").map(([, a]) => a);
    expect(asked()[0]).toMatchObject({ group_by: "category", level_ids: ["L1"], view_id: "plan" });
    await fireEvent.click(container.querySelector("[data-outline-group=room]"));
    await waitFor(() => expect(asked().at(-1).group_by).toBe("room"));
    expect(asked().at(-1).level_ids).toBeUndefined();
    expect(row(container, "electricity").querySelector(".count").textContent).toBe("3");
  });

  it("clavier : déplier, choisir, ajouter à la sélection", async () => {
    const { container, calls } = panel();
    await waitFor(() => expect(container.querySelector("[role=tree]")).toBeTruthy());
    const tree = container.querySelector("[role=tree]");
    for (let i = 0; i < 4; i++) await fireEvent.keyDown(tree, { key: "ArrowRight" });
    expect(tree.getAttribute("aria-activedescendant")).toBe("outline-A");
    expect(row(container, "A").getAttribute("aria-level")).toBe("3");
    await fireEvent.keyDown(tree, { key: "Enter" });
    await waitFor(() => expect(row(container, "A").getAttribute("aria-selected")).toBe("true"));
    expect(calls).toContainEqual(["selection.set", { object_ids: ["A"], mode: "replace" }]);
    await fireEvent.keyDown(tree, { key: "ArrowDown" });
    await fireEvent.keyDown(tree, { key: "Enter", shiftKey: true });
    expect(calls).toContainEqual(["selection.set", { object_ids: ["B"], mode: "toggle" }]);
    await waitFor(() => expect(container.querySelectorAll("[aria-selected=true]")).toHaveLength(2));
  });

  it("un objet choisi dans la vue déplie sa branche (REQ-07)", async () => {
    const { container, select, rerender } = panel();
    await waitFor(() => expect(row(container, "electricity")).toBeTruthy());
    expect(row(container, "B")).toBeNull();
    select(["B"]);
    await rerender({ state: appState({ selection_key: "b" }) });
    await waitFor(() => expect(row(container, "B")?.getAttribute("aria-selected")).toBe("true"));
  });

  it("un mouvement de souris ne relit pas la sélection (#646)", async () => {
    const { container, calls, rerender } = panel(appState({ selection_key: "a" }));
    await waitFor(() => expect(row(container, "electricity")).toBeTruthy());
    const reads = () => calls.filter(([c]) => c === "selection.get").length;
    const before = reads();
    for (let x = 0; x < 5; x++) {
      const state = appState({ selection_key: "a" });
      await rerender({ state: { ...state, status: { ...state.status, cursor: [x, x] } } });
    }
    expect(reads()).toBe(before);
    await rerender({ state: appState({ selection_key: "b" }) });
    await waitFor(() => expect(reads()).toBe(before + 1));
  });

  it("recherche sans résultat, arbre déplié pendant la recherche (REQ-08)", async () => {
    const { container } = panel();
    await waitFor(() => expect(row(container, "electricity")).toBeTruthy());
    const search = container.querySelector("[data-outline-search]");
    await fireEvent.input(search, { target: { value: "prise" } });
    await waitFor(() => expect(row(container, "A")).toBeTruthy());
    await fireEvent.input(search, { target: { value: "rien" } });
    await waitFor(() => expect(container.querySelector("[data-outline-empty]").textContent.trim()).toBe("outline-no-match"));
  });

  it("l'œil masque la branche ou remontre l'objet (REQ-09)", async () => {
    const { container, calls } = panel();
    await waitFor(() => expect(row(container, "electricity")).toBeTruthy());
    await fireEvent.click(container.querySelector('[data-outline-eye="electricity"]'));
    expect(calls).toContainEqual(["view.visibility.set", { view_id: "plan", hide: ["A", "B", "C"] }]);
    // L'œil ne déplie pas la branche et ne choisit rien.
    expect(row(container, "electricity").getAttribute("aria-expanded")).toBe("false");
    const tree = container.querySelector("[role=tree]");
    await fireEvent.keyDown(tree, { key: "ArrowRight" });
    await fireEvent.keyDown(tree, { key: "End" });
    await fireEvent.keyDown(tree, { key: "ArrowUp" });
    await fireEvent.keyDown(tree, { key: "m" });
    expect(calls).toContainEqual(["view.visibility.set", { view_id: "plan", show: ["C"] }]);
    expect(calls.some(([c]) => c === "selection.set")).toBe(false);
  });

  it("une lucarne choisie garde sa ligne, surlignée avec son toit", async () => {
    const { container, calls } = panel();
    await waitFor(() => expect(row(container, "roof")).toBeTruthy());
    const tree = container.querySelector("[role=tree]");
    await fireEvent.keyDown(tree, { key: "End" });
    for (let i = 0; i < 4; i++) await fireEvent.keyDown(tree, { key: "ArrowRight" });
    await fireEvent.keyDown(tree, { key: "Enter" });
    await waitFor(() => expect(row(container, "D").getAttribute("aria-selected")).toBe("true"));
    expect(row(container, "R").getAttribute("aria-selected")).toBe("true");
    expect(tree.getAttribute("aria-activedescendant")).toBe("outline-D");
    expect(calls).toContainEqual(["selection.set", { object_ids: ["R"], mode: "replace" }]);
  });

  it("un objet masqué se remontre quand on le choisit", async () => {
    const { container, calls } = panel();
    await waitFor(() => expect(row(container, "electricity")).toBeTruthy());
    const tree = container.querySelector("[role=tree]");
    await fireEvent.keyDown(tree, { key: "ArrowRight" });
    await fireEvent.click(row(container, "electricity/lights"));
    await fireEvent.click(row(container, "C"));
    await waitFor(() => expect(row(container, "C").getAttribute("aria-selected")).toBe("true"));
    const names = calls.map(([c]) => c);
    expect(calls).toContainEqual(["view.visibility.set", { view_id: "plan", show: ["C"] }]);
    expect(names.indexOf("view.visibility.set")).toBeLessThan(names.indexOf("selection.set"));
  });

  it("sans projet, une phrase d'aide", () => {
    const state = appState();
    state.status.project = null;
    const { container } = panel(state);
    expect(container.querySelector("[data-outline-empty]").textContent.trim()).toBe("outline-no-project");
  });
});
