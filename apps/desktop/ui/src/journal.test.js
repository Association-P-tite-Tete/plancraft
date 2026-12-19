// S14.11 : panneau Journal (REQ-01, REQ-02, REQ-03, REQ-06, REQ-07) et « Revenir ici » (REQ-04).
import { describe, it, expect } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import App from "./App.svelte";
import Journal from "../../../shared/ui/journal/Journal.svelte";
import { setBackend, REFRESH } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

/** Moteur factice dont on peut déclencher l'évènement de rafraîchissement. */
function live(state) {
  const backend = fakeBackend(state);
  const handlers = [];
  backend.listen = async (name, handler) => {
    if (name === REFRESH) handlers.push(handler);
    return () => {};
  };
  backend.fire = () => handlers.forEach((h) => h());
  return backend;
}

const rowsOf = (c) => [...c.querySelectorAll("[data-op]")];

describe("panneau Journal", () => {
  it("affiche les opérations : commande, résumé, origine (REQ-01, REQ-02)", async () => {
    const backend = live(appState());
    setBackend(backend);
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(rowsOf(container)).toHaveLength(4));
    const rows = rowsOf(container);
    // La plus récente en tête.
    expect(rows.map((r) => r.dataset.op)).toEqual(["op-4", "op-3", "op-2", "op-1"]);
    const last = rows[3];
    expect(last.querySelector("code").textContent).toBe("partition.create");
    expect(last.querySelector(".summary").textContent).toBe("Cloison 2,57 m");
    expect(last.querySelector("[data-origin]").textContent).toBe("vous");
    expect(rows[0].querySelector("[data-origin]").textContent).toBe("assistant");
    expect(backend.calls).toContainEqual(["ui_journal_rows", expect.objectContaining({ from: 0 })]);
  });

  it("montre la nouvelle opération en tête en moins de 200 ms (REQ-03)", async () => {
    const state = appState();
    const backend = live(state);
    setBackend(backend);
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(rowsOf(container)).toHaveLength(4));
    // `wall.create` exécuté par l'application : l'état change, l'évènement arrive.
    state.status = { ...state.status, history_len: 5, history_applied: 5 };
    const start = performance.now();
    backend.fire();
    await waitFor(() => expect(rowsOf(container)[0]?.dataset.op).toBe("op-5"), { interval: 5 });
    expect(performance.now() - start).toBeLessThan(200);
    expect(rowsOf(container)).toHaveLength(5);
  });

  it("« Revenir ici » appelle le retour ciblé ; les opérations annulées sont barrées (REQ-04)", async () => {
    const state = appState();
    const backend = live(state);
    setBackend(backend);
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(rowsOf(container)).toHaveLength(4));
    await fireEvent.click(container.querySelector("[data-back='op-2']"));
    expect(backend.calls).toContainEqual(["ui_undo_to", { opId: "op-2" }]);
    state.status = { ...state.status, history_applied: 2 };
    backend.fire();
    await waitFor(() => expect(container.querySelector("[data-op='op-4']").classList).toContain("undone"));
    expect(container.querySelector("[data-op='op-3']").classList).toContain("undone");
    expect(container.querySelector("[data-op='op-2']").classList).not.toContain("undone");
    // Menu contextuel : même action.
    await fireEvent.contextMenu(container.querySelector("[data-op='op-1']"));
    expect(backend.calls).toContainEqual(["ui_undo_to", { opId: "op-1" }]);
  });

  it("surligne les objets de l'opération survolée (REQ-06)", async () => {
    const backend = live(appState());
    setBackend(backend);
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(rowsOf(container)).toHaveLength(4));
    const op = container.querySelector("[data-op='op-1']");
    expect(op.getAttribute("aria-label")).toBe("Cloison 2,57 m");
    await fireEvent.mouseEnter(op);
    expect(backend.calls).toContainEqual(["ui_hover_op", { opId: "op-1" }]);
    await fireEvent.mouseLeave(op);
    expect(backend.calls).toContainEqual(["ui_hover_op", { opId: null }]);
  });

  it("10 000 opérations : moins de 100 lignes rendues (REQ-07)", async () => {
    const asked = [];
    const rows = (from, to) => {
      asked.push([from, to]);
      return Array.from({ length: to - from }, (_, i) => ({
        op_id: `op-${10_000 - from - i}`,
        command: "wall.create",
        summary: "Mur",
        origin: "user",
        undone: false,
      }));
    };
    const t = translator(appState().strings);
    const { container } = render(Journal, { total: 10_000, version: "1", t, rows, height: 400 });
    await waitFor(() => expect(rowsOf(container).length).toBeGreaterThan(0));
    expect(rowsOf(container).length).toBeLessThan(100);
    expect(container.querySelector(".spacer").style.height).toBe(`${10_000 * 22}px`);
    expect(asked.every(([from, to]) => to - from < 100)).toBe(true);
  });

  it("garde le journal des commandes dans le second onglet", async () => {
    setBackend(live(appState()));
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(rowsOf(container)).toHaveLength(4));
    await fireEvent.click(container.querySelector("[data-tab=commands]"));
    await waitFor(() => expect(container.querySelector("[data-command='wall.create']")).toBeTruthy());
    expect(rowsOf(container)).toHaveLength(0);
  });
});
