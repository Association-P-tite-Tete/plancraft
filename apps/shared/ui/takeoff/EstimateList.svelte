<script>
  // Onglet Estimation (S24.12) : lignes et totaux de `estimate.build` (REQ-03) ; ligne sans prix
  // marquée avec un champ de prix utilisateur (REQ-05, REQ-06) ; prix figés datés et écart avec
  // la bibliothèque (REQ-09).
  import { designation, money, quantity, frozenInfo, cents } from "./takeoff.js";

  let {
    estimate = null,
    projectPrices = [],
    userPrices = [],
    lang = "fr",
    t,
    onPrice = () => {},
  } = $props();

  let drafts = $state({});

  function submit(line) {
    const d = drafts[line.line_id] ?? {};
    const c = cents(d.price);
    const vat = Number(String(d.vat ?? "").replace(",", "."));
    if (c === null || !Number.isFinite(vat) || String(d.vat ?? "").trim() === "") return;
    onPrice(line, c, vat);
    drafts[line.line_id] = {};
  }

  function edit(id, field, value) {
    drafts[id] = { ...(drafts[id] ?? {}), [field]: value };
  }
</script>

<table class="estimate">
  <thead>
    <tr>
      <th>{t("panel-estimate-designation")}</th>
      <th class="num">{t("panel-estimate-quantity")}</th>
      <th class="num">{t("panel-estimate-unit-price")}</th>
      <th class="num">{t("panel-estimate-total")}</th>
    </tr>
  </thead>
  <tbody>
    {#each estimate?.lines ?? [] as line (line.line_id)}
      {@const frozen = frozenInfo(line, projectPrices, userPrices)}
      <tr data-estimate-line={line.line_id} class:missing={!line.code}>
        <td>
          {designation(t, line)}
          {#if !line.code}
            <span class="flag" data-price-missing>{t("panel-estimate-price-missing")}</span>
            <span class="set">
              <input data-price-input aria-label={t("panel-estimate-unit-price")} placeholder="0,00" value={drafts[line.line_id]?.price ?? ""} oninput={(e) => edit(line.line_id, "price", e.currentTarget.value)} />
              <input data-vat-input aria-label={t("panel-estimate-vat-rate")} placeholder={t("panel-estimate-vat-rate")} value={drafts[line.line_id]?.vat ?? ""} oninput={(e) => edit(line.line_id, "vat", e.currentTarget.value)} />
              <button type="button" data-price-save onclick={() => submit(line)}>{t("panel-estimate-price-save")}</button>
            </span>
          {/if}
          {#if frozen}
            <span class="frozen" data-price-frozen>
              {t("panel-estimate-frozen-on", { date: frozen.copied_on ?? "" })}
              {#if frozen.delta_cents}
                <span data-price-delta>{t("panel-estimate-frozen-delta", { delta: money(frozen.delta_cents, lang) })}</span>
              {/if}
            </span>
          {/if}
        </td>
        <td class="num">{quantity(line.quantity, line.unit, lang)}</td>
        <td class="num">{line.code ? money(line.unit_price_cents, lang) : "–"}</td>
        <td class="num" data-line-total>{money(line.total_ht_cents, lang)}</td>
      </tr>
    {/each}
  </tbody>
  {#if estimate}
    <tfoot>
      <tr data-total-ht>
        <th colspan="3">{t("panel-estimate-total-ht")}</th>
        <td class="num">{money(estimate.totals.ht_cents, lang)}</td>
      </tr>
      {#each estimate.totals.vat_by_rate as v (v.vat_rate)}
        <tr data-vat-rate={v.vat_rate}>
          <th colspan="3">{t("panel-estimate-vat")} {v.vat_rate} %</th>
          <td class="num">{money(v.vat_cents, lang)}</td>
        </tr>
      {/each}
      <tr data-total-ttc>
        <th colspan="3">{t("panel-estimate-total-ttc")}</th>
        <td class="num">{money(estimate.totals.ttc_cents, lang)}</td>
      </tr>
    </tfoot>
  {/if}
</table>

<style>
  .estimate { width: calc(100% - 12px); margin: 0 6px 8px; border-collapse: collapse; font-size: 0.75rem; }
  th { text-align: left; color: var(--muted); font-weight: normal; padding: 2px 4px; }
  td { padding: 2px 4px; border-top: 1px solid var(--line); vertical-align: top; }
  .num { text-align: right; white-space: nowrap; }
  .flag { color: var(--warn); margin-left: 4px; }
  .set { display: inline-flex; gap: 2px; margin-left: 4px; }
  .set input { width: 5em; }
  .frozen { display: block; color: var(--muted); font-size: 0.6875rem; }
</style>
