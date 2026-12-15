<script>
  // Panneau Bibliothèque (S14.4/REQ-04 à REQ-06) : catégories, recherche, vignettes. Cliquer un
  // objet choisit l'outil de pose ; la pose, la recherche et le catalogue sont des commandes
  // de l'application (`library.list`, `library.search`, `library.place`).
  import { api } from "./lib/api.js";

  let { open = true, t, run } = $props();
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
          <img src={thumb(item.thumbnail)} alt="" width="64" height="64" />
          <span>{item.name}</span>
        </button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .bar { display: flex; gap: 4px; padding: 4px 8px; }
  .bar input { flex: 1 1 auto; min-width: 0; }
  .bar select { flex: 0 1 45%; min-width: 0; }
  .empty { color: var(--muted); padding: 0 8px; font-size: 12px; }
  .grid {
    list-style: none; margin: 0; padding: 4px 8px; display: grid;
    grid-template-columns: repeat(auto-fill, minmax(76px, 1fr)); gap: 4px;
  }
  .grid button {
    width: 100%; display: flex; flex-direction: column; align-items: center; gap: 2px;
    padding: 4px; font-size: 11px; line-height: 1.2;
  }
  .grid span { overflow: hidden; text-overflow: ellipsis; display: -webkit-box;
    -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; text-align: center; }
</style>
