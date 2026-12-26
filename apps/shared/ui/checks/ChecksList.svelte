<script>
  // Résultats des contrôles groupés par gravité avec leur compte (REQ-08) ; clic : aller à
  // l'objet (REQ-09) ; dépli : explication de la règle (REQ-10) ; mention « Règle non
  // vérifiée » (REQ-11). La gravité se lit aussi en texte, jamais par la seule couleur.
  import Icon from "../Icon.svelte";
  import { bySeverity, message, sourceKey } from "./checks.js";

  let { findings = [], explained = {}, lang = "fr", checked = true, t, onPick = () => {}, onExplain = () => {} } = $props();
  let open = $state({});
  let groups = $derived(bySeverity(findings));

  function toggle(i, f) {
    open[i] = !open[i];
    if (open[i] && f.rule_id) onExplain(f.rule_id);
  }
</script>

{#if !findings.length && checked}
  <p class="empty" data-checks-empty>{t("panel-checks-empty")}</p>
{/if}
{#each groups as g (g.severity)}
  <section class="group" data-checks-group={g.severity}>
    <h3>{t(`panel-checks-severity-${g.severity}`)} <span data-checks-count>({g.count})</span></h3>
    <ul>
      {#each g.items as f, i (i)}
        {@const key = `${g.severity}-${i}`}
        <li data-finding={f.source}>
          <button type="button" class="pick" data-finding-pick onclick={() => onPick(f)} title={t("panel-checks-pick-hint")}>
            {message(t, f, lang)}
          </button>
          <span class="source">{t(sourceKey(f.source))}</span>
          {#if f.rule_status === "unverified"}
            <em class="unverified" data-rule-unverified><Icon id="alert" size={12} />{t("checks-rule-unverified")}</em>
          {/if}
          {#if f.rule_id}
            <button type="button" class="more" data-finding-explain aria-expanded={Boolean(open[key])} onclick={() => toggle(key, f)}>
              <Icon id="chev" size={12} />{f.rule_id}
            </button>
            {#if open[key] && explained[f.rule_id]}
              {@const r = explained[f.rule_id]}
              <div class="explain" data-rule-explain>
                <p>{r.summary}</p>
                <p class="ref">
                  {r.source?.text}{#if r.source?.article}, {r.source.article}{/if}
                  · {t("panel-checks-version", { version: r.source?.version ?? "" })}
                  {#if r.verified_on}· {t("panel-checks-verified-on", { date: r.verified_on })}{/if}
                </p>
                {#if r.source?.url}<a href={r.source.url} target="_blank" rel="noreferrer">{r.source.url}</a>{/if}
              </div>
            {/if}
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/each}

<style>
  .group { margin: 0 6px 8px; }
  h3 { font-size: 0.75rem; margin: 6px 4px; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { border-top: 1px solid var(--line); padding: 3px 4px; font-size: 0.75rem; }
  .pick { min-height: 24px; padding: 0; border: none; text-align: left; display: inline-block; }
  .source { color: var(--muted); margin-left: 4px; font-size: 0.6875rem; }
  .unverified { display: inline-flex; gap: 2px; align-items: center; margin-left: 4px; color: var(--warn); }
  .more { min-height: 24px; font-size: 0.6875rem; color: var(--muted); padding: 0 2px; }
  .explain { margin: 4px 0 2px 8px; color: var(--ink); }
  .explain p { margin: 2px 0; }
  .ref { color: var(--muted); font-size: 0.6875rem; }
  .empty { color: var(--muted); padding: 10px; }
</style>
