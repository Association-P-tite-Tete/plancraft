<script>
  // Panneau Objets (S14.14/REQ-08) : la liste des objets du niveau actif, lue par
  // `project.describe`. Elle rend le plan lisible sans la vue : flèches pour parcourir, Entrée
  // pour choisir l'objet dans la vue et l'inspecteur (`selection.set`), Maj+Entrée pour
  // l'ajouter à la sélection ou l'en retirer.
  import { api } from "../../../desktop/ui/src/lib/api.js";
  import { PAGE, categories, categoryName, move, objectLabel } from "./outline.js";

  let { state: app, t, run } = $props();

  let objects = $state([]);
  let counts = $state({});
  let next = $state(null);
  let category = $state("");
  let at = $state(0);
  let selected = $state([]);
  let list = $state();

  let level = $derived(app?.levels?.active ?? app?.status?.level_id ?? null);
  let stamp = $derived(
    `${app?.status?.project ?? ""}/${level}/${app?.status?.history_len ?? 0}/${app?.status?.history_applied ?? 0}/${category}`,
  );
  let kinds = $derived(categories(counts));

  async function page(cursor) {
    const args = { level_ids: [level], limit: PAGE };
    if (category) args.categories = [category];
    if (cursor) args.cursor = cursor;
    return api.call("project.describe", args);
  }

  // Le filtre du registre prend aussi le calque (« wall » : murs, cloisons et doublages).
  const exact = (out) => (out.objects ?? []).filter((o) => !category || o.category === category);

  let asked = 0;
  async function load() {
    const mine = ++asked;
    if (!app?.status?.project || !level) {
      [objects, counts, next] = [[], {}, null];
      return;
    }
    try {
      const out = await page();
      // Une réponse plus récente a déjà été demandée.
      if (mine !== asked) return;
      objects = exact(out);
      next = out.next_cursor ?? null;
      if (!category) counts = out.levels?.[0]?.counts ?? {};
      at = Math.min(at, Math.max(objects.length - 1, 0));
    } catch {
      if (mine === asked) [objects, next] = [[], null];
    }
  }

  async function more() {
    const out = await page(next);
    objects = [...objects, ...exact(out)];
    next = out.next_cursor ?? null;
  }

  async function readSelection() {
    if (!app?.status?.project) {
      selected = [];
      return;
    }
    try {
      selected = (await api.call("selection.get", {})).object_ids ?? [];
    } catch {
      selected = [];
    }
  }

  $effect(() => {
    stamp;
    load();
  });
  // La sélection change aussi dans la vue : relue à chaque état reçu.
  $effect(() => {
    app;
    readSelection();
  });

  async function choose(i, toggle = false) {
    const object = objects[i];
    if (!object) return;
    at = i;
    await run(api.call("selection.set", { object_ids: [object.id], mode: toggle ? "toggle" : "replace" }));
    await readSelection();
  }

  function keydown(e) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      e.stopPropagation();
      choose(at, e.shiftKey);
      return;
    }
    const to = move(e.key, at, objects.length);
    if (to === null) return;
    e.preventDefault();
    e.stopPropagation();
    at = to;
    list?.querySelector(`[data-index="${to}"]`)?.scrollIntoView?.({ block: "nearest" });
  }
</script>

<section class="outline-panel" aria-label={t("panel-outline-name")} data-outline-panel>
  <h2>{t("panel-outline-name")}</h2>
  {#if kinds.length}
    <label class="filter">
      <span>{t("a11y-outline-filter")}</span>
      <select data-outline-filter bind:value={category}>
        <option value="">{t("a11y-outline-all")}</option>
        {#each kinds as k (k.id)}
          <option value={k.id}>{categoryName(t, k.id)} ({k.count})</option>
        {/each}
      </select>
    </label>
  {/if}
  {#if objects.length}
    <p class="hint" id="outline-hint">{t("a11y-outline-hint")}</p>
    <ul
      bind:this={list}
      role="listbox"
      tabindex="0"
      aria-label={t("a11y-outline-list")}
      aria-describedby="outline-hint"
      aria-multiselectable="true"
      aria-activedescendant={`outline-${objects[at]?.id}`}
      data-outline-list
      onkeydown={keydown}
    >
      {#each objects as object, i (object.id)}
        <!-- Le clavier est traité par la liste. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id={`outline-${object.id}`}
          role="option"
          data-index={i}
          data-object={object.id}
          class:current={i === at}
          aria-selected={selected.includes(object.id)}
          onclick={(e) => choose(i, e.shiftKey)}
        >
          <span class="mark" aria-hidden="true">{selected.includes(object.id) ? "✓" : ""}</span>
          <span>{objectLabel(t, object, app?.lang)}</span>
          <code>{object.short_id}</code>
        </li>
      {/each}
    </ul>
    {#if next}
      <button type="button" data-outline-more onclick={() => run(more())}>{t("a11y-outline-more")}</button>
    {/if}
  {:else}
    <p class="hint" data-outline-empty>{t("a11y-outline-empty")}</p>
  {/if}
</section>

<style>
  .outline-panel { padding-bottom: 8px; }
  .filter { display: flex; align-items: center; gap: 8px; margin: 0 10px 6px; }
  .hint { color: var(--muted); font-size: 0.923rem; margin: 0 10px 6px; }
  ul { list-style: none; margin: 0 6px; padding: 2px; max-height: 40vh; overflow: auto; border: 1px solid var(--line); border-radius: var(--radius-small); }
  li { display: flex; align-items: center; gap: 6px; padding: 3px 6px; cursor: pointer; border: 1px dashed transparent; }
  li:hover { background: var(--surface-hover); }
  ul:focus-visible li.current { border-color: var(--ink); }
  li[aria-selected="true"] { background: var(--surface-pressed); font-weight: 600; }
  .mark { width: 1em; flex: none; }
  code { margin-left: auto; color: var(--muted); font-size: 0.846rem; }
  li[aria-selected="true"] code { color: var(--ink); }
  button { margin: 6px 10px; }
</style>
