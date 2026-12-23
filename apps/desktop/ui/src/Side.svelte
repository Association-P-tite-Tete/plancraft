<script>
  // Panneau latéral : hôte des panneaux déclarés de l'emplacement droit (S24.2) : Inspecteur,
  // Bibliothèque, Journal, Phases… selon data/ui/panels.json et la disposition enregistrée.
  import PanelHost from "../../../shared/ui/panels/PanelHost.svelte";
  import { api } from "./lib/api.js";
  import { onMount } from "svelte";
  import { routeDrop } from "../../../shared/ui/panels/defects/defects.js";
  let { state: app, t, run } = $props();

  // Bureau : le système donne le dépôt à l'application, pas à la page. Un désordre visé prend la
  // photo (S24.19/REQ-08), sinon les fichiers s'ouvrent comme ailleurs (S25.9/REQ-07).
  onMount(() => {
    const off = api.onSideDrop(({ payload }) => {
      if (!routeDrop(document, payload, window.devicePixelRatio || 1)) run(api.openDropped(payload.paths));
    });
    return () => off.then?.((f) => f?.());
  });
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
