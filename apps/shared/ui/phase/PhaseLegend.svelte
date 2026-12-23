<script>
  // Légende des phases (S14.12) : les trois états dans le style de la vue (REQ-01, REQ-03) ;
  // un clic montre cet état dans la vue active par `phase.view` (REQ-04) ; état que portera
  // l'objet créé par l'outil actif (REQ-05). Repliée tant que le projet est tout existant.
  import PhaseSwatch from "./PhaseSwatch.svelte";

  let { phases, toolState = null, t, onView = () => {} } = $props();
  let expanded = $state(false);
  let open = $derived(phases?.shown || expanded);
  let byState = $derived(Object.fromEntries((phases?.states ?? []).map((s) => [s.state, s])));
  const name = (state) => t(`legend-phase-${state}`);
</script>

{#if phases}
  <div class="legend" data-phase-legend={open ? "open" : "folded"} role="group" aria-label={t("legend-phase-title")}>
    {#if open}
      {#each phases.states as look (look.state)}
        <button
          type="button"
          data-phase-state={look.state}
          aria-pressed={phases.view_phase === look.view}
          title={t("legend-phase-view-hint")}
          onclick={() => onView(look.view)}
        >
          <PhaseSwatch {look} />{name(look.state)}
        </button>
      {/each}
      <button
        type="button"
        data-phase-state="overlay"
        aria-pressed={phases.view_phase === "overlay"}
        onclick={() => onView("overlay")}
      >
        {t("legend-phase-overlay")}
      </button>
    {:else}
      <button type="button" data-phase-show title={t("legend-phase-show-hint")} onclick={() => (expanded = true)}>
        {t("legend-phase-show")}
      </button>
    {/if}
    {#if toolState && byState[toolState]}
      <span class="tool-state" data-tool-state={toolState} title={t("legend-phase-tool", { state: name(toolState) })}>
        <PhaseSwatch look={byState[toolState]} width={16} height={10} />
        <span class="full">{t("legend-phase-tool", { state: name(toolState) })}</span>
        <span class="short">{name(toolState)}</span>
      </span>
    {/if}
  </div>
{/if}

<style>
  .legend { display: inline-flex; align-items: center; gap: 2px; }
  .legend button { font-size: 0.923rem; }
  .tool-state { display: inline-flex; align-items: center; gap: 4px; margin-left: 6px; font-size: 0.923rem; padding: 2px 6px; border: 1px solid var(--line); border-radius: var(--radius-medium); }
  .short { display: none; }
  /* Fenêtre étroite : l'état seul, sa phrase entière au survol. */
  @media (max-width: 1400px) {
    .full { display: none; }
    .short { display: inline; }
  }
</style>
