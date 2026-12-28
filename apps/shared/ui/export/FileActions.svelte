<script>
  // Fichier écrit sur l'ordinateur : l'afficher dans le système, copier son chemin.
  import { api } from "../../../desktop/ui/src/lib/api.js";
  import { platform } from "../a11y/keys.js";
  import { copyText } from "../clipboard.js";

  let { path, t, primary = false } = $props();

  let copied = $state(false);
  let error = $state(null);

  async function reveal() {
    error = null;
    try {
      await api.reveal(path);
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }
</script>

<div class="actions">
  <button type="button" class:primary data-written-reveal onclick={reveal}>
    {t(platform() === "mac" ? "export-dialog-reveal-mac" : "export-dialog-reveal")}
  </button>
  <button type="button" data-written-copy onclick={async () => (copied = await copyText(path))}>
    <span aria-live="polite">{t(copied ? "export-dialog-copied" : "export-dialog-copy-path")}</span>
  </button>
</div>
{#if error}<p class="error" role="alert">{error}</p>{/if}

<style>
  .actions { display: flex; flex-wrap: wrap; gap: 6px; }
  button { border-color: var(--line); background: var(--surface-panel); }
  button:hover { background: var(--surface-hover); }
  button.primary, button.primary:hover { background: var(--accent); border-color: var(--accent); color: var(--surface-panel); font-weight: 600; }
</style>
