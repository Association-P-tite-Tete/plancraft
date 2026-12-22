<script>
  // Panneau latéral : hôte des panneaux déclarés de l'emplacement droit (S24.2) : Inspecteur,
  // Bibliothèque, Journal, Phases… selon data/ui/panels.json et la disposition enregistrée.
  import PanelHost from "../../../shared/ui/panels/PanelHost.svelte";
  import { api } from "./lib/api.js";
  let { state: app, t, run } = $props();
</script>

<PanelHost
  place="right"
  panels={app.panels}
  layout={app.layout}
  state={app}
  {t}
  {run}
  onLayout={(layout) => run(api.call("ui.layout.set", layout))}
/>
