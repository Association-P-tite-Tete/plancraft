<script>
  // Phase active de la saisie (S24.19/REQ-04) : ce qui est dessiné est l'existant ou le projet.
  // À côté de la légende (S14.12), qui choisit ce que montre la vue.
  let { phases, t, onPick = () => {} } = $props();
  const PHASES = ["existing", "new"];
</script>

{#if phases?.active_phase}
  <div class="active-phase" data-active-phase={phases.active_phase} role="group" aria-label={t("renovation-phase-label")}>
    {#each PHASES as phase (phase)}
      <button
        type="button"
        data-pick-phase={phase}
        aria-pressed={phases.active_phase === phase}
        title={t(`renovation-phase-${phase}-hint`)}
        onclick={() => phases.active_phase !== phase && onPick(phase)}
      >
        {t(`renovation-phase-${phase}`)}
      </button>
    {/each}
  </div>
{/if}

<style>
  .active-phase { display: inline-flex; align-items: center; margin-right: 6px; }
  .active-phase button { font-size: 0.923rem; }
  .active-phase button:first-child { border-top-right-radius: 0; border-bottom-right-radius: 0; }
  .active-phase button:last-child { border-top-left-radius: 0; border-bottom-left-radius: 0; margin-left: -1px; }
</style>
