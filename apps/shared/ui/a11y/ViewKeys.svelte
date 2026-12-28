<script>
  // Vue de dessin au clavier, application de bureau (S14.14/REQ-01). La vue est dessinée hors de
  // la page : ce relais prend le focus à sa place, l'annonce au lecteur d'écran et passe chaque
  // touche à l'application.
  import { isCombo, shortcutOf, viewKey } from "./keys.js";

  /** `hint` : aide propre au moment (visite de la 3D), lue mais pas affichée : la bande porte déjà
   *  le bouton allumé. `tab` : l'outil en cours lit Tab (sens d'une cote), qui ne change pas de zone. */
  let { t, onkey, hint = null, tab = false } = $props();

  function keydown(e) {
    const plainTab = e.key === "Tab" && !e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey;
    const key = tab && plainTab ? "Tab" : viewKey(e);
    if (!key) {
      // Raccourci d'un outil (S25.3) ; un raccourci de menu, lui, revient au système.
      const combo = shortcutOf(e);
      if (isCombo(combo)) onkey(combo);
      return;
    }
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
  onblur={(e) => e.currentTarget.removeAttribute("data-quiet")}
>
  <span id="viewkeys-hint" class:read={hint}>{hint ?? t("a11y-view-hint")}</span>
</div>

<style>
  .viewkeys { position: absolute; inset: 0; pointer-events: none; display: flex; align-items: center; }
  .viewkeys span { visibility: hidden; margin-left: auto; padding: 2px 8px; background: var(--paper); color: var(--ink); white-space: nowrap; }
  .viewkeys:focus:not(:global([data-quiet])) span:not(.read) { visibility: visible; }
  .viewkeys:global([data-quiet]) { outline: none; }
</style>
