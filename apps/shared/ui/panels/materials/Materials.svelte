<script>
  // Panneau Matériaux (S24.14) : matériaux du projet puis de la bibliothèque, par famille, avec
  // pastille (texture ou couleur), recherche et surface posée. Choisir un matériau active le Pinceau avec lui
  // (`tool.set`) ; la Pipette lit le matériau d'une face et repasse au Pinceau ; « Retirer »
  // active le Pinceau sans matériau (`material.apply` avec `material_id` nul). Toutes les
  // actions sont des commandes du registre par `call` (INV-1) ; même composant dans le bureau et
  // le navigateur (INV-2).
  import { groups, areas, m2, current } from "./materials.js";
  import { swatch } from "./textures.js";

  let { call, t, lang = "fr", stamp = null } = $props();

  let list = $state(null);
  let surface = $state({});
  let tool = $state(null);
  let query = $state("");
  let error = $state(null);
  let form = $state(null); // { name, family, color }

  let shown = $derived(groups(list, query));
  let chosen = $derived(current(tool));
  let erasing = $derived(tool?.tool === "brush" && tool?.params?.material_id === null);

  async function reload() {
    try {
      list = await call("material.list", {});
      surface = areas(await call("material.areas", {}));
      tool = await call("tool.get", {});
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }

  // Relu après chaque écriture signalée par la coquille, jamais au survol.
  $effect(() => {
    void stamp;
    reload();
  });

  async function write(command, args) {
    error = null;
    try {
      await call(command, args);
    } catch (e) {
      error = e?.message ?? String(e);
    }
    await reload();
  }

  const brush = (material_id) => write("tool.set", { tool: "brush", params: { material_id } });
  const eyedropper = () => write("tool.set", { tool: "eyedropper" });

  async function create() {
    const f = form;
    if (!String(f.name).trim()) return;
    form = null;
    await write("material.create", { name: String(f.name).trim(), family: f.family, color: f.color });
  }
</script>

<section class="materials" data-materials-panel aria-label={t("panel-materials-name")}>
  <div class="bar">
    <input type="search" data-material-search aria-label={t("material-panel-search")} placeholder={t("material-panel-search")} bind:value={query} />
    <button type="button" data-material-eyedropper title={t("tool-eyedropper")} aria-pressed={tool?.tool === "eyedropper"} onclick={eyedropper}>
      {t("tool-eyedropper")}
    </button>
    <button type="button" data-material-remove aria-pressed={erasing} onclick={() => brush(null)}>{t("material-panel-remove")}</button>
  </div>

  {#if list && !(list.materials ?? []).some((m) => m.origin === "project")}
    <p class="empty" data-material-empty>{t("material-panel-empty")}</p>
  {/if}

  {#each shown as g (g.origin + g.family)}
    <h3 data-material-group={g.origin} data-family={g.family}>{g.name}</h3>
    <ul>
      {#each g.materials as m (m.material_id)}
        <li data-material={m.material_id} class:current={chosen === m.material_id} aria-current={chosen === m.material_id ? "true" : undefined}>
          <button type="button" onclick={() => brush(m.material_id)} title={t("tool-brush")}>
            <span class="swatch" style:background={swatch(m)}></span>
            <span class="name">{m.name}</span>
            {#if surface[m.material_id] !== undefined}
              <span class="area" data-area>{t("material-panel-area", { area: m2(surface[m.material_id], lang) })}</span>
            {/if}
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    {#if list}
      <p class="empty" data-material-none>{t("material-panel-no-result")}</p>
    {/if}
  {/each}

  {#if form}
    <form class="new" data-material-new onsubmit={(e) => (e.preventDefault(), create())}>
      <label>{t("material-panel-name")} <input data-new-name bind:value={form.name} /></label>
      <label>
        {t("material-panel-family")}
        <select data-new-family bind:value={form.family}>
          {#each list?.families ?? [] as f (f.family)}
            <option value={f.family}>{f.name}</option>
          {/each}
        </select>
      </label>
      <label>{t("material-panel-color")} <input type="color" data-new-color bind:value={form.color} /></label>
      <button type="submit" data-new-ok>{t("material-panel-create")}</button>
      <button type="button" onclick={() => (form = null)}>{t("material-panel-cancel")}</button>
    </form>
  {:else}
    <button type="button" data-material-add onclick={() => (form = { name: "", family: list?.families?.[0]?.family ?? "paint", color: "#c8b89a" })}>
      {t("material-panel-new")}
    </button>
  {/if}

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
</section>

<style>
  .materials { display: grid; gap: 6px; padding: 6px; font-size: 12px; }
  .bar, .new { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  h3 { font-size: 11px; margin: 6px 0 2px; color: var(--muted); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; }
  li button { display: grid; grid-template-columns: 24px 1fr auto; gap: 6px; align-items: center; width: 100%; border: 1px solid transparent; background: none; text-align: left; padding: 2px; }
  li.current button { border-color: var(--accent); }
  .swatch { width: 24px; height: 24px; border-radius: var(--radius-small); border: 1px solid var(--line); }
  .area { color: var(--muted); }
  .empty { color: var(--muted); }
  .error { color: var(--warn); }
</style>
