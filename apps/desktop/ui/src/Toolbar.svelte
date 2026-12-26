<script>
  // Barre du haut (S14.1/REQ-02, REQ-04, S24.25) : projet, niveaux, variante, Existant ou Projet,
  // Simple ou Avancé, annuler, rétablir, Exporter, indicateur « assistant connecté » (REQ-14).
  // La sélection et l'outil actif sont dans la barre de commande, la légende des phases dans la
  // barre d'état, « Tout voir » au-dessus de la vue.
  import { api } from "./lib/api.js";
  import Icon from "../../../shared/ui/Icon.svelte";
  import Segmented from "../../../shared/ui/Segmented.svelte";
  import { nameKey } from "../../../shared/ui/icons.js";
  import ActivePhase from "../../../shared/ui/phase/ActivePhase.svelte";

  let { state: app, t, run } = $props();
  const ROOF = "roof";
  let open = $derived(Boolean(app.status.project));
  let levels = $derived([
    ...(app.levels?.levels ?? []).map((l) => ({ id: l.level_id, label: l.name })),
    ...(app.levels?.roof?.available ? [{ id: ROOF, label: t("levels-roof"), title: t("levels-roof-title") }] : []),
  ]);
  let level = $derived(app.levels?.roof?.shown ? ROOF : (app.levels?.active ?? ""));
  let segments = $derived(levels.map((l) => ({ ...l, attrs: { "data-level-pick": l.id } })));
  // Les niveaux dépassent la place qui reste : un menu les remplace (S24.25/REQ-03).
  let room = $state(0);
  let needed = $state(0);
  let menu = $derived(needed > room);
  const modes = $derived(["simple", "advanced"].map((id) => ({ id, label: t(`mode-${id}`), attrs: { "data-set-mode": id } })));
  const pickLevel = (id) => run(api.setLevel(id));
</script>

<span class="brand"><Icon id="metier-structure" size={30} /><span class="brand-name">{t("app-title")}</span></span>
{#if open}<span class="project" data-project-name title={app.status.project}>{app.status.project}</span>{/if}
<div class="levels" bind:clientWidth={room}>
  {#if menu || !levels.length}
    <select
      data-level
      aria-label={t("app-level")}
      title={t("app-level")}
      disabled={!open || !levels.length}
      value={level}
      onchange={(e) => pickLevel(e.currentTarget.value)}
    >
      {#each levels as l (l.id)}<option value={l.id} title={l.title}>{l.label}</option>{/each}
    </select>
  {/if}
  {#if levels.length}
    <!-- Gardés pour mesurer leur largeur quand le menu les remplace. -->
    <div class="measure" class:off={menu} inert={menu} aria-hidden={menu ? "true" : undefined} bind:offsetWidth={needed}>
      <Segmented items={segments} value={level} label={t("app-level")} disabled={!open} pick={pickLevel} data-levels={menu ? undefined : ""} />
    </div>
  {/if}
</div>
{#if (app.variants?.variants?.length ?? 0) > 1}
  <label class="variant">
    <span>{t("variant-label")}</span>
    <select
      data-variant
      value={app.variants.variants.find((v) => v.active)?.variant_id ?? ""}
      onchange={(e) => run(api.switchVariant(e.currentTarget.value))}
    >
      {#each app.variants.variants as v (v.variant_id)}
        <option value={v.variant_id}>{v.name}</option>
      {/each}
    </select>
  </label>
  <button type="button" data-action="compare_variants" onclick={() => run(api.action("compare_variants"))}>
    {t("variant-compare")}
  </button>
{/if}
<ActivePhase phases={app.status.phases} {t} onPick={(phase) => run(api.call("project.set_info", { active_phase: phase }))} />
{#if app.status.mode}
  <Segmented items={modes} value={app.status.mode} label={t("mode-label")} pick={(mode) => run(api.setMode(mode))} data-mode={app.status.mode} />
{/if}
<button type="button" class="square" data-action="undo" disabled={!open} title={t("menu-edit-undo")} onclick={() => run(api.action("undo"))}>
  <Icon id="undo" label={t(nameKey("undo"))} />
</button>
<button type="button" class="square" data-action="redo" disabled={!open} title={t("menu-edit-redo")} onclick={() => run(api.action("redo"))}>
  <Icon id="redo" label={t(nameKey("redo"))} />
</button>
{#if app.status.assistants > 0}
  <span class="assistant" data-assistant role="status" title={t("app-assistant-connected")}>
    <span aria-hidden="true">●</span><span class="assistant-name">{t("app-assistant-connected")}</span>
  </span>
{/if}
<button type="button" class="export" data-action="export" disabled={!open} onclick={() => run(api.action("export"))}>{t("app-export")}</button>

<style>
  .brand { display: inline-flex; align-items: center; gap: var(--space-m); flex: none; }
  .brand-name { font: 600 1.25rem var(--font-title); }
  .project { flex: 0 1 auto; min-width: 5em; max-width: 16em; overflow: hidden; text-overflow: ellipsis; color: var(--muted); }
  .levels { position: relative; display: flex; flex: 1 1 0; min-width: 9rem; }
  /* La mesure du menu ne compte pas dans la largeur de la barre. */
  .levels:has(> .off) { contain: paint; }
  .levels select { max-width: 100%; }
  .measure { flex: none; }
  .measure.off { position: absolute; visibility: hidden; }
  select { min-height: 32px; padding: var(--space-s) var(--space-m); border-radius: var(--radius-large); font-weight: 600; }
  .levels select:focus-visible { outline-offset: -2px; }
  .variant { display: inline-flex; align-items: center; gap: var(--space-s); min-width: 0; }
  .square { min-width: 34px; min-height: 34px; justify-content: center; border-color: var(--line); border-radius: var(--radius-large); background: var(--surface-field); }
  .export { min-height: 34px; padding: 0 var(--space-xl); border-radius: var(--radius-large); background: var(--ink); color: var(--surface-panel); font-weight: 600; }
  .export:hover { background: var(--ink); }
  .export:focus-visible { outline-offset: 1px; }
  .assistant { display: inline-flex; align-items: center; gap: var(--space-s); }
  /* Fenêtre étroite : le repère seul, sa phrase reste dans l'info-bulle et le nom accessible. */
  @media (max-width: 1420px) {
    .brand-name { display: none; }
  }
  @media (max-width: 1520px) {
    .assistant-name { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  }
</style>
