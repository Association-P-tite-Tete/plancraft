<script>
  // Fin d'un export ou d'un tableau dans un panneau : le nom du fichier et de son dossier, un bouton
  // pour l'afficher dans le système. Le chemin entier, souvent très long, se lit au survol.
  import { api } from "../../../desktop/ui/src/lib/api.js";
  import FileActions from "./FileActions.svelte";
  import { folderLabel, split } from "./written.js";

  let { path, t } = $props();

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
</script>

<div class="written" data-written-file>
  <p role="status" title={local ? path : undefined} data-written-text>{text}</p>
  {#if local}<FileActions {path} {t} />{/if}
</div>

<style>
  .written { min-width: 0; }
  p { margin: 4px 0; overflow-wrap: anywhere; }
</style>
