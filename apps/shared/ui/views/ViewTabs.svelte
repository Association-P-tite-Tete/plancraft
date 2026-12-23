<script>
  // Onglets de vues de la zone de dessin (S24.3/REQ-01) : le plan en premier, puis la 3D, les
  // coupes, les élévations et les feuilles ouvertes. Chaque geste passe par le registre
  // (`ui.views.open`, `ui.views.close`, `ui.views.split`) au moyen de `call(command, args)`,
  // le même chemin pour le bureau et le navigateur.
  import Icon from "../Icon.svelte";

  let { views = null, disabled = false, t, call } = $props();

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
</div>
{#if elsewhere}
  <p class="elsewhere" role="status" data-view-elsewhere>{t("views-browser-unavailable")}</p>
{/if}

<style>
  .views { display: flex; align-items: stretch; gap: 2px; min-height: 30px; padding: 2px 6px 0; border-bottom: 1px solid var(--line); overflow-x: auto; }
  .tab { display: inline-flex; align-items: center; border: 1px solid var(--line); border-bottom: none; border-radius: var(--radius-medium) var(--radius-medium) 0 0; background: var(--surface-hover); }
  .tab.shown { background: var(--paper); font-weight: 600; }
  .pick[aria-pressed="true"] { text-decoration: underline; text-underline-offset: 3px; }
  .pick, .close, .add, .split { border: none; background: transparent; padding: 0 8px; cursor: pointer; display: inline-flex; align-items: center; gap: 4px; }
  .close { padding: 0 4px; min-width: 24px; min-height: 24px; justify-content: center; }
  .split { margin-left: auto; }
  .split[aria-pressed="true"] { font-weight: 600; }
  .elsewhere { margin: 0; padding: 2px 8px; font-size: 0.923rem; color: var(--muted); }
</style>
