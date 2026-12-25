<script>
  // Panneau Niveaux et calques (S24.6), déclaré dans data/ui/panels.json : composant commun
  // branché sur l'appel générique `ui_call` (S24.2) ; le niveau actif passe par la vue plan.
  import Levels from "../../../../shared/ui/levels/LevelsPanel.svelte";
  import { api } from "../lib/api.js";
  let { state: app, t, run } = $props();
</script>

<Levels
  {t}
  lang={app.lang}
  active={app.status?.level_id ?? null}
  roof={app.levels?.roof}
  stamp={app}
  call={api.call}
  setLevel={(id) => run(api.setLevel(id))}
/>
