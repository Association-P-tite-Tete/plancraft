// S14.1/REQ-13 : une liste de 10 000 lignes ne rend que les lignes visibles.
import { describe, it, expect } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import Log from "./Log.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

describe("liste virtualisée", () => {
  it("10 000 lignes : moins de 100 rendues, défilement jusqu'à la dernière", async () => {
    const backend = fakeBackend(appState(), 10_000);
    setBackend(backend);
    const t = translator(appState().strings);
    const { container } = render(Log, { total: 10_000, t, height: 400 });
    await waitFor(() => expect(container.querySelectorAll("[role=listitem]").length).toBeGreaterThan(0));
    const n = container.querySelectorAll("[role=listitem]").length;
    expect(n).toBeLessThan(100);
    // Hauteur totale réservée : la barre de défilement couvre les 10 000 lignes.
    expect(container.querySelector(".spacer").style.height).toBe(`${10_000 * 22}px`);
    // Défilement complet, par pas : jamais plus de 100 lignes rendues ni demandées.
    const viewport = container.querySelector("[role=list]");
    for (let top = 0; top <= 10_000 * 22; top += 40_000) {
      viewport.scrollTop = top;
      await fireEvent.scroll(viewport);
      expect(container.querySelectorAll("[role=listitem]").length).toBeLessThan(100);
    }
    viewport.scrollTop = 10_000 * 22 - 400;
    await fireEvent.scroll(viewport);
    await waitFor(() => expect(container.querySelector("[data-index='9999']")).toBeTruthy());
    expect(backend.rowsAsked.every(([from, to]) => to - from < 100)).toBe(true);
  });
});
