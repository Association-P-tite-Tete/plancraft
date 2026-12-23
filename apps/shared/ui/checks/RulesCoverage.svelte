<script>
  // Règles du pays comparées au plan, et règles en vigueur sans contrôle automatique : une liste
  // de résultats vide ne se lit jamais « tout est conforme ». Dépli d'une règle : son texte.
  import Icon from "../Icon.svelte";

  let { rules, explained = {}, t, onExplain = () => {} } = $props();
  let open = $state({});
  let compared = $derived(rules.evaluated.filter((r) => r.objects > 0).length);

  function toggle(id) {
    open[id] = !open[id];
    if (open[id]) onExplain(id);
  }
</script>

<div class="coverage" data-checks-rules>
  <p data-rules-evaluated={compared}>{t("panel-checks-rules-evaluated", { count: compared })}</p>
  {#if rules.not_evaluated.length}
    <details data-rules-not-evaluated={rules.not_evaluated.length}>
      <summary>{t("panel-checks-rules-not-evaluated", { count: rules.not_evaluated.length })}</summary>
      <p>{t("panel-checks-rules-hint")}</p>
      <ul>
        {#each rules.not_evaluated as r (r.rule_id)}
          <li>
            <button type="button" data-rule-explain-toggle={r.rule_id} aria-expanded={Boolean(open[r.rule_id])} onclick={() => toggle(r.rule_id)}>
              <Icon id="chev" size={12} />{r.rule_id}
            </button>
            {#if r.checked_by}<span>{t("panel-checks-rules-by", { source: r.checked_by })}</span>{/if}
            {#if r.status === "unverified"}<em data-rule-unverified>{t("checks-rule-unverified")}</em>{/if}
            {#if open[r.rule_id] && explained[r.rule_id]}<p>{explained[r.rule_id].summary}</p>{/if}
          </li>
        {/each}
      </ul>
    </details>
  {/if}
</div>

<style>
  .coverage { margin: 4px 10px 8px; font-size: 0.75rem; color: var(--muted); }
  p { margin: 2px 0; }
  summary { min-height: 24px; line-height: 24px; cursor: pointer; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { border-top: 1px solid var(--line); padding: 2px 0; }
  button { min-height: 24px; padding: 0 2px; border: none; font-size: 0.6875rem; }
  em { color: var(--warn); margin-left: 4px; }
</style>
