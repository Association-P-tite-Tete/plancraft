<script>
  // Barre d'outils (S14.1/REQ-02, REQ-04) : outils de la vue plan, annuler et rétablir, tout
  // voir, sélecteur de niveau, indicateur « assistant connecté » (REQ-14).
  import { api } from "./lib/api.js";
  import Icon from "../../../shared/ui/Icon.svelte";
  import { nameKey } from "../../../shared/ui/icons.js";
  import ActivePhase from "../../../shared/ui/phase/ActivePhase.svelte";
  import PhaseLegend from "../../../shared/ui/phase/PhaseLegend.svelte";

  let { state, t, run } = $props();
  // Les outils de dessin sont dans le rail des métiers (S14.9) ; la barre garde la sélection
  // et rappelle l'outil actif.
  const tools = [{ name: "select", icon: "select" }];
  let open = $derived(Boolean(state.status.project));
  // S14.3/REQ-03 : seuls les outils du profil du mode sont montrés.
  let shown = $derived(tools.filter((tool) => !state.status.tools || state.status.tools.includes(tool.name)));
  let active = $derived(state.status.tool === "select" ? null : t("tool-active", { tool: t(`tool-${state.status.tool}`) }));
  // Aide du geste, à côté de l'outil actif ; fenêtre étroite : dans son info-bulle.
  const HELP = { wall: "tool-wall-hint", partition: "tool-wall-hint", place: "tool-place-hint" };
  let help = $derived(HELP[state.status.tool] ? t(HELP[state.status.tool]) : null);
  let levelName = $derived(state.levels?.roof?.shown ? t("levels-roof") : state.levels?.levels?.find((l) => l.level_id === state.levels.active)?.name);
  let other = $derived(state.status.mode === "simple" ? "advanced" : "simple");
</script>

<div class="group" role="toolbar" aria-label={t("app-toolbar")}>
  {#each shown as tool (tool.name)}
    <button
      type="button"
      data-tool={tool.name}
      aria-pressed={state.status.tool === tool.name}
      disabled={!open}
      title={t(`tool-${tool.name}`)}
      onclick={() => run(api.setTool(tool.name))}
    >
      <Icon id={tool.icon} />{t(`tool-${tool.name}`)}
    </button>
  {/each}
</div>
<span class="sep"></span>
<button type="button" data-action="undo" disabled={!open} title={t("menu-edit-undo")} onclick={() => run(api.action("undo"))}>
  <Icon id="undo" label={t(nameKey("undo"))} />
</button>
<button type="button" data-action="redo" disabled={!open} title={t("menu-edit-redo")} onclick={() => run(api.action("redo"))}>
  <Icon id="redo" label={t(nameKey("redo"))} />
</button>
<button type="button" data-action="fit" disabled={!open} title={t("menu-view-fit")} onclick={() => run(api.action("fit"))}>
  <Icon id="plan" label={t("menu-view-fit")} />
</button>
<span class="sep"></span>
<label class="level" title={levelName ? `${t("app-level")}\n${levelName}` : t("app-level")}>
  <Icon id="levels" size={18} />
  <span class="level-name">{t("app-level")}</span>
  <select
    data-level
    aria-label={t("app-level")}
    disabled={!open || !state.levels}
    value={state.levels?.roof?.shown ? "roof" : (state.levels?.active ?? "")}
    onchange={(e) => run(api.setLevel(e.currentTarget.value))}
  >
    {#each state.levels?.levels ?? [] as level (level.level_id)}
      <option value={level.level_id}>{level.name}</option>
    {/each}
    {#if state.levels?.roof?.available}
      <option value="roof" title={t("levels-roof-title")}>{t("levels-roof")}</option>
    {/if}
  </select>
</label>
{#if (state.variants?.variants?.length ?? 0) > 1}
  <span class="sep"></span>
  <label class="variant">
    <span>{t("variant-label")}</span>
    <select
      data-variant
      value={state.variants.variants.find((v) => v.active)?.variant_id ?? ""}
      onchange={(e) => run(api.switchVariant(e.currentTarget.value))}
    >
      {#each state.variants.variants as v (v.variant_id)}
        <option value={v.variant_id}>{v.name}</option>
      {/each}
    </select>
  </label>
  <button type="button" data-action="compare_variants" onclick={() => run(api.action("compare_variants"))}>
    {t("variant-compare")}
  </button>
{/if}
<span class="sep"></span>
<ActivePhase phases={state.status.phases} {t} onPick={(phase) => run(api.call("project.set_info", { active_phase: phase }))} />
<PhaseLegend
  phases={state.status.phases}
  toolState={state.status.tool_state}
  {t}
  onView={(phase) => run(api.setViewPhase(phase))}
/>
<span class="spacer"></span>
{#if active}
  <span class="active-tool" data-active-tool={state.status.tool} role="note" title={help ? `${active}\n${help}` : active} aria-label={help ? `${active}. ${help}` : active}>
    <span class="full">{active}</span>
    <span class="short">{t(`tool-${state.status.tool}`)}</span>
  </span>
{/if}
{#if help}
  <!-- Déjà dans le nom accessible de l'outil actif. -->
  <span class="hint" data-hint={state.status.tool === "place" ? "place" : null} title={help} aria-hidden="true">{help}</span>
{/if}
{#if state.status.mode}
  <button
    type="button"
    data-mode={state.status.mode}
    title={t("mode-label")}
    onclick={() => run(api.setMode(other))}
  >
    {t("mode-toggle", { mode: t(`mode-${other}`) })}
  </button>
{/if}
{#if state.status.assistants > 0}
  <span class="assistant" data-assistant>● {t("app-assistant-connected")}</span>
{/if}

<style>
  .group { display: flex; gap: 2px; }
  .variant { display: inline-flex; align-items: center; gap: 6px; }
  .level { display: inline-flex; align-items: center; gap: 6px; min-width: 8.5em; flex-shrink: 1; }
  .level select { min-width: 0; flex: 0 1 auto; }
  /* Place manquante : l'aide se raccourcit d'abord, puis les noms de l'outil et du niveau ; les
     boutons jamais. */
  .active-tool, .hint { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .active-tool { font-weight: 600; margin-right: 8px; flex-shrink: 1; min-width: 8em; text-align: right; }
  .hint { color: var(--muted); font-size: 0.923rem; margin-right: 12px; flex-shrink: 1000; }
  .short { display: none; }
  /* Fenêtre étroite : le nom de l'outil sans « Outil : », le niveau par son icône (son nom reste
     celui de la liste), l'aide dans l'info-bulle et le nom accessible de l'outil. */
  @media (max-width: 1520px) {
    .hint, .full, .level-name { display: none; }
    .short { display: inline; }
  }
</style>
