<script>
  // Panneau Dossiers : brochure de visite (S11.10) ou dossier acquéreur (S11.4).
  import BuyerPack from "./BuyerPack.svelte";
  import VisitBrochure from "./VisitBrochure.svelte";

  let { state: app, t } = $props();
  let model = $state("visit");
</script>

<section class="dossiers" aria-label={t("panel-dossier-name")} data-dossier-panel>
  <h2>{t("panel-dossier-name")}</h2>
  <label class="model">
    <span>{t("panel-dossier-model")}</span>
    <select data-dossier-model bind:value={model}>
      <option value="visit">{t("panel-dossier-model-visit")}</option>
      <option value="standard">{t("panel-dossier-model-standard")}</option>
    </select>
  </label>
  {#if model === "visit"}
    <VisitBrochure state={app} {t} />
  {:else}
    <BuyerPack state={app} {t} />
  {/if}
</section>

<style>
  .dossiers { display: flex; flex-direction: column; gap: 6px; padding: 0 8px 8px; overflow: auto; }
  .model { display: flex; flex-direction: column; gap: 2px; }
  select { font: inherit; min-height: 28px; width: 100%; box-sizing: border-box; }
</style>
