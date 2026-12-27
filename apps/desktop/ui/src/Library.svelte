<script>
  // Panneau Bibliothèque (S14.4/REQ-04 à REQ-06) : catégories, recherche, vignettes ; ◆ signale un
  // modèle réaliste (S14.23). Cliquer un
  // objet choisit l'outil de pose ; la pose, la recherche et le catalogue sont des commandes
  // de l'application (`library.list`, `library.search`, `library.place`). Onglet Mes blocs
  // (S14.5) : blocs de l'utilisateur (`block.list`, `block.place`) et enregistrement de la
  // sélection (`block.save`).
  import { api } from "./lib/api.js";
  import VolumeThumb from "../../../shared/ui/library/VolumeThumb.svelte";

  let { open = true, selected = 0, t, run } = $props();
  let tab = $state("catalog");
  let blocks = $state([]);
  let blockName = $state("");

  async function loadBlocks() {
    blocks = (await api.blocks())?.blocks ?? [];
  }

  $effect(() => {
    if (tab === "blocks" && open) loadBlocks();
  });

  async function saveBlock() {
    const name = blockName.trim();
    if (name === "") return;
    await run(api.saveBlock(name));
    blockName = "";
    await loadBlocks();
  }
  let category = $state("living");
  let query = $state("");
  let data = $state({ categories: [], items: [] });
  let seq = 0;

  async function load() {
    const n = ++seq;
    const q = query.trim();
    const out = await api.library(q === "" ? null : q, q === "" ? category : null);
    if (n === seq && out) data = out;
  }

  $effect(() => {
    // Recharge quand la catégorie, la recherche ou l'ouverture du projet change.
    category;
    query;
    if (open) load();
  });

  function thumb(svg) {
    return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  }
</script>

<div class="tabs" role="tablist">
  <button type="button" role="tab" data-library-tab="catalog" aria-selected={tab === "catalog"} onclick={() => (tab = "catalog")}>
    {t("panel-library-catalog")}
  </button>
  <button type="button" role="tab" data-library-tab="blocks" aria-selected={tab === "blocks"} onclick={() => (tab = "blocks")}>
    {t("panel-library-blocks-title")}
  </button>
</div>
{#if tab === "blocks"}
  <form class="bar" data-block-save onsubmit={(e) => { e.preventDefault(); saveBlock(); }}>
    <input
      type="text"
      data-block-name
      placeholder={t("panel-library-blocks-name")}
      aria-label={t("panel-library-blocks-name")}
      bind:value={blockName}
      disabled={!open || selected === 0}
    />
    <button type="submit" disabled={!open || selected === 0 || blockName.trim() === ""}>
      {t("panel-library-blocks-save")}
    </button>
  </form>
  {#if blocks.length === 0}
    <p class="empty">{t("panel-library-blocks-empty")}</p>
  {:else}
    <ul class="grid">
      {#each blocks as block (block.block_id)}
        <li>
          <button
            type="button"
            data-block={block.block_id}
            title={block.name}
            disabled={!open}
            onclick={() => run(api.setTool(`block:${block.block_id}`))}
          >
            <img src={thumb(block.thumbnail)} alt="" width="64" height="64" />
            <span>{block.name}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
{:else}
<div class="bar">
  <input
    type="search"
    data-library-search
    placeholder={t("panel-library-search")}
    aria-label={t("panel-library-search")}
    bind:value={query}
    disabled={!open}
  />
  <select
    data-library-category
    aria-label={t("panel-library-category")}
    bind:value={category}
    disabled={!open || query.trim() !== ""}
  >
    {#each data.categories as c (c.category)}
      <option value={c.category}>{c.name} ({c.count})</option>
    {/each}
  </select>
</div>
{#if data.items.length === 0}
  <p class="empty">{t("panel-library-empty")}</p>
{:else}
  <ul class="grid">
    {#each data.items as item (item.item_id)}
      <li>
        <button
          type="button"
          data-item={item.item_id}
          title={item.name}
          disabled={!open}
          onclick={() => run(api.setTool(`place:${item.item_id}`))}
        >
          <VolumeThumb itemId={item.item_id} svg={item.thumbnail} load={api.thumbnail} />
          <span>
            {item.name}
            {#if item.realistic}
              <span class="mark" role="img" data-realistic aria-label={t("panel-library-realistic")} title={t("panel-library-realistic")}>◆</span>
            {/if}
          </span>
        </button>
      </li>
    {/each}
  </ul>
  {#if data.items.some((i) => i.realistic)}
    <p class="empty" aria-hidden="true"><span class="mark">◆</span> {t("panel-library-realistic")}</p>
  {/if}
{/if}
{/if}

<style>
  .tabs { display: flex; gap: 2px; padding: 4px 8px 0; }
  .tabs button[aria-selected="true"] { font-weight: 600; }
  .bar { display: flex; gap: 4px; padding: 4px 8px; }
  .bar input { flex: 1 1 auto; min-width: 0; }
  .bar select { flex: 0 1 45%; min-width: 0; }
  .empty { color: var(--muted); padding: 0 8px; font-size: 0.923rem; }
  .grid {
    list-style: none; margin: 0; padding: 4px 8px; display: grid;
    grid-template-columns: repeat(auto-fill, minmax(max(76px, 5.85rem), 1fr)); gap: 4px;
  }
  .grid button {
    width: 100%; display: flex; flex-direction: column; align-items: center; gap: 2px;
    padding: 4px; font-size: 0.846rem; line-height: 1.2;
  }
  .mark { color: var(--muted); font-size: 0.692rem; }
  .grid span { text-align: center; overflow-wrap: anywhere; }
</style>
