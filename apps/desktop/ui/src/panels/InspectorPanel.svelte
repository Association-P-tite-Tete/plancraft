<script>
  // Panneau Inspecteur (S14.1, déclaré en S24.2) : propriétés de la sélection et « Remplacer
  // partout » (S14.6), motif des faces (S06.9).
  import Inspector from "../Inspector.svelte";
  import FaceTextures from "../../../../shared/ui/panels/materials/FaceTextures.svelte";
  import { api } from "../lib/api.js";
  import ReplaceAll from "../ReplaceAll.svelte";
  import { noticeLines } from "../../../../shared/ui/levels/levels.js";
  let { state: app, t, run } = $props();
  let notice = $derived(app.levels?.roof?.notices?.find((n) => n.roof_id === app.inspector?.object_id));
</script>

<section class="inspector" aria-label={t("inspector-title")}>
  <h2>{t("inspector-title")}</h2>
  {#each noticeLines(app.selection_count === 1 ? notice : null) as key (key)}
    <p class="notice" data-roof-notice={key}>{t(key)}</p>
  {/each}
  <Inspector form={app.inspector} selected={app.selection_count} phases={app.status.phases} {t} {run} />
  {#if app.inspector?.object_id && app.selection_count === 1}
    <FaceTextures call={api.call} {t} objectId={app.inspector.object_id} mode={app.status.mode} stamp={app} />
  {/if}
  <ReplaceAll options={app.replace} {t} {run} />
</section>

<style>
  .notice { margin: 0 0 8px; padding: 6px 8px; border-left: 3px solid var(--warn); background: var(--paper); }
</style>
