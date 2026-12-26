<script>
  // Onglets de vues de la zone de dessin (S24.3/REQ-01) : le plan en premier, puis la 3D, les
  // coupes, les élévations et les feuilles ouvertes. Chaque geste passe par le registre
  // (`ui.views.open`, `ui.views.close`, `ui.views.split`) au moyen de `call(command, args)`,
  // le même chemin pour le bureau et le navigateur.
  import Icon from "../Icon.svelte";

  /** `fit` : « Tout voir », geste de la fenêtre et non commande du registre. */
  let { views = null, disabled = false, t, call, fit = undefined } = $props();

  let tabs = $derived(views?.tabs ?? []);
  let left = $derived(views?.active?.left);
  let right = $derived(views?.split ? views?.active?.right : null);
  let has3d = $derived(tabs.some((x) => x.kind === "3d"));
  // Navigateur : seul le plan se dessine ; une autre vue active le dit (écart S24.3/REQ-14).
  let elsewhere = $derived(
    !!views?.plan_only && [left, right].some((id) => id && tabs.find((x) => x.tab_id === id)?.kind !== "plan"),
  );

  function title(tab) {
    if (tab.kind === "plan") return t("views-tab-plan");
    if (tab.kind === "3d") return t("views-tab-3d");
    return tab.title;
  }

  function view(tab) {
    return tab.id ? { kind: tab.kind, id: tab.id } : { kind: tab.kind };
  }
</script>

<div class="views" role="group" aria-label={t("views-tabs")} data-view-tabs>
  <span class="card">
  {#each tabs as tab (tab.tab_id)}
    {@const shown = tab.tab_id === left || tab.tab_id === right}
    <span class="tab" class:shown data-view-tab={tab.tab_id}>
      <button type="button" class="pick" aria-pressed={shown} {disabled} onclick={() => call("ui.views.open", { view: view(tab) })}>{title(tab)}</button>
      {#if tab.kind !== "plan"}
        <button
          type="button"
          class="close"
          {disabled}
          data-view-close={tab.tab_id}
          aria-label={`${t("views-close")} : ${title(tab)}`}
          onclick={() => call("ui.views.close", { tab_id: tab.tab_id })}
        >
          <Icon id="close" size={12} />
        </button>
      {/if}
    </span>
  {/each}
  {#if !has3d}
    <button type="button" class="add" {disabled} data-view-open-3d onclick={() => call("ui.views.open", { view: { kind: "3d" } })}>
      <Icon id="plus" size={14} />
      <span>{t("views-tab-3d")}</span>
    </button>
  {/if}
  </span>
  <button
    type="button"
    class="split"
    disabled={disabled || tabs.length < 2}
    aria-pressed={!!views?.split}
    data-view-split
    onclick={() => call("ui.views.split", { split: !views?.split })}
  >
    {t("views-split")}
  </button>
  {#if fit}
    <button type="button" class="fit" data-action="fit" {disabled} title={t("menu-view-fit")} onclick={fit}>
      <Icon id="plan" size={18} label={t("menu-view-fit")} />
    </button>
  {/if}
</div>
{#if elsewhere}
  <p class="elsewhere" role="status" data-view-elsewhere>{t("views-browser-unavailable")}</p>
{/if}

<style>
  .views { display: flex; align-items: center; gap: var(--space-s); min-height: 44px; padding: var(--space-s) var(--space-m) 0; overflow-x: auto; white-space: nowrap; }
  .card { display: inline-flex; flex: none; gap: var(--space-xs); padding: var(--space-xs); border: 1px solid var(--line); border-radius: var(--radius-card); background: var(--surface-panel); }
  .tab { display: inline-flex; align-items: center; border-radius: var(--radius-badge); }
  .tab.shown { background: var(--ink); color: var(--surface-panel); font-weight: 600; }
  .tab.shown :global(.icon) { color: inherit; }
  .pick, .close, .add, .split, .fit { flex: none; border: none; background: transparent; padding: 0 var(--space-l); min-height: 30px; cursor: pointer; display: inline-flex; align-items: center; gap: var(--space-s); font-weight: inherit; border-radius: var(--radius-badge); }
  .tab.shown button:hover { background: transparent; }
  .tab.shown :focus-visible { outline-color: var(--surface-panel); }
  .pick[aria-pressed="true"] { background: transparent; }
  .close { padding: 0 var(--space-s); min-width: 24px; justify-content: center; }
  .pick:not(:last-child) { padding-right: var(--space-s); }
  .split { margin-left: auto; }
  .split[aria-pressed="true"] { background: var(--surface-pressed); font-weight: 600; }
  .elsewhere { margin: 0; padding: 2px 8px; font-size: 0.923rem; color: var(--muted); }
</style>
