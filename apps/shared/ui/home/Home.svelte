<script>
  // Écran d'accueil (S25.1) : affiché à la place de la vue plan quand aucun projet n'est ouvert
  // (REQ-01), le même au bureau et dans le navigateur (INV-2). Colonne Récents (vignette, nom,
  // date ; fichier disparu grisé avec Oublier, REQ-04) et colonne Commencer (Nouveau projet,
  // Ouvrir, gabarits, REQ-07). Données lues par l'application (`recent.list`, `template.list`,
  // `prefs.get`) ; libellés par clés `home-*` (INV-6).
  import NewProject from "./NewProject.svelte";

  let { home, t, lang = "fr", onOpenRecent, onOpenFile, onForget, onCreate, onCancel = null } = $props();

  // Assistant ouvert, avec le gabarit choisi depuis la colonne Commencer.
  let wizard = $state(null);

  const date = (iso) => {
    try {
      return new Intl.DateTimeFormat(lang, { dateStyle: "medium", timeStyle: "short" }).format(new Date(iso));
    } catch {
      return iso;
    }
  };
</script>

{#if wizard}
  <NewProject
    {home}
    {t}
    {lang}
    template={wizard.template}
    onCreate={async (answers) => {
      await onCreate(answers);
      wizard = null;
    }}
    onCancel={() => (wizard = null)}
  />
{:else}
  <div class="home" data-home>
    <section class="recent" data-home-recent>
      <h2>{t("home-recent")}</h2>
      {#if (home?.recent ?? []).length === 0}
        <p class="empty">{t("home-recent-empty")}</p>
      {:else}
        <ul>
          {#each home.recent as r (r.path)}
            <li class:missing={!r.exists} data-recent={r.path} data-exists={r.exists}>
              <button type="button" class="open" disabled={!r.exists} onclick={() => onOpenRecent(r.path)} title={r.path}>
                {#if r.thumbnail}
                  <img src={`data:image/png;base64,${r.thumbnail}`} width="128" height="96" alt="" />
                {:else}
                  <span class="nothumb"></span>
                {/if}
                <span class="name">{r.name}</span>
                <span class="date">{date(r.opened_at)}</span>
                {#if !r.exists}
                  <span class="gone">{t("home-recent-missing")}</span>
                {/if}
              </button>
              {#if !r.exists}
                <button type="button" data-recent-forget onclick={() => onForget(r.path)}>{t("home-forget")}</button>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>
    <section class="start" data-home-start>
      <h2>{t("home-start")}</h2>
      <button type="button" class="primary" data-home-new onclick={() => (wizard = { template: "" })}>
        {t("home-new")}
      </button>
      <button type="button" data-home-open onclick={onOpenFile}>{t("home-open")}</button>
      {#if onCancel && home?.open}
        <button type="button" data-home-back onclick={onCancel}>{t("home-back")}</button>
      {/if}
      <h3>{t("home-templates")}</h3>
      <ul class="templates">
        {#each home?.templates ?? [] as tpl (tpl.template_id)}
          <li>
            <button type="button" data-home-template={tpl.template_id} onclick={() => (wizard = { template: tpl.template_id })}>
              <span>{tpl.name}</span>
              <small>{t(`home-template-source-${tpl.source}`)}</small>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  </div>
{/if}

<style>
  .home { display: grid; grid-template-columns: 2fr 1fr; gap: var(--space-4, 16px); padding: var(--space-4, 16px); height: 100%; box-sizing: border-box; overflow: auto; }
  h2 { font-size: 1.1rem; margin: 0 0 8px; }
  h3 { font-size: 0.95rem; margin: 12px 0 4px; }
  ul { list-style: none; padding: 0; margin: 0; display: grid; gap: 8px; }
  .recent ul { grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); }
  .recent li { display: grid; gap: 4px; }
  .open { display: grid; gap: 2px; text-align: left; padding: 6px; border: 1px solid var(--line); border-radius: var(--radius-medium); background: var(--surface-paper); }
  img, .nothumb { width: 100%; aspect-ratio: 4 / 3; height: auto; background: var(--surface-pressed); border-radius: var(--radius-small); }
  .name { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .date, small, .empty { color: var(--muted); font-size: 0.8rem; }
  .missing { opacity: 0.55; }
  .gone { color: var(--warn); font-size: 0.8rem; }
  .start { display: grid; align-content: start; gap: 8px; }
  .templates button { display: flex; justify-content: space-between; width: 100%; }
  /* Téléphone et fenêtre étroite (S14.18) : créer ou ouvrir d'abord, les projets récents dessous. */
  @media (max-width: 700px) {
    .home { grid-template-columns: minmax(0, 1fr); align-content: start; }
    .start { order: -1; }
  }
</style>
