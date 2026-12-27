<script>
  // Choix d'un type par petits dessins (S15.10/REQ-02, REQ-10, REQ-11) : un dessin et son nom
  // par type, bordure `selection` sur celui choisi. Les flèches parcourent, Entrée ou Espace
  // choisit : parcourir ne modifie rien.
  import Icon from "../Icon.svelte";

  /** `items` : `[{ value, name_key, icon }]`. */
  let { legend, items, value, disabled = false, t, pick } = $props();
  let root = $state(null);
  let focused = $state(null);

  let chosen = $derived(items.findIndex((x) => x.value === value));
  // Un seul arrêt de tabulation : le dessin parcouru, sinon le type choisi, sinon le premier.
  let stop = $derived(focused ?? Math.max(chosen, 0));

  const STEPS = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 };

  function keys(e, i) {
    let next = null;
    if (e.key in STEPS) next = (i + STEPS[e.key] + items.length) % items.length;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = items.length - 1;
    // Entrée et Espace restent au bouton ; aucune de ces touches ne part vers les raccourcis.
    if (next !== null || e.key === "Enter" || e.key === " ") e.stopPropagation();
    if (next === null) return;
    e.preventDefault();
    focused = next;
    root.querySelectorAll("[role=radio]")[next].focus();
  }
</script>

<div class="types" role="radiogroup" aria-label={legend} bind:this={root} onfocusout={(e) => root?.contains(e.relatedTarget) || (focused = null)}>
  <span class="legend" aria-hidden="true">{legend}</span>
  <div class="grid">
    {#each items as x, i (x.value)}
      <button
        type="button"
        role="radio"
        data-type={x.value}
        aria-checked={i === chosen}
        tabindex={i === stop ? 0 : -1}
        {disabled}
        onkeydown={(e) => keys(e, i)}
        onclick={() => pick(x.value)}
      >
        <Icon id={x.icon} size={44} />
        <span class="name">{t(x.name_key)}</span>
      </button>
    {/each}
  </div>
</div>

<style>
  .types { display: grid; gap: 4px; }
  .legend { color: var(--muted); }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
    gap: 6px;
  }
  button {
    display: grid;
    justify-items: center;
    align-content: start;
    gap: 2px;
    padding: 6px 4px;
    background: var(--paper);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--radius-medium);
  }
  button[aria-checked="true"] {
    border-color: var(--selection);
    box-shadow: inset 0 0 0 1px var(--selection);
  }
  .name {
    font-size: 0.923rem;
    line-height: 1.2;
    text-align: center;
    overflow-wrap: anywhere;
  }
</style>
