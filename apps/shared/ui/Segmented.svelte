<script>
  // Choix groupé (S24.25) : quelques valeurs côte à côte, celle qui vaut est pleine.
  // `items` : `{ id, label, title?, attrs? }` ; `attrs` donne les repères propres à l'appelant.
  let { items = [], value, label, pick = () => {}, disabled = false, fill = false, ...rest } = $props();
</script>

<div class="segmented" class:fill role="group" aria-label={label} {...rest}>
  {#each items as item (item.id)}
    <button
      type="button"
      aria-pressed={item.id === value}
      title={item.title}
      {disabled}
      {...item.attrs ?? {}}
      onclick={() => item.id !== value && pick(item.id)}
    >
      {item.label}
    </button>
  {/each}
</div>

<style>
  .segmented { display: inline-flex; flex: none; overflow: hidden; border: 1px solid var(--line); border-radius: var(--radius-large); background: var(--surface-field); }
  .fill { display: flex; }
  button { min-height: 30px; padding: var(--space-s) var(--space-l); border: 0; border-radius: 0; background: transparent; color: var(--ink); font-weight: 500; white-space: nowrap; justify-content: center; }
  .fill button { flex: 1 1 0; }
  button:hover { background: var(--surface-hover); }
  button[aria-pressed="true"] { background: var(--ink); color: var(--surface-panel); font-weight: 600; }
  button:focus-visible { outline-offset: -3px; }
  button[aria-pressed="true"]:focus-visible { outline-color: var(--surface-panel); }
</style>
