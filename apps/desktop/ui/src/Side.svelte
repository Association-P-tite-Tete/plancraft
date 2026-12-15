<script>
  // Panneau latéral : inspecteur en haut, journal des commandes en bas.
  import Inspector from "./Inspector.svelte";
  import Log from "./Log.svelte";
  let { state, t, run } = $props();
</script>

<section class="inspector" aria-label={t("inspector-title")}>
  <h2>{t("inspector-title")}</h2>
  <Inspector form={state.inspector} selected={state.selection_count} {t} {run} />
</section>
<section class="log" aria-label={t("log-title")}>
  <h2>{t("log-title")}</h2>
  <Log total={state.status.log_len} {t} />
</section>

<style>
  .inspector { flex: 1 1 60%; overflow: auto; border-bottom: 1px solid var(--line); }
  .log { flex: 1 1 40%; display: flex; flex-direction: column; min-height: 0; }
</style>
