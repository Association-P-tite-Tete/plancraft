<script>
  // Barre d'état (S14.1/REQ-02) : projet, état d'enregistrement, échelle, zoom, curseur.
  let { state, t } = $props();
  let s = $derived(state.status);
  const mm = (v) => Math.round(v).toLocaleString(state.lang);
</script>

{#if s.project}
  <span data-project>{s.project}</span>
  <span data-saved>{s.modified ? t("status-modified") : t("status-saved")}</span>
  {#if s.scale}<span>{t("status-scale", { scale: s.scale })}</span>{/if}
  {#if s.zoom !== null}<span>{t("status-zoom", { zoom: s.zoom })}</span>{/if}
  {#if s.cursor}<span data-cursor>{t("status-cursor", { x: mm(s.cursor[0]), y: mm(s.cursor[1]) })}</span>{/if}
  {#if s.drawing_length}<span>{t("status-length", { length: mm(s.drawing_length) })}</span>{/if}
{:else}
  <span>{t("app-open-hint")}</span>
{/if}
{#if s.phases?.banner}<strong class="banner" data-phase-banner>{t(s.phases.banner)}</strong>{/if}
{#if s.dropping}<strong data-dropping>{t(s.dropping)}</strong>{/if}
<span class="spacer"></span>
<span>{t("status-commands", { count: s.log_len })}</span>
