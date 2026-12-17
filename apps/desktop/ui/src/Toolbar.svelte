<script>
  // Barre d'outils (S14.1/REQ-02, REQ-04) : outils de la vue plan, annuler et rétablir, tout
  // voir, sélecteur de niveau, indicateur « assistant connecté » (REQ-14).
  import { api } from "./lib/api.js";
  import selectIcon from "../../../../assets/icons/outils/select.svg";
  import wallIcon from "../../../../assets/icons/outils/wall.svg";
  import undoIcon from "../../../../assets/icons/outils/undo.svg";
  import redoIcon from "../../../../assets/icons/outils/redo.svg";
  import planIcon from "../../../../assets/icons/outils/plan.svg";
  import levelsIcon from "../../../../assets/icons/outils/levels.svg";

  let { state, t, run } = $props();
  const tools = [
    { name: "select", icon: selectIcon },
    { name: "wall", icon: wallIcon },
  ];
  let open = $derived(Boolean(state.status.project));
  // S14.3/REQ-03 : seuls les outils du profil du mode sont montrés.
  let shown = $derived(tools.filter((tool) => !state.status.tools || state.status.tools.includes(tool.name)));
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
      <img src={tool.icon} alt="" />{t(`tool-${tool.name}`)}
    </button>
  {/each}
</div>
<span class="sep"></span>
<button type="button" data-action="undo" disabled={!open} title={t("menu-edit-undo")} onclick={() => run(api.action("undo"))}>
  <img src={undoIcon} alt={t("menu-edit-undo")} />
</button>
<button type="button" data-action="redo" disabled={!open} title={t("menu-edit-redo")} onclick={() => run(api.action("redo"))}>
  <img src={redoIcon} alt={t("menu-edit-redo")} />
</button>
<button type="button" data-action="fit" disabled={!open} title={t("menu-view-fit")} onclick={() => run(api.action("fit"))}>
  <img src={planIcon} alt={t("menu-view-fit")} />
</button>
<span class="sep"></span>
<label class="level">
  <img src={levelsIcon} alt="" />
  <span>{t("app-level")}</span>
  <select
    data-level
    disabled={!open || !state.levels}
    value={state.levels?.active ?? ""}
    onchange={(e) => run(api.setLevel(e.currentTarget.value))}
  >
    {#each state.levels?.levels ?? [] as level (level.level_id)}
      <option value={level.level_id}>{level.name}</option>
    {/each}
  </select>
</label>
<span class="spacer"></span>
{#if state.status.tool === "wall"}
  <span class="hint">{t("tool-wall-hint")}</span>
{:else if state.status.tool === "place"}
  <span class="hint" data-hint="place">{t("tool-place-hint")}</span>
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
  .level { display: inline-flex; align-items: center; gap: 6px; }
  .level img { width: 18px; height: 18px; }
  .hint { color: var(--muted); font-size: 12px; margin-right: 12px; }
</style>
