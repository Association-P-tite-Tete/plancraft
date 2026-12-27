<script>
  // Menu contextuel de la sélection (S24.17/REQ-11) : entrées traduites, raccourcis et sous-menus
  // fournis par l'application ; le menu ne fait que les montrer et rendre l'action choisie.
  // Flèches, Entrée et Échap au clavier.
  import { shortcutLabel } from "../a11y/keys.js";

  let { entries = [], x = 0, y = 0, label = "", t = (k) => k, onaction = () => {}, onclose = () => {} } = $props();

  let menu = $state();
  /** Entrée dont le sous-menu est ouvert. */
  let open = $state(null);

  $effect(() => {
    menu?.querySelector("button:not(:disabled)")?.focus();
  });

  function choose(entry) {
    if (!entry.enabled) return;
    if (entry.children?.length) {
      open = open === entry.id ? null : entry.id;
      return;
    }
    onclose();
    onaction(entry.id);
  }

  function keydown(e) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      if (open) open = null;
      else onclose();
    } else if (step) {
      e.preventDefault();
      const items = [...menu.querySelectorAll("button:not(:disabled)")];
      const i = items.indexOf(document.activeElement);
      items[(i + step + items.length) % items.length]?.focus();
    }
  }
</script>

<!-- Clic ailleurs : le menu se ferme sans rien faire. -->
<div class="away" role="presentation" data-context-away onpointerdown={onclose} oncontextmenu={(e) => { e.preventDefault(); onclose(); }}></div>
<div bind:this={menu} class="menu" role="menu" tabindex="-1" aria-label={label} data-context-menu style:left="{x}px" style:top="{y}px" onkeydown={keydown}>
  {#each entries as entry (entry.id)}
    <button
      type="button"
      role="menuitem"
      data-entry={entry.id}
      disabled={!entry.enabled}
      aria-haspopup={entry.children?.length ? "menu" : undefined}
      aria-expanded={entry.children?.length ? open === entry.id : undefined}
      onclick={() => choose(entry)}
    >
      <span>{entry.label}</span>
      {#if entry.shortcut}<kbd>{shortcutLabel(entry.shortcut, t)}</kbd>{/if}
      {#if entry.children?.length}<span aria-hidden="true">›</span>{/if}
    </button>
    {#if open === entry.id}
      <div class="sub" role="group" aria-label={entry.label}>
        {#each entry.children as child (child.id)}
          <button type="button" role="menuitem" data-entry={child.id} disabled={!child.enabled} onclick={() => choose(child)}>
            <span>{child.label}</span>
          </button>
        {/each}
      </div>
    {/if}
  {/each}
</div>

<style>
  .away { position: fixed; inset: 0; z-index: 4; }
  .menu { position: fixed; z-index: 5; min-width: 180px; padding: 4px; background: var(--paper); border: 1px solid var(--line); border-radius: var(--radius-medium); outline: none; }
  button { display: flex; gap: 12px; align-items: center; justify-content: space-between; width: 100%; padding: 4px 8px; border: 0; background: none; text-align: left; }
  button:hover:not(:disabled), button:focus-visible { background: var(--surface-pressed); }
  kbd { color: var(--muted); font: inherit; font-size: 0.923rem; }
  .sub { padding-left: 12px; }
</style>
