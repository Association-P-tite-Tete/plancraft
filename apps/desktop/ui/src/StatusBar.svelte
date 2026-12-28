<script>
  // Barre d'état (S14.1/REQ-02) : projet, état d'enregistrement, échelle, zoom, curseur, et
  // légende des phases (S14.12), qui choisit ce que montre la vue.
  import { api } from "./lib/api.js";
  import PhaseLegend from "../../../shared/ui/phase/PhaseLegend.svelte";
  import { activate, open } from "../../../shared/ui/panels/layout.js";
  let { state, t, run } = $props();
  // Toitures dessinées autrement que réglées : un clic les montre et ouvre leurs propriétés, où
  // le texte dit quoi faire.
  let roofs = $derived((state.levels?.roof?.notices ?? []).filter((n) => !n.advice));
  async function showRoof(id) {
    await api.call("selection.set", { object_ids: [id], mode: "replace" });
    await api.setLevel("roof");
    const slot = Object.entries(state.layout?.slots ?? {}).find(([, ids]) => ids.includes("inspector"))?.[0];
    const layout = slot ? activate(state.layout, slot, "inspector") : open(state.layout, "inspector", "right");
    await api.call("ui.layout.set", layout);
  }
  // Éléments restés dans un doublage : le panneau Conformité les liste et propose de les reposer.
  let offFace = $derived(state.levels?.off_face ?? 0);
  // Ouvertures plus hautes que leur mur : même panneau.
  let aboveWall = $derived(state.levels?.above_wall ?? 0);
  async function showChecks() {
    const slot = Object.entries(state.layout?.slots ?? {}).find(([, ids]) => ids.includes("checks"))?.[0];
    await api.call("ui.layout.set", slot ? activate(state.layout, slot, "checks") : open(state.layout, "checks", "right"));
  }
  let s = $derived(state.status);
  const mm = (v) => Math.round(v).toLocaleString(state.lang);
</script>

{#if s.project}
  <span data-project>{s.project}</span>
  <span data-saved>{s.modified ? t("status-modified") : t("status-saved")}</span>
  {#if s.scale}<span>{t("status-scale", { scale: s.scale })}</span>{/if}
  {#if s.zoom !== null}<span>{t("status-zoom", { zoom: s.zoom })}</span>{/if}
  {#if s.cursor}<span data-cursor>{t("status-cursor", { x: mm(s.cursor[0]), y: mm(s.cursor[1]) })}</span>{/if}
  {#if s.drawing_length}<span>{t("status-length", { length: mm(s.drawing_length) })}</span>{/if}
{:else}
  <span>{t("app-open-hint")}</span>
{/if}
{#each roofs as n (n.roof_id)}
  <button type="button" class="alert" title={t("status-roof-notice-hint")} data-roof-alert={n.roof_id} onclick={() => run(showRoof(n.roof_id))}>
    {t("status-roof-notice", { level: n.level_name })}
  </button>
{/each}
{#if offFace}
  <button type="button" class="alert" title={t("status-off-face-hint")} data-off-face-alert onclick={() => run(showChecks())}>
    {t("status-off-face", { count: offFace })}
  </button>
{/if}
{#if aboveWall}
  <button type="button" class="alert" title={t("status-above-wall-hint")} data-above-wall-alert onclick={() => run(showChecks())}>
    {t("status-above-wall", { count: aboveWall })}
  </button>
{/if}
{#if s.autosave_warning}<strong class="warning" role="status" data-autosave-warning title={s.autosave_warning}>{s.autosave_warning}</strong>{/if}
{#if s.phases?.banner}<strong class="banner" data-phase-banner>{t(s.phases.banner)}</strong>{/if}
{#if s.dropping}<strong data-dropping>{t(s.dropping)}</strong>{/if}
<span class="spacer"></span>
<PhaseLegend phases={s.phases} toolState={s.tool_state} {t} onView={(phase) => run(api.setViewPhase(phase))} />
<span>{t("status-commands", { count: s.log_len })}</span>

<style>
  .warning { flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--warn); }
  .alert { flex: none; min-height: 24px; padding: 0 8px; border: 1px solid var(--warn); border-radius: var(--radius-round); background: transparent; color: var(--warn); font: inherit; font-weight: 600; cursor: pointer; }
</style>
