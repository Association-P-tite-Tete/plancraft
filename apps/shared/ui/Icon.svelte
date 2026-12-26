<script>
  // Composant Icône (S14.8) : dessin du manifeste par identifiant, inséré dans le document,
  // encre au jeton `ink` du thème (REQ-01, REQ-07), repli et avertissement si inconnu (REQ-02).
  // `label` : nom accessible déjà traduit (clé `icon-<id>-name`) ; sans lui, l'icône est décorative.
  import { markup } from "./icons.js";

  let { id, size = 20, label = undefined } = $props();
  let svg = $derived(markup(id));
</script>

<span
  class="icon"
  class:badge={id?.startsWith("metier-")}
  data-icon={id}
  role={label ? "img" : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : "true"}
  style:width="{size}px"
  style:height="{size}px"
>
  <!-- Fichiers du dépôt, contrôlés en CI (scripts/checks/icons_lint.py). -->
  {@html svg}
</span>

<style>
  .icon {
    display: inline-flex;
    flex: none;
    color: var(--ink);
  }
  /* Pastille de métier : dessin blanc sur fond foncé dans les deux thèmes. */
  .icon.badge { color: var(--icon-badge); }
  .icon :global(svg) {
    width: 100%;
    height: 100%;
  }
</style>
