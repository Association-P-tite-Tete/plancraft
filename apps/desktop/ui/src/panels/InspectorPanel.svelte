<script>
  // Panneau Inspecteur (S14.1, déclaré en S24.2) : propriétés de la sélection et « Remplacer
  // partout » (S14.6).
  import Inspector from "../Inspector.svelte";
  import ReplaceAll from "../ReplaceAll.svelte";
  let { state: app, t, run } = $props();
</script>

<section class="inspector" aria-label={t("inspector-title")}>
  <h2>{t("inspector-title")}</h2>
  <Inspector form={app.inspector} selected={app.selection_count} phases={app.status.phases} {t} {run} />
  <ReplaceAll options={app.replace} {t} {run} />
</section>
