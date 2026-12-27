// Lignes de hauteurs différentes (ticket #736).
import { createRawSnippet } from "svelte";
import { describe, it, expect } from "vitest";
import { fireEvent, render, waitFor } from "@testing-library/svelte";
import VirtualList from "../../../shared/ui/VirtualList.svelte";
import { rowAt, rowTops } from "../../../shared/ui/virtual_rows.js";

describe("lignes de hauteurs différentes", () => {
  it("pose chaque ligne sous la précédente", () => {
    expect(rowTops([26, 58, 26])).toEqual([0, 26, 84, 110]);
    expect(rowTops([26, 58], 1.5)).toEqual([0, 39, 126]);
    expect(rowTops([])).toEqual([0]);
  });

  it("retrouve la ligne sous une hauteur", () => {
    const tops = rowTops([26, 58, 26]);
    expect([0, 25, 26, 83, 84, 109, 500].map((y) => rowAt(tops, y))).toEqual([0, 0, 1, 1, 2, 2, 2]);
    expect(rowAt(rowTops([]), 40)).toBe(0);
  });
});

describe("liste virtualisée", () => {
  const row = createRawSnippet((item) => ({ render: () => `<i>${item()}</i>` }));
  const fetch = (from, to) => Array.from({ length: to - from }, (_, i) => from + i);
  const list = async (props) => {
    const { container, rerender } = render(VirtualList, { height: 100, fetch, row, ...props });
    const viewport = container.querySelector(".viewport");
    const scroll = async (y) => {
      viewport.scrollTop = y;
      await fireEvent.scroll(viewport);
    };
    return { viewport, rerender, scroll };
  };

  it("garde la même ligne en haut quand les hauteurs changent (#742)", async () => {
    const { viewport, rerender, scroll } = await list({ total: 10, heights: Array(10).fill(60) });
    await scroll(190);
    await rerender({ heights: Array(10).fill(30) });
    expect(viewport.scrollTop).toBe(95);
  });

  it("ne bouge pas quand la liste s'allonge ou se réduit", async () => {
    const { viewport, rerender, scroll } = await list({ total: 100 });
    await scroll(440);
    await rerender({ total: 140 });
    await rerender({ total: 60 });
    expect(viewport.scrollTop).toBe(440);
  });

  it("suit la dernière ligne si elle était en bas, sinon reste en place", async () => {
    const { viewport, rerender, scroll } = await list({ total: 100, follow: true });
    await waitFor(() => expect(viewport.scrollTop).toBe(0));
    await scroll(2100);
    await rerender({ total: 101 });
    expect(viewport.scrollTop).toBe(101 * 22 - 100);
    await scroll(440);
    await rerender({ total: 102 });
    expect(viewport.scrollTop).toBe(440);
  });
});
