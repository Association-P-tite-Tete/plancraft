<script>
  // Règles du pays comparées au plan, règles sans objet à comparer, règles sans contrôle
  // automatique et règles hors du profil : une liste de résultats vide ne se lit jamais « tout est
  // conforme ». Dépli d'une règle : son texte.
  import Icon from "../Icon.svelte";

  // `regulatory` faux : seuls des conseils ont été comparés, pas des règles du pays.
  let { rules, regulatory = true, explained = {}, t, onExplain = () => {} } = $props();
  let open = $state({});
  let compared = $derived(rules.evaluated.filter((r) => r.objects > 0).length);
  let outside = $derived(rules.out_of_profile ?? []);
  let notes = $derived([...new Set(outside.map((r) => r.note_key).filter(Boolean))]);
  let lists = $derived(
    [
      { id: "no-object", items: rules.evaluated.filter((r) => r.objects === 0) },
      { id: "not-evaluated", items: rules.not_evaluated, hint: "panel-checks-rules-hint" },
      { id: "out-of-profile", items: outside },
    ].filter((l) => l.items.length),
  );

  function toggle(id) {
    open[id] = !open[id];
    if (open[id]) onExplain(id);
  }
</script>

<div class="coverage" data-checks-rules>
  <p data-rules-evaluated={compared}>{t(regulatory ? "panel-checks-rules-evaluated" : "panel-checks-advice-evaluated", { count: compared })}</p>
  {#each notes as n (n)}
    <p class="note" data-rules-note={n}>{t(n)}</p>
  {/each}
  {#each lists as l (l.id)}
    <details data-rules-list={l.id}>
      <summary>{t(`panel-checks-rules-${l.id}`, { count: l.items.length })}</summary>
      {#if l.hint}<p>{t(l.hint)}</p>{/if}
      <ul>
        {#each l.items as r (r.rule_id)}
          <li>
            <button type="button" data-rule-explain-toggle={r.rule_id} aria-expanded={Boolean(open[r.rule_id])} onclick={() => toggle(r.rule_id)}>
              <Icon id="chev" size={12} />{r.rule_id}
            </button>
            {#if r.checked_by}<span>{t("panel-checks-rules-by", { source: r.checked_by })}</span>{/if}
            {#if r.profiles}<span>{t("panel-checks-rules-profiles", { profiles: r.profiles.map((p) => t(`profile-${p}`)).join(", ") })}</span>{/if}
            {#if r.status === "unverified"}<em data-rule-unverified>{t("checks-rule-unverified")}</em>{/if}
            {#if open[r.rule_id] && explained[r.rule_id]}<p>{explained[r.rule_id].summary}</p>{/if}
          </li>
        {/each}
      </ul>
    </details>
  {/each}
</div>

<style>
  .coverage { margin: 4px 10px 8px; font-size: 0.75rem; color: var(--muted); }
  p { margin: 2px 0; }
  .note { color: var(--warn); }
  summary { min-height: 24px; line-height: 24px; cursor: pointer; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { border-top: 1px solid var(--line); padding: 2px 0; }
  button { min-height: 24px; padding: 0 2px; border: none; font-size: 0.6875rem; }
  em { color: var(--warn); margin-left: 4px; }
</style>
