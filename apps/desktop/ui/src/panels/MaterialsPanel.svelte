<script>
  // Panneau Matériaux (S24.14), déclaré dans data/ui/panels.json : composant commun branché sur
  // l'appel générique `ui_call` (S24.2).
  import Materials from "../../../../shared/ui/panels/materials/Materials.svelte";
  import { api } from "../lib/api.js";
  let { state: app, t } = $props();
</script>

<Materials {t} lang={app.lang} stamp={app} call={api.call} />
