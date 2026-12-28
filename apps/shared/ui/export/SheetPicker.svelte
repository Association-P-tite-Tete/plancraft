<script>
  // Feuilles à cocher (S24.16/REQ-03) : chacune avec son image, ou `compact` avec son seul nom.
  // `checked` est la liste des identifiants cochés, dans l'ordre du projet.
  let { sheets, checked, set, image = null, compact = false, disabled = false, label } = $props();

  /** Largeur des images demandées, en pixels : nette sur un écran à deux pixels par point. */
  const IMAGE_PX = 480;

  let images = $state({});
  let queue = [];
  let busy = false;

  // Une feuille à la fois, et seulement celles qu'on voit : un grand dossier ne fige pas la fenêtre.
  async function load(id) {
    if (id in images || queue.includes(id)) return;
    queue.push(id);
    if (busy) return;
    busy = true;
    while (queue.length) {
      const next = queue[0];
      try {
        images[next] = `data:image/png;base64,${(await image(next, IMAGE_PX)).png_base64}`;
      } catch {
        images[next] = null; // Sans image, le nom suffit à choisir.
      }
      queue.shift();
    }
    busy = false;
  }

  function seen(node, id) {
    if (!image || compact) return;
    if (!globalThis.IntersectionObserver) return void load(id);
    const o = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      o.disconnect();
      load(id);
    });
    o.observe(node);
    return { destroy: () => o.disconnect() };
  }

  function toggle(id, on) {
    set(sheets.map((s) => s.sheet_id).filter((s) => (s === id ? on : checked.includes(s))));
  }
</script>

<fieldset class:compact data-sheets aria-label={label} {disabled}>
  {#each sheets as s (s.sheet_id)}
    <label use:seen={s.sheet_id}>
      <input type="checkbox" data-sheet={s.sheet_id} checked={checked.includes(s.sheet_id)} onchange={(e) => toggle(s.sheet_id, e.currentTarget.checked)} />
      {#if !compact}
        <span class="page">{#if images[s.sheet_id]}<img src={images[s.sheet_id]} alt="" data-sheet-image />{/if}</span>
      {/if}
      <span class="name">{s.name}</span>
    </label>
  {/each}
</fieldset>

<style>
  fieldset { min-width: 0; margin: 0; padding: 0; border: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 12px; }
  label { position: relative; display: flex; flex-direction: column; gap: 6px; min-width: 0; padding: 8px; border: 1px solid var(--line); border-radius: var(--radius-large); background: var(--surface-panel); cursor: pointer; }
  label:hover { background: var(--surface-hover); }
  fieldset:not(.compact) label:has(input:checked) { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
  label:has(input:focus-visible) { outline: 2px solid var(--accent); outline-offset: 2px; }
  label input { position: absolute; top: 12px; left: 12px; width: 20px; height: 20px; margin: 0; accent-color: var(--accent); }
  .page { display: grid; place-items: center; height: 140px; border-radius: var(--radius-small); background: var(--surface-plan); }
  img { max-width: 100%; max-height: 140px; }
  .name { font-weight: 500; text-align: left; overflow-wrap: anywhere; }
  .compact { display: flex; flex-direction: column; gap: 2px; }
  .compact label { flex-direction: row; align-items: flex-start; padding: 4px 0; border: 0; background: none; box-shadow: none; }
  .compact input { position: static; flex: none; width: 16px; height: 16px; }
  @media (pointer: coarse) {
    .compact label { align-items: center; min-height: 44px; box-sizing: border-box; }
  }
</style>
