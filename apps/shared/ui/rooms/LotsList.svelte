<script>
  // Onglet Lots (S24.7) : numéro, nature, pièces rattachées et surfaces de `lot.report`
  // (REQ-07) ; création d'un lot avec les pièces cochées, en une seule opération (REQ-08).
  import { m2, codeKey } from "./rooms.js";

  let { report = null, kinds = [], checked = [], lang = "fr", t, onCreate = () => {} } = $props();

  let number = $state("");
  let name = $state("");
  let kind = $state("dwelling");

  function create(e) {
    e.preventDefault();
    if (!number.trim()) return;
    onCreate({ number: number.trim(), name: name.trim() || null, kind });
    number = "";
    name = "";
  }
</script>

<form class="new" data-lot-form onsubmit={create}>
  <input data-lot-number placeholder={t("panel-lots-number")} aria-label={t("panel-lots-number")} bind:value={number} />
  <input data-lot-name placeholder={t("panel-lots-name")} aria-label={t("panel-lots-name")} bind:value={name} />
  <select data-lot-kind aria-label={t("panel-lots-kind")} bind:value={kind}>
    {#each kinds as k (k)}
      <option value={k}>{t(codeKey("lot-kind", k))}</option>
    {/each}
  </select>
  <button type="submit" data-lot-create disabled={!checked.length || !number.trim()}>
    {t("panel-lots-create", { count: checked.length })}
  </button>
</form>

<table class="lots">
  <thead>
    <tr>
      <th>{t("panel-lots-number")}</th>
      <th>{t("panel-lots-kind")}</th>
      <th>{t("panel-lots-rooms")}</th>
      <th class="num">{t("panel-rooms-floor")}</th>
      <th class="num">{t("panel-rooms-habitable")}</th>
    </tr>
  </thead>
  <tbody>
    {#each report?.lots ?? [] as lot (lot.lot_id)}
      <tr data-lot={lot.lot_id}>
        <td><span class="swatch" style:background={lot.color}></span>{lot.number}{#if lot.name} · {lot.name}{/if}</td>
        <td>{t(codeKey("lot-kind", lot.kind))}</td>
        <td data-lot-rooms>{lot.levels.flatMap((l) => l.rooms.map((r) => r.name)).join(", ")}</td>
        <td class="num" data-lot-floor>{m2(lot.floor_mm2, lang)}</td>
        <td class="num" data-lot-habitable>{m2(lot.habitable_mm2, lang)}</td>
      </tr>
    {/each}
  </tbody>
</table>
{#if report?.unassigned_rooms?.length}
  <p class="unassigned" data-lots-unassigned>
    {t("panel-lots-unassigned")} : {report.unassigned_rooms.map((r) => r.name).join(", ")}
  </p>
{/if}

<style>
  .new { display: flex; flex-wrap: wrap; gap: 4px; padding: 6px; }
  .new input { width: 6em; }
  .lots { width: calc(100% - 12px); margin: 0 6px 8px; border-collapse: collapse; font-size: 0.75rem; }
  th { text-align: left; color: var(--muted); font-weight: normal; padding: 2px 4px; }
  td { padding: 2px 4px; border-top: 1px solid var(--line); vertical-align: top; }
  .num { text-align: right; white-space: nowrap; }
  .swatch { display: inline-block; width: 8px; height: 8px; margin-right: 4px; border-radius: var(--radius-small); }
  .unassigned { color: var(--muted); padding: 0 10px; font-size: 0.75rem; }
</style>
