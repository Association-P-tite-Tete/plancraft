<script>
  import { untrack } from "svelte";
  import { rowAt, rowTops } from "./virtual_rows.js";

  // Liste virtualisée (S14.1/REQ-13) : seules les lignes visibles (et une marge) sont
  // demandées et rendues, quel que soit le nombre total de lignes.
  let {
    total = 0,
    rowHeight: base = 22,
    // Hauteurs ligne par ligne, quand elles diffèrent ; sinon toutes font `rowHeight`.
    heights = null,
    overscan = 6,
    height = 0,
    fetch,
    row,
    follow = false,
  } = $props();

  // Texte agrandi dans le système (S14.14/REQ-06) : les lignes grandissent d'autant.
  const BASE_PX = 13;
  const LARGE = 1.2;
  const textScale = () => Math.max(1, parseFloat(getComputedStyle(document.documentElement).fontSize) / BASE_PX || 1);
  let scale = $state(textScale());
  let rowHeight = $derived(Math.round(base * scale));
  // Haut de chaque ligne, puis bas de la dernière.
  let tops = $derived(heights && rowTops(heights, scale));
  const top = (i) => (tops ? tops[Math.min(i, tops.length - 1)] : i * rowHeight);
  const at = (y) => (tops ? rowAt(tops, y) : Math.floor(y / rowHeight));

  let measured = $state(0);
  let scrollTop = $state(0);
  let rows = $state([]);
  let viewport;

  let visibleHeight = $derived(height || measured || 300);
  let first = $derived(Math.max(0, at(scrollTop) - overscan));
  let last = $derived(Math.min(total, at(scrollTop + visibleHeight) + 1 + overscan));

  $effect(() => {
    const [from, to] = [first, last];
    let cancelled = false;
    Promise.resolve(fetch(from, to)).then((r) => {
      if (!cancelled) rows = r.map((item, i) => ({ index: from + i, item }));
    });
    return () => (cancelled = true);
  });

  // Première ligne visible, et part de cette ligne déjà passée au-dessus.
  let anchor = { row: 0, part: 0 };
  function scrolled(y) {
    scrollTop = y;
    const row = at(y);
    anchor = { row, part: (y - top(row)) / (top(row + 1) - top(row) || 1) };
  }

  // Les hauteurs changent (panneau élargi, texte agrandi) : la même ligne reste en haut (#742).
  $effect(() => {
    void [tops, rowHeight];
    untrack(() => {
      const { row, part } = anchor;
      const y = Math.ceil(top(row) + part * (top(row + 1) - top(row)));
      if (!viewport || Math.abs(y - scrollTop) < 1) return;
      viewport.scrollTop = y;
      scrollTop = viewport.scrollTop;
    });
  });

  // Nouvelle ligne en bas : la liste suit si elle était déjà en bas.
  $effect(() => {
    if (follow && viewport && total > 0) {
      const bottom = top(total) - visibleHeight;
      if (bottom - scrollTop < rowHeight * 3) {
        viewport.scrollTop = Math.max(0, bottom);
        scrollTop = viewport.scrollTop;
      }
    }
  });
</script>

<svelte:window onresize={() => (scale = textScale())} />

<div
  class="viewport"
  class:large={scale > LARGE}
  role="list"
  bind:this={viewport}
  bind:clientHeight={measured}
  style:height={height ? `${height}px` : "100%"}
  onscroll={(e) => scrolled(e.currentTarget.scrollTop)}
>
  <div class="spacer" style:height="{top(total)}px">
    {#each rows as r (r.index)}
      <div class="row" role="listitem" data-index={r.index} style:top="{top(r.index)}px" style:height="{top(r.index + 1) - top(r.index)}px">
        {@render row(r.item, r.index)}
      </div>
    {/each}
  </div>
</div>

<style>
  /* La liste garde elle-même sa ligne du haut : le navigateur ne doit pas la recaler aussi. */
  .viewport { overflow-anchor: none; overflow-y: auto; position: relative; flex: 1; min-height: 0; }
  .spacer { position: relative; }
  .row { position: absolute; left: 0; right: 0; display: flex; align-items: center; padding: 0 10px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* Texte agrandi : la liste défile en largeur au lieu de couper. */
  .viewport.large { overflow-x: auto; }
  .viewport.large .row { right: auto; min-width: 100%; overflow: visible; }
</style>
