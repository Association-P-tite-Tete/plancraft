<script>
  // Fin d'un export ou d'un tableau : le nom du fichier et de son dossier, un bouton pour
  // l'afficher dans le système. Le chemin entier, souvent très long, se lit au survol et se copie.
  import { api } from "../../../desktop/ui/src/lib/api.js";
  import { platform } from "../a11y/keys.js";
  import { copyText } from "../clipboard.js";
  import { folderLabel, split } from "./written.js";

  let { path, t } = $props();

  let copied = $state(false);
  let error = $state(null);

  // Le navigateur télécharge : ni dossier connu, ni chemin utile.
  const local = api.canReveal();
  let file = $derived(split(path).file);
  let folder = $derived(folderLabel(path, t));
  let text = $derived(
    !local
      ? t("export-dialog-downloaded", { file })
      : folder
        ? t("export-dialog-written", { file, folder })
        : t("export-dialog-written-file", { file }),
  );

  async function reveal() {
    error = null;
    try {
      await api.reveal(path);
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }
</script>

<div class="written" data-written-file>
  <p role="status" title={local ? path : undefined} data-written-text>{text}</p>
  {#if local}
    <div class="actions">
      <button type="button" data-written-reveal onclick={reveal}>
        {t(platform() === "mac" ? "export-dialog-reveal-mac" : "export-dialog-reveal")}
      </button>
      <button type="button" data-written-copy onclick={async () => (copied = await copyText(path))}>
        <span aria-live="polite">{t(copied ? "export-dialog-copied" : "export-dialog-copy-path")}</span>
      </button>
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .written { min-width: 0; }
  p { margin: 4px 0; overflow-wrap: anywhere; }
  .actions { display: flex; flex-wrap: wrap; gap: 6px; }
  .actions button { border-color: var(--line); background: var(--surface-panel); }
  .actions button:hover { background: var(--surface-hover); }
</style>
