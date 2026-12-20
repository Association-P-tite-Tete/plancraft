<script>
  // Panneau Bibliothèque d'objets (S14.4, déclaré en S24.2).
  import Library from "../Library.svelte";
  let { state: app, t, run } = $props();
</script>

<section class="library" aria-label={t("panel-library-title")}>
  <h2>{t("panel-library-title")}</h2>
  <Library open={Boolean(app.status.project)} selected={app.selection_count} {t} {run} />
</section>
