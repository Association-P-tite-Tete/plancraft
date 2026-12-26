<script>
  // Phase active de la saisie (S24.19/REQ-04) : ce qui est dessiné est l'existant ou le projet.
  // La légende (S14.12), dans la barre d'état, choisit ce que montre la vue.
  import Segmented from "../Segmented.svelte";

  let { phases, t, onPick = () => {} } = $props();
  let items = $derived(
    ["existing", "new"].map((id) => ({
      id,
      label: t(`renovation-phase-${id}`),
      title: t(`renovation-phase-${id}-hint`),
      attrs: { "data-pick-phase": id },
    })),
  );
</script>

{#if phases?.active_phase}
  <Segmented {items} value={phases.active_phase} label={t("renovation-phase-label")} pick={onPick} data-active-phase={phases.active_phase} />
{/if}
