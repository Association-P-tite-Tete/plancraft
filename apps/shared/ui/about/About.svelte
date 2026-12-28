<script>
  // À propos de PlanCraft : version à copier pour signaler un défaut, association, licence et
  // site. Tout vient de `app.about`, le même contenu qu'en ligne de commande.
  import { onMount } from "svelte";
  import { api } from "../../../desktop/ui/src/lib/api.js";
  import { copyText } from "../clipboard.js";
  import logo from "../../../desktop/icons/128x128@2x.png";

  let { t } = $props();

  let about = $state(null);
  let error = $state(null);
  let copied = $state(false);

  onMount(async () => {
    try {
      about = await api.call("app.about");
    } catch (e) {
      error = e?.message ?? String(e);
    }
  });

  function site(e) {
    e.preventDefault();
    // Barre finale : l'adresse admise par `ui_open_url`.
    api.openUrl(`${about.site}/`);
  }
</script>

<section class="about" aria-label={t("about-menu")} data-about>
  <img src={logo} alt="" width="88" height="88" />
  {#if about}
    <h1>{about.name}</h1>
    <p class="version" title={about.summary} data-about-version>{t("about-version", { version: about.version })}</p>
    <button type="button" data-about-copy onclick={async () => (copied = await copyText(about.summary))}>
      <span aria-live="polite">{t(copied ? "about-copied" : "about-copy")}</span>
    </button>
    <p class="muted">{t("about-copy-hint")}</p>
    <p class="publisher">{t("about-publisher", { publisher: about.publisher })}</p>
    <p class="muted">{t("about-license")}</p>
    <a href="{about.site}/" data-about-site onclick={site}>{t("about-site")}</a>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .about { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 28px 24px; text-align: center; color: var(--ink); background: var(--paper); min-height: 100%; }
  h1 { font-family: var(--font-title); font-size: 1.846rem; margin: 8px 0 0; }
  p { margin: 0; }
  .version { font-size: 1.154rem; user-select: text; -webkit-user-select: text; }
  button { margin-top: 6px; padding: 6px 14px; border-color: var(--line); background: var(--surface-panel); }
  button:hover { background: var(--surface-hover); }
  .publisher { margin-top: 14px; }
  .muted { color: var(--muted); }
  a { color: var(--accent); padding: 4px; }
</style>
