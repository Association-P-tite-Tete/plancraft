// S25.10 : travail mis de côté, onglet de la fenêtre Préférences.
import { describe, it, expect, vi } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import Preferences from "../../../shared/ui/prefs/Preferences.svelte";

const t = (k, v) => [k, ...Object.values(v ?? {})].join(" ");
const form = { groups: [], values: {}, schema: { properties: {} } };

async function shown(items) {
  let left = items;
  const kept = {
    list: vi.fn(async () => left),
    open: vi.fn(async () => {}),
    remove: vi.fn(async (item) => (left = left.filter((i) => i.archive_id !== item.archive_id))),
  };
  const { container } = render(Preferences, { t, form, kept, lang: "fr" });
  await fireEvent.click(container.querySelector("[data-prefs-tab=kept]"));
  await waitFor(() => expect(container.querySelector("[data-kept], [data-kept-empty]")).toBeTruthy());
  return { container, kept };
}
const item = (n, more = {}) => ({ project_id: "p", archive_id: `a${n}`, name: `Maison ${n}`, at: "2026-12-20T10:00:00Z", bytes: 10, ...more });

describe("travail mis de côté", () => {
  it("rien à montrer", async () => {
    const { container } = await shown([]);
    expect(container.querySelector("[data-kept-empty]").textContent).toBe("prefs-kept-empty");
  });

  it("ouvrir ; un projet illisible ne se propose qu'à la suppression", async () => {
    const items = [item(1), item(2, { name: "", unreadable: true })];
    const { container, kept } = await shown(items);
    const rows = container.querySelectorAll("[data-kept]");
    expect(rows[0].textContent).toContain("Maison 1");
    await fireEvent.click(rows[0].querySelector("[data-kept-open]"));
    expect(kept.open).toHaveBeenCalledWith(items[0]);
    expect(rows[1].textContent).toContain("prefs-kept-unreadable");
    expect(rows[1].querySelector("[data-kept-open]")).toBeNull();
  });

  it("supprimer après confirmation seulement", async () => {
    const items = [item(1), item(2)];
    const { container, kept } = await shown(items);
    const row = () => container.querySelector('[data-kept="p/a1"]');
    await fireEvent.click(row().querySelector("[data-kept-delete]"));
    await waitFor(() => expect(document.activeElement).toBe(row().querySelector("[data-kept-no]")));
    await fireEvent.click(row().querySelector("[data-kept-no]"));
    expect(kept.remove).not.toHaveBeenCalled();
    await fireEvent.click(row().querySelector("[data-kept-delete]"));
    await fireEvent.click(row().querySelector("[data-kept-yes]"));
    expect(kept.remove).toHaveBeenCalledWith(items[0]);
    await waitFor(() => expect(row()).toBeNull());
    expect(container.querySelectorAll("[data-kept]")).toHaveLength(1);
  });

  it("un refus s'affiche et la ligne reste", async () => {
    const { container, kept } = await shown([item(1)]);
    kept.remove.mockRejectedValueOnce({ code: "io_error", message: "disque plein" });
    await fireEvent.click(container.querySelector("[data-kept-delete]"));
    await fireEvent.click(container.querySelector("[data-kept-yes]"));
    await waitFor(() => expect(container.querySelector("[role=alert]").textContent).toBe("disque plein"));
    expect(container.querySelector("[data-kept]")).toBeTruthy();
  });
});
