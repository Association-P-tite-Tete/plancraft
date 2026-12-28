<script>
  // Avancement, erreur et message d'un export (S24.16/REQ-06 à REQ-08).
  let { job, t } = $props();
</script>

{#if job.running}
  <div class="progress" data-progress>
    <progress max="100" value={job.status.percent}></progress>
    <span>{t("export-dialog-progress", { percent: job.status.percent })}</span>
    {#if job.status.message}<span class="muted">{job.status.message}</span>{/if}
  </div>
{/if}
{#if job.error}<p class="error" role="alert" data-export-error>{job.error}</p>{/if}
{#if job.notice}<p class="notice" role="status" data-export-notice>{job.notice}</p>{/if}

<style>
  .progress { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  progress { flex: 1 1 160px; accent-color: var(--accent); }
  .muted { color: var(--muted); }
  p { margin: 0; }
</style>
