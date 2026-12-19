<script>
  // Panneau latéral : inspecteur en haut, bibliothèque d'objets (S14.4), journal des commandes
  // en bas.
  import Inspector from "./Inspector.svelte";
  import Library from "./Library.svelte";
  import Log from "./Log.svelte";
  import ReplaceAll from "./ReplaceAll.svelte";
  let { state, t, run } = $props();
</script>

<section class="inspector" aria-label={t("inspector-title")}>
  <h2>{t("inspector-title")}</h2>
  <Inspector form={state.inspector} selected={state.selection_count} {t} {run} />
  <ReplaceAll options={state.replace} {t} {run} />
</section>
<section class="library" aria-label={t("panel-library-title")}>
  <h2>{t("panel-library-title")}</h2>
  <Library open={Boolean(state.status.project)} selected={state.selection_count} {t} {run} />
</section>
<section class="log" aria-label={t("log-title")}>
  <h2>{t("log-title")}</h2>
  <Log total={state.status.log_len} {t} />
</section>

<style>
  .inspector { flex: 1 1 35%; overflow: auto; border-bottom: 1px solid var(--line); }
  .library { flex: 1 1 40%; overflow: auto; border-bottom: 1px solid var(--line); }
  .log { flex: 1 1 25%; display: flex; flex-direction: column; min-height: 0; }
</style>
