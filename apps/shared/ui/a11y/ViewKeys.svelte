<script>
  // Vue de dessin au clavier, application de bureau (S14.14/REQ-01). La vue est dessinée hors de
  // la page : ce relais prend le focus à sa place, l'annonce au lecteur d'écran et passe chaque
  // touche à l'application.
  import { viewKey } from "./keys.js";

  let { t, onkey } = $props();

  function keydown(e) {
    const key = viewKey(e);
    if (!key) return;
    e.preventDefault();
    e.stopPropagation();
    onkey(key);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="viewkeys"
  role="application"
  tabindex="0"
  aria-label={t("web-view")}
  aria-describedby="viewkeys-hint"
  data-region-focus
  data-view-keys
  onkeydown={keydown}
>
  <span id="viewkeys-hint">{t("a11y-view-hint")}</span>
</div>

<style>
  .viewkeys { position: absolute; inset: 0; pointer-events: none; display: flex; justify-content: flex-end; align-items: center; }
  .viewkeys span { visibility: hidden; padding: 2px 8px; background: var(--paper); color: var(--ink); white-space: nowrap; }
  .viewkeys:focus span { visibility: visible; }
</style>
