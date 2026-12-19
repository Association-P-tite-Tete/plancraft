<script>
  import { api } from "./lib/api.js";
  // Barre d'état (S14.1/REQ-02) : projet, état d'enregistrement, échelle, zoom, curseur.
  // Bandeau de mise à jour (S25.8/REQ-04) : version annoncée, Installer, Notes, Plus tard.
  let { state, t, run = () => {} } = $props();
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
<span class="spacer"></span>
{#if s.update}
  <span class="update" data-update={s.update.version} role="status">
    {t("update-available", { version: s.update.version })}
    <button type="button" data-update-action="install" onclick={() => run(api.action("update_install"))}>{t("update-install")}</button>
    <button type="button" data-update-action="notes" onclick={() => run(api.action("update_notes"))}>{t("update-notes")}</button>
    <button type="button" data-update-action="later" onclick={() => run(api.action("update_later"))}>{t("update-later")}</button>
  </span>
{/if}
<span>{t("status-commands", { count: s.log_len })}</span>

<style>
  .update { display: inline-flex; align-items: center; gap: 4px; font-weight: 600; }
  .update button { font-size: 11px; padding: 0 6px; }
</style>
