<script>
  // Panneau Phases (S14.12, déclaré en S24.2) : légende des phases et choix de l'état montré
  // dans la vue, par la commande `phase.view`.
  import PhaseLegend from "../../../../shared/ui/phase/PhaseLegend.svelte";
  import { api } from "../lib/api.js";
  let { state: app, t, run } = $props();
</script>

<section class="phases" aria-label={t("panel-phases-name")}>
  <h2>{t("panel-phases-name")}</h2>
  <PhaseLegend
    phases={app.status.phases}
    toolState={app.status.tool_state}
    {t}
    onView={(phase) => run(api.setViewPhase(phase))}
  />
</section>
