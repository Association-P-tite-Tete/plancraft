<script>
  // Liste virtualisée (S14.1/REQ-13) : seules les lignes visibles (et une marge) sont
  // demandées et rendues, quel que soit le nombre total de lignes.
  let {
    total = 0,
    rowHeight = 22,
    overscan = 6,
    height = 0,
    fetch,
    row,
    follow = false,
  } = $props();

  let measured = $state(0);
  let scrollTop = $state(0);
  let rows = $state([]);
  let viewport;

  let visibleHeight = $derived(height || measured || 300);
  let first = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
  let last = $derived(Math.min(total, Math.ceil((scrollTop + visibleHeight) / rowHeight) + overscan));

  $effect(() => {
    const [from, to] = [first, last];
    let cancelled = false;
    Promise.resolve(fetch(from, to)).then((r) => {
      if (!cancelled) rows = r.map((item, i) => ({ index: from + i, item }));
    });
    return () => (cancelled = true);
  });

  // Nouvelle ligne en bas : la liste suit si elle était déjà en bas.
  $effect(() => {
    if (follow && viewport && total > 0) {
      const bottom = total * rowHeight - visibleHeight;
      if (bottom - scrollTop < rowHeight * 3) {
        viewport.scrollTop = Math.max(0, bottom);
        scrollTop = viewport.scrollTop;
      }
    }
  });
</script>

<div
  class="viewport"
  role="list"
  bind:this={viewport}
  bind:clientHeight={measured}
  style:height={height ? `${height}px` : "100%"}
  onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}
>
  <div class="spacer" style:height="{total * rowHeight}px">
    {#each rows as r (r.index)}
      <div class="row" role="listitem" data-index={r.index} style:top="{r.index * rowHeight}px" style:height="{rowHeight}px">
        {@render row(r.item, r.index)}
      </div>
    {/each}
  </div>
</div>

<style>
  .viewport { overflow-y: auto; position: relative; flex: 1; min-height: 0; }
  .spacer { position: relative; }
  .row { position: absolute; left: 0; right: 0; display: flex; align-items: center; padding: 0 10px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
