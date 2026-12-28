<script>
  // Travail mis de côté (S25.10) : récupérations abandonnées ou jamais reprises, de tous les
  // projets. `kept` : `list()`, `open(item)` et `remove(item)` donnés par l'hôte.
  import { onMount, tick } from "svelte";

  let { t, kept, lang } = $props();

  let items = $state(null);
  /** Identifiant de la ligne dont la suppression attend une confirmation. */
  let asked = $state(null);
  let error = $state(null);
  let root = $state();

  const id = (item) => `${item.project_id}/${item.archive_id}`;
  const label = (item) => {
    const date = new Intl.DateTimeFormat(lang, { dateStyle: "medium", timeStyle: "short" });
    const at = date.format(new Date(item.at));
    return item.unreadable ? t("prefs-kept-unreadable", { at }) : t("prefs-kept-item", { name: item.name, at });
  };

  async function attempt(work) {
    error = null;
    try {
      await work();
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }
  const load = async () => (items = await kept.list());
  onMount(() => attempt(load));

  /** La ligne change de boutons, ou disparaît : le focus suit. */
  async function focus(selector) {
    await tick();
    (root?.querySelector(selector) ?? root)?.focus();
  }
  function ask(item) {
    asked = id(item);
    focus("[data-kept-no]");
  }
  function cancel(item) {
    asked = null;
    focus(`[data-kept="${id(item)}"] [data-kept-delete]`);
  }
  async function remove(item) {
    asked = null;
    await attempt(async () => {
      await kept.remove(item);
      await load();
    });
    focus("[data-kept] button");
  }
</script>

<section class="kept" data-kept-list tabindex="-1" aria-label={t("prefs-kept-title")} bind:this={root}>
  <p class="muted">{t("prefs-kept-intro")}</p>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if items?.length === 0}
    <p data-kept-empty>{t("prefs-kept-empty")}</p>
  {:else if items}
    <ul>
      {#each items as item (id(item))}
        <li data-kept={id(item)}>
          <span>{label(item)}</span>
          {#if asked === id(item)}
            <p>{t("prefs-kept-delete-confirm")}</p>
            <div class="buttons">
              <button type="button" class="danger" data-kept-yes onclick={() => remove(item)}>{t("prefs-kept-delete-yes")}</button>
              <button type="button" data-kept-no onclick={() => cancel(item)}>{t("prefs-kept-delete-no")}</button>
            </div>
          {:else}
            <div class="buttons">
              {#if !item.unreadable}
                <button type="button" data-kept-open aria-label={`${t("prefs-kept-open")} ${label(item)}`} onclick={() => attempt(() => kept.open(item))}>{t("prefs-kept-open")}</button>
              {/if}
              <button type="button" data-kept-delete aria-label={`${t("prefs-kept-delete")} ${label(item)}`} onclick={() => ask(item)}>{t("prefs-kept-delete")}</button>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .kept { flex: 1 1 auto; min-height: 0; overflow-y: auto; padding: var(--space-3, 12px); display: grid; align-content: start; gap: var(--space-3, 12px); }
  p { margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 8px; }
  li { display: grid; gap: 6px; padding: 8px; border: 1px solid var(--line); border-radius: var(--radius-medium); overflow-wrap: anywhere; }
  .buttons { display: flex; flex-wrap: wrap; gap: 8px; }
  .muted { color: var(--muted); }
  .error, .danger { color: var(--warn); }
</style>
