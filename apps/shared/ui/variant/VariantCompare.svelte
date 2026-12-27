<script>
  // Variantes côte à côte (S13.3/REQ-05) : 2 à 4 variantes, chacune avec son plan au même
  // cadrage et ses indicateurs (surfaces, pièces, coût), lus par `variant.compare`.
  import { amount, defaultPick, squareMetres, toggle } from "./format.js";

  let { variants = [], lang = "fr", t, compare, show } = $props();
  let picked = $state([]);
  let result = $state(null);
  let error = $state(null);

  // Choix d'office à l'ouverture ; ensuite, celui de l'utilisateur, sans les variantes
  // supprimées entre-temps.
  let started = false;
  $effect(() => {
    const ids = variants.map((v) => v.variant_id);
    const next = started ? picked.filter((id) => ids.includes(id)) : defaultPick(variants);
    started = started || ids.length > 0;
    if (next.join(",") !== picked.join(",")) picked = next;
  });

  let valid = $derived(picked.length >= 2 && picked.length <= 4);
  let key = $derived(picked.join(",") + "|" + variants.map((v) => `${v.variant_id}:${v.changes}`).join(","));

  $effect(() => {
    key;
    if (!valid) {
      result = null;
      return;
    }
    let live = true;
    error = null;
    compare([...picked]).then(
      (r) => live && (result = r),
      (e) => live && (error = e?.message ?? String(e)),
    );
    return () => (live = false);
  });

  const area = (mm2) => (mm2 == null ? t("variant-compare-missing") : t("variant-compare-area", { value: squareMetres(mm2, lang) }));
  const cost = (c) => (c == null ? t("variant-compare-missing") : t("variant-compare-amount", { value: amount(c, lang) }));
  const activeId = $derived(variants.find((v) => v.active)?.variant_id);
</script>

<section class="compare" data-compare>
  <h1>{t("variant-compare-title")}</h1>
  <fieldset>
    <legend>{t("variant-compare-pick")}</legend>
    {#each variants as v (v.variant_id)}
      <label>
        <input
          type="checkbox"
          data-pick={v.variant_id}
          checked={picked.includes(v.variant_id)}
          disabled={!picked.includes(v.variant_id) && picked.length >= 4}
          onchange={() => (picked = toggle(variants, picked, v.variant_id))}
        />
        {v.name}
      </label>
    {/each}
  </fieldset>
  {#if !valid}
    <p class="hint" data-count>{t("variant-compare-count", { count: picked.length })}</p>
  {:else if error}
    <p class="error" role="alert">{error}</p>
  {:else if result}
    <div class="cards" style:--n={result.variants.length}>
      {#each result.variants as f (f.variant_id)}
        <article data-variant-card={f.variant_id} class:active={f.variant_id === activeId}>
          <h2>{f.name}</h2>
          {#if f.plan_png}
            <img src={`data:image/png;base64,${f.plan_png}`} alt={f.name} />
          {:else}
            <p class="noimg">{t("variant-compare-no-image")}</p>
          {/if}
          <dl>
            <dt>{t("variant-compare-habitable")}</dt><dd data-figure="habitable">{area(f.habitable_mm2)}</dd>
            <dt>{t("variant-compare-floor")}</dt><dd data-figure="floor">{area(f.floor_mm2)}</dd>
            <dt>{t("variant-compare-rooms")}</dt><dd data-figure="rooms">{f.rooms}</dd>
            <dt>{t("variant-compare-cost")}</dt><dd data-figure="cost">{cost(f.estimate_ht_cents)}</dd>
          </dl>
          {#if f.variant_id === activeId}
            <p class="shown">{t("variant-compare-active")}</p>
          {:else}
            <button type="button" data-show={f.variant_id} onclick={() => show(f.variant_id)}>
              {t("variant-compare-show")}
            </button>
          {/if}
        </article>
      {/each}
    </div>
  {/if}
</section>

<style>
  .compare { flex: 1 1 auto; min-height: 0; overflow-y: auto; padding: 12px; }
  h1 { font-size: 1.231rem; margin: 0 0 8px; }
  fieldset { display: flex; flex-wrap: wrap; gap: 12px; border: 0; padding: 0; margin: 0 0 12px; }
  .cards { display: grid; grid-template-columns: repeat(var(--n), minmax(0, 1fr)); gap: 12px; }
  article { border: 1px solid var(--line); border-radius: var(--radius-medium); padding: 8px; }
  article.active { border-color: var(--ink); }
  h2 { font-size: 1.077rem; margin: 0 0 6px; }
  img { width: 100%; height: auto; display: block; background: var(--surface-paper); }
  .noimg, .hint { color: var(--muted); }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 2px 8px; margin: 8px 0; }
  dt { color: var(--muted); }
  dd { margin: 0; text-align: right; font-variant-numeric: tabular-nums; }
  .shown { font-weight: 600; margin: 0; }
</style>
