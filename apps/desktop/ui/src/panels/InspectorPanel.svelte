<script>
  // Panneau Inspecteur (S14.1, déclaré en S24.2) : propriétés de la sélection et « Remplacer
  // partout » (S14.6), motif des faces (S06.9).
  import Inspector from "../Inspector.svelte";
  import FaceTextures from "../../../../shared/ui/panels/materials/FaceTextures.svelte";
  import { api } from "../lib/api.js";
  import ReplaceAll from "../ReplaceAll.svelte";
  let { state: app, t, run } = $props();
</script>

<section class="inspector" aria-label={t("inspector-title")}>
  <h2>{t("inspector-title")}</h2>
  <Inspector form={app.inspector} selected={app.selection_count} phases={app.status.phases} {t} {run} />
  {#if app.inspector?.object_id && app.selection_count === 1}
    <FaceTextures call={api.call} {t} objectId={app.inspector.object_id} mode={app.status.mode} stamp={app} />
  {/if}
  <ReplaceAll options={app.replace} {t} {run} />
</section>
