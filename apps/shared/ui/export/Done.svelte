<script>
  // Dernier écran d'Imprimer et d'Exporter (S24.16) : le fichier est là, voici où. `path` absent :
  // les feuilles sont parties à l'impression, `message` le dit.
  import { api } from "../../../desktop/ui/src/lib/api.js";
  import Icon from "../Icon.svelte";
  import FileActions from "./FileActions.svelte";
  import { folderLabel, split } from "./written.js";

  let { path = null, message = "", t } = $props();

  const local = api.canReveal();
  let folder = $derived(path && local ? folderLabel(path, t) : null);
  let where = $derived(
    !local ? t("export-dialog-saved-download") : folder ? t("export-dialog-saved-in", { folder }) : t("export-dialog-saved"),
  );
  let heading = $state(null);
  // Le bouton qui a lancé l'export a disparu : le clavier et la lecture d'écran reprennent ici.
  $effect(() => heading?.focus());
</script>

<div class="done" data-export-done>
  <span class="tick" aria-hidden="true"><Icon id="ok" size={34} /></span>
  {#if path}
    <div data-export-written data-written-text title={local ? path : undefined}>
      <h2 tabindex="-1" bind:this={heading}>{split(path).file}</h2>
      <p>{where}</p>
    </div>
    {#if local}<FileActions {path} {t} primary />{/if}
  {:else}
    <h2 class="message" tabindex="-1" bind:this={heading} data-export-notice>{message}</h2>
  {/if}
</div>

<style>
  .done { flex: 1; min-height: 0; display: flex; flex-direction: column; align-items: center; justify-content: safe center; gap: 18px; padding: 24px; overflow-y: auto; text-align: center; }
  .done > div { min-width: 0; max-width: 100%; }
  .tick { display: grid; place-items: center; flex: none; width: 64px; height: 64px; border-radius: var(--radius-round); background: var(--ok); }
  .tick :global(.icon) { color: var(--surface-panel); }
  h2 { margin: 0; font-size: 1.538rem; line-height: 1.35; overflow-wrap: anywhere; outline: none; }
  h2.message { max-width: 30em; font-size: 1.231rem; }
  p { margin: 2px 0 0; font-size: 1.154rem; overflow-wrap: anywhere; }
</style>
