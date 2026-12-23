<script>
  // Onglet Tantièmes (S05.8, S24.7/REQ-10) : coefficients, surfaces pondérées et tantièmes lus
  // dans `shares.compute`. Rien n'est réparti ni arrondi ici (INV-7).
  import { m2, codeKey, coefficient, sharesUsages, sharesWarnings, SHARES_FORMATS } from "./rooms.js";

  let { report = null, base = 1000, editable = true, lang = "fr", t, onBase = () => {}, onCoefficient = () => {}, onExport = () => {} } = $props();

  let format = $state("xlsx");
  let path = $state("");
  let usages = $derived(sharesUsages(report));
  let ratio = $derived(new Intl.NumberFormat(lang, { maximumFractionDigits: 3 }));

  function setBase(e) {
    const n = Number(e.currentTarget.value);
    if (Number.isInteger(n) && n > 0) onBase(n);
    else e.currentTarget.value = String(base);
  }

  // Champ vidé : retour à la valeur fournie. Une saisie illisible est remise en place ; les
  // bornes sont celles de `weighting.set`, qui refuse le reste.
  function set(e, group, key, current) {
    const v = coefficient(e.currentTarget.value);
    if (v === undefined) e.currentTarget.value = ratio.format(current);
    else onCoefficient(group, key, v);
  }
</script>

<div class="bar">
  <label>
    {t("panel-shares-base")}
    <input data-shares-base type="number" min="1" step="1" value={base} onchange={setBase} />
  </label>
  {#if editable}
    <span class="spacer"></span>
    <select data-shares-format aria-label={t("panel-takeoff-format")} bind:value={format}>
      {#each SHARES_FORMATS as f (f)}
        <option value={f}>{f.toUpperCase()}</option>
      {/each}
    </select>
    <input data-shares-path aria-label={t("panel-takeoff-path")} placeholder={t("panel-takeoff-path")} bind:value={path} />
    <button type="button" data-shares-export disabled={!report?.total} onclick={() => onExport(format, path.trim())}>
      {t("panel-takeoff-export")}
    </button>
  {/if}
</div>

{#each sharesWarnings(t, report) as w (w.code + w.room_id)}
  <p class="warning" role="status" data-shares-warning={w.code}>{w.text}</p>
{/each}
{#if report && !report.lots.length}
  <p class="empty" data-shares-empty>{t("panel-shares-empty")}</p>
{:else if report}
  <table>
    <thead>
      <tr>
        <th>{t("panel-lots-title")}</th>
        <th class="num">{t("panel-rooms-floor")}</th>
        <th class="num">{t("panel-shares-situation")}</th>
        <th class="num">{t("panel-shares-weighted")}</th>
        <th class="num">{t("panel-shares-shares")}</th>
      </tr>
    </thead>
    <tbody>
      {#each report.lots as lot (lot.lot_id)}
        <tr data-shares-lot={lot.lot_id}>
          <td>{lot.number}{#if lot.name} · {lot.name}{/if}</td>
          <td class="num">{m2(lot.floor_mm2, lang)}</td>
          <td class="num">
            {#if editable}
              <input
                data-shares-situation
                inputmode="decimal"
                aria-label={t("panel-shares-situation-of", { lot: lot.number })}
                value={ratio.format(lot.coefficient)}
                onchange={(e) => set(e, "lots", lot.lot_id, lot.coefficient)}
              />
            {:else}
              {ratio.format(lot.coefficient)}
            {/if}
          </td>
          <td class="num" data-shares-weighted>{m2(lot.weighted_mm2, lang)}</td>
          <td class="num" data-shares-value>{lot.shares}</td>
        </tr>
      {/each}
    </tbody>
    <tfoot>
      <tr>
        <td colspan="4">{t("panel-shares-total")}</td>
        <td class="num" data-shares-total>{report.total}</td>
      </tr>
    </tfoot>
  </table>

  <table>
    <thead>
      <tr>
        <th>{t("panel-rooms-usage")}</th>
        <th class="num">{t("panel-shares-coefficient")}</th>
      </tr>
    </thead>
    <tbody>
      {#each usages as u (u.usage)}
        <tr>
          <td>{t(codeKey("room-usage", u.usage))}</td>
          <td class="num">
            {#if editable}
              <input
                data-shares-usage={u.usage}
                inputmode="decimal"
                aria-label={t("panel-shares-coefficient-of", { usage: t(codeKey("room-usage", u.usage)) })}
                value={ratio.format(u.coefficient)}
                onchange={(e) => set(e, "room_types", u.usage, u.coefficient)}
              />
            {:else}
              {ratio.format(u.coefficient)}
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  <p class="hint">{t("panel-shares-hint")}</p>
{/if}

<style>
  .bar { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; padding: 4px 6px; }
  .bar label { display: inline-flex; gap: 4px; align-items: center; font-size: 0.75rem; }
  .bar input { width: 5.5em; }
  .spacer { flex: 1; }
  table { width: calc(100% - 12px); margin: 0 6px 8px; border-collapse: collapse; font-size: 0.75rem; }
  th { text-align: left; color: var(--muted); font-weight: normal; padding: 2px 4px; }
  td { padding: 2px 4px; border-top: 1px solid var(--line); }
  td input { width: 4.5em; min-height: 24px; text-align: right; }
  th.num, .num { text-align: right; white-space: nowrap; }
  .warning { color: var(--warn); font-size: 0.75rem; margin: 2px 10px; }
  .hint, .empty { color: var(--muted); font-size: 0.75rem; margin: 2px 10px 8px; }
</style>
