<script>
  // Panneau Dossier acquéreur (S11.4) : choix des lots et des visuels, puis génération du PDF en
  // un clic par `dossier.generate` ; le résultat donne les pages, les sections omises et les
  // avertissements à relire avant de remettre le dossier.
  import { onMount } from "svelte";
  import { api } from "../../../../desktop/ui/src/lib/api.js";
  import WrittenFile from "../../export/WrittenFile.svelte";
  import { SECTION_KEYS, WARNING_KEYS, generateArgs, lotLabel, validPath } from "./dossier.js";

  let { state: app, t } = $props();

  let lots = $state([]);
  let chosen = $state(new Set());
  let renders = $state("");
  let path = $state("");
  let busy = $state(false);
  let result = $state(null);
  let error = $state(null);

  let stamp = $derived(`${app?.status?.history_len ?? 0}/${app?.status?.history_applied ?? 0}/${app?.status?.project ?? ""}`);

  async function load() {
    if (!app?.status?.project) {
      lots = [];
      return;
    }
    try {
      lots = (await api.call("lot.report", {})).lots ?? [];
    } catch {
      lots = [];
    }
    chosen = new Set(lots.map((l) => l.lot_id));
  }

  onMount(load);
  $effect(() => {
    stamp;
    load();
  });

  function toggle(id) {
    const next = new Set(chosen);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    chosen = next;
  }

  async function generate() {
    busy = true;
    error = null;
    result = null;
    try {
      result = await api.call("dossier.generate", generateArgs(path, lots, chosen, renders));
    } catch (e) {
      error = e?.message ?? String(e);
    }
    busy = false;
  }
</script>

<section class="dossier" aria-label={t("panel-dossier-name")} data-dossier-panel>
  <h2>{t("panel-dossier-name")}</h2>
  <p class="hint">{t("panel-dossier-hint")}</p>

  <h3>{t("panel-dossier-lots")}</h3>
  {#if !lots.length}
    <p class="empty">{t("panel-dossier-no-lots")}</p>
  {/if}
  {#each lots as lot (lot.lot_id)}
    <label class="lot">
      <input type="checkbox" data-dossier-lot={lot.lot_id} checked={chosen.has(lot.lot_id)} onchange={() => toggle(lot.lot_id)} />
      {lotLabel(lot)}
    </label>
  {/each}

  <h3>{t("panel-dossier-renders")}</h3>
  <textarea data-dossier-renders rows="3" bind:value={renders} placeholder={t("panel-dossier-renders-hint")}></textarea>

  <h3>{t("panel-dossier-path")}</h3>
  <input data-dossier-path bind:value={path} placeholder={t("panel-dossier-path-hint")} />
  <button type="button" data-dossier-generate disabled={!app?.status?.project || !validPath(path) || busy} onclick={generate}>
    {busy ? t("panel-dossier-busy") : t("panel-dossier-generate")}
  </button>

  {#if error}
    <p class="error" role="alert" data-dossier-error>{error}</p>
  {/if}
  {#if result}
    <div class="result" data-dossier-result>
      <p>{t("panel-dossier-done", { pages: result.pages })}</p>
      <WrittenFile path={result.path} {t} />
      {#if result.missing_sections?.length}
        <p data-dossier-missing>
          {t("panel-dossier-missing")}
          {result.missing_sections.map((s) => t(SECTION_KEYS[s] ?? s)).join(", ")}
        </p>
      {/if}
      {#if result.warnings?.length}
        <ul class="warnings">
          {#each result.warnings as w, i (i)}
            <li data-dossier-warning={w.code}>
              {WARNING_KEYS[w.code] ? t(WARNING_KEYS[w.code]) : w.code}{w.rule_id ? ` (${w.rule_id})` : ""}{w.detail ? ` : ${w.detail}` : ""}
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
</section>

<style>
  .dossier { display: flex; flex-direction: column; gap: 4px; padding: 0 8px 8px; overflow: auto; }
  h3 { font-size: 0.923rem; color: var(--muted); margin: 8px 0 2px; }
  .hint, .empty { color: var(--muted); margin: 2px 0; font-size: 0.923rem; }
  .lot { display: flex; gap: 6px; align-items: center; }
  textarea, input { font: inherit; width: 100%; box-sizing: border-box; }
  .error { color: var(--warn); margin: 2px 0; }
  .warnings { margin: 2px 0; padding-left: 16px; color: var(--warn); }
</style>
