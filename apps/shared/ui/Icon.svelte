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
  .icon :global(svg) {
    width: 100%;
    height: 100%;
  }
</style>
