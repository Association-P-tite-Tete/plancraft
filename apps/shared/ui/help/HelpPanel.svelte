<script>
  // Panneau Aide (S25.4) : page du guide embarqué (`help.topic`), dans la langue de
  // l'interface, sans réseau (REQ-03, REQ-04). F1 l'ouvre sur l'aide du contexte (`ui_help` →
  // `help.context`, REQ-02) ; liens internes, retour, sommaire et recherche (`help.search`) ;
  // lien vers la même page en ligne (REQ-08). Le HTML vient du guide du dépôt, converti à la
  // construction, sans script.
  import { api } from "../../../desktop/ui/src/lib/api.js";
  import { INDEX, linkTarget, visit, back as goBack } from "./help.js";

  let { state: app, t } = $props();

  let page = $state(null);
  let history = $state([]);
  let query = $state("");
  let results = $state(null);
  let failed = $state(null);

  async function show(id, remember = true) {
    try {
      failed = null;
      results = null;
      page = await api.call("help.topic", { id, language: app?.lang });
      if (remember) history = visit(history, page.help_id);
    } catch (e) {
      failed = e?.message ?? String(e);
    }
  }

  // Page demandée par F1 (nouvelle à chaque appui), sinon le sommaire.
  let request = $derived(app?.help?.seq ?? 0);
  $effect(() => {
    request;
    show(app?.help?.help_id ?? INDEX);
  });

  function previous() {
    const r = goBack(history);
    history = r.history;
    if (r.id) show(r.id, false);
  }

  async function search(e) {
    e.preventDefault();
    const text = query.trim();
    if (!text) return;
    try {
      failed = null;
      results = (await api.call("help.search", { text, language: app?.lang })).results ?? [];
    } catch (err) {
      failed = err?.message ?? String(err);
    }
  }

  function follow(e) {
    const a = e.target?.closest?.("a");
    if (!a) return;
    e.preventDefault();
    const target = linkTarget(a.getAttribute("href"));
    if (target?.help) show(target.help);
    else if (target?.url) api.openUrl(target.url);
  }
</script>

<section class="help" aria-label={t("panel-help-name")} data-help-panel>
  <header>
    <button type="button" data-help-back disabled={history.length < 2} onclick={previous}>{t("help-panel-back")}</button>
    <button type="button" data-help-home onclick={() => show(INDEX)}>{t("help-panel-home")}</button>
    <form onsubmit={search}>
      <input type="search" bind:value={query} placeholder={t("help-panel-search")} aria-label={t("help-panel-search")} data-help-search />
    </form>
  </header>
  {#if failed}
    <p class="error" role="alert">{failed}</p>
  {/if}
  {#if results}
    {#if results.length}
      <ul class="results">
        {#each results as r (r.help_id)}
          <li>
            <button type="button" data-help-result={r.help_id} onclick={() => show(r.help_id)}>{r.title}</button>
            <p>{r.excerpt}</p>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="none">{t("help-panel-none")}</p>
    {/if}
  {:else if page}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
    <article data-help-page={page.help_id} lang={page.language} onclick={follow}>
      <h2>{page.title}</h2>
      {@html page.html}
    </article>
  {/if}
</section>

<style>
  .help { display: flex; flex-direction: column; gap: 6px; padding: 6px 10px; font-size: 1rem; }
  header { display: flex; flex-wrap: wrap; gap: 4px; align-items: center; }
  header form { flex: 1 1 120px; }
  header input { width: 100%; }
  article :global(img) { max-width: 100%; height: auto; }
  article :global(.help-online) { margin-top: 12px; font-size: 0.923rem; }
  /* Cible d'au moins 24 px (WCAG 2.2, 2.5.8). */
  article :global(li > a:only-child) { display: inline-block; min-height: 24px; min-width: 24px; line-height: 24px; }
  .results { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .results button { border: none; background: none; padding: 0; color: var(--accent); font-weight: 600; text-align: left; }
  .results p, .none { margin: 2px 0 0; color: var(--muted); }
  .error { color: var(--warn); }
</style>
