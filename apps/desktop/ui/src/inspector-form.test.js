// Formulaire de l'inspecteur : la saisie revient à la valeur du projet quand la commande refuse.
import { describe, it, expect, vi } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import Inspector from "./Inspector.svelte";
import { setBackend } from "./lib/api.js";

const t = (key) => key;
const FIELDS = [
  { name: "orientation", kind: "choice", value: "horizontal", choices: ["aligned", "horizontal", "vertical"].map((value) => ({ value })) },
  { name: "offset_mm", kind: "number", value: 8 },
  { name: "override_text", kind: "text", value: null },
  { name: "locked", kind: "boolean", value: false },
  { name: "point", kind: "point", value: [100, 200] },
];
const form = (over = {}) => ({
  object_id: "o1",
  category: "dimension",
  command: "dimension.update",
  fields: FIELDS.map((f) => ({ ...f, value: f.name in over ? over[f.name] : f.value })),
});

describe("inspecteur", () => {
  it("refus : chaque saisie retrouve la valeur du projet", async () => {
    setBackend({ call: () => Promise.reject({ message: "refus" }) });
    const run = vi.fn((p) => p.catch(() => {}));
    const { container } = render(Inspector, { form: form(), selected: 1, t, run });
    const input = (name) => container.querySelector(`[data-field=${name}] :is(input, select)`);
    for (const [name, typed, kept] of [["orientation", "2", "1"], ["offset_mm", "12", "8"], ["override_text", "abc", ""], ["point", "5", "100"]]) {
      await fireEvent.change(input(name), { target: { value: typed } });
      await waitFor(() => expect(input(name).value).toBe(kept));
    }
    await fireEvent.click(input("locked"));
    await waitFor(() => expect(input("locked").checked).toBe(false));
    expect(run).toHaveBeenCalledTimes(5);
  });

  it("accord : la valeur enregistrée s'affiche ; une saisie commencée entre-temps reste", async () => {
    let done;
    setBackend({ call: async () => null });
    const run = vi.fn(() => new Promise((r) => (done = r)));
    const { container, rerender } = render(Inspector, { form: form(), selected: 1, t, run });
    const offset = container.querySelector("[data-field=offset_mm] input");
    await fireEvent.change(offset, { target: { value: "12" } });
    await rerender({ form: form({ offset_mm: 12 }) });
    done();
    await new Promise((r) => setTimeout(r));
    expect(offset.value).toBe("12");
    await fireEvent.change(offset, { target: { value: "13" } });
    await fireEvent.input(offset, { target: { value: "14" } });
    done();
    await new Promise((r) => setTimeout(r));
    expect(offset.value).toBe("14");
  });
});
