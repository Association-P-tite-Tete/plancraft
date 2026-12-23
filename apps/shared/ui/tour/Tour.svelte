<script>
  // Visite guidée (S25.6) : bulle ancrée à l'élément visé, fond assombri autour, boutons
  // Précédent, Suivant (Entrée), Passer (Échap). Aucune logique métier : l'application fournit
  // les étapes (`tour.status`) et enregistre l'état par `onState` (`tour.set`).
  import { findTarget as defaultFind, nextVisible } from "./tour.js";

  let {
    steps = [],
    t,
    // Visite affichée ; la relancer (Aide > Visite guidée) repart de la première étape.
    open = $bindable(false),
    // `onState(state, step)` : `done` à la fin, `skipped` sur Échap ou Passer.
    onState = () => {},
    find = defaultFind,
  } = $props();

  let index = $state(-1);
  let rect = $state(null);

  function show(i) {
    if (i < 0) {
      finish("done");
      return;
    }
    index = i;
    const el = find(steps[i]);
    const r = el?.getBoundingClientRect?.();
    rect = r ? { x: r.left, y: r.top, w: r.width, h: r.height } : null;
  }

  function finish(state) {
    const step = index >= 0 ? index + 1 : undefined;
    open = false;
    index = -1;
    onState(state, step);
  }

  $effect(() => {
    if (open && index < 0) {
      const first = nextVisible(steps, 0, 1, find);
      if (first < 0) finish("done");
      else show(first);
    }
  });

  function next() {
    show(nextVisible(steps, index + 1, 1, find));
  }

  function previous() {
    const i = nextVisible(steps, index - 1, -1, find);
    if (i >= 0) show(i);
  }

  function key(e) {
    if (!open || index < 0) return;
    if (e.key === "Escape") {
      e.preventDefault();
      finish("skipped");
    } else if (e.key === "Enter") {
      e.preventDefault();
      next();
    }
  }

  let last = $derived(index >= 0 && nextVisible(steps, index + 1, 1, find) < 0);
  let position = $derived(
    index < 0 ? 0 : steps.slice(0, index + 1).filter((s) => find(s)).length,
  );
  let count = $derived(open ? steps.filter((s) => find(s)).length : 0);
</script>

<svelte:window onkeydown={key} />

{#if open && index >= 0}
  {@const step = steps[index]}
  <div class="tour" data-tour-step={step.id} role="dialog" aria-modal="true" aria-labelledby="tour-title">
    {#if rect}
      <div
        class="hole"
        style:left="{rect.x - 4}px"
        style:top="{rect.y - 4}px"
        style:width="{rect.w + 8}px"
        style:height="{rect.h + 8}px"
      ></div>
    {:else}
      <div class="shade"></div>
    {/if}
    <div
      class="bubble"
      style:left={rect ? `${Math.max(8, rect.x)}px` : null}
      style:top={rect ? `${rect.y + rect.h + 12}px` : null}
    >
      <p class="progress" data-tour-progress>{t("tour-progress", { step: position, count })}</p>
      <h2 id="tour-title">{t(step.title_key)}</h2>
      <p>{t(step.body_key)}</p>
      <div class="actions">
        <button type="button" data-tour-skip onclick={() => finish("skipped")}>{t("tour-skip")}</button>
        <button type="button" data-tour-previous disabled={position <= 1} onclick={previous}>
          {t("tour-previous")}
        </button>
        <button type="button" data-tour-next class="primary" onclick={next}>
          {last ? t("tour-finish") : t("tour-next")}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .tour {
    position: fixed;
    inset: 0;
    z-index: 1000;
  }
  .shade {
    position: absolute;
    inset: 0;
    background: rgb(0 0 0 / 0.45);
  }
  /* Trou autour de l'élément visé : l'ombre portée assombrit tout le reste. */
  .hole {
    position: absolute;
    border-radius: var(--radius-md, 6px);
    box-shadow: 0 0 0 9999px rgb(0 0 0 / 0.45);
    pointer-events: none;
  }
  .bubble {
    position: absolute;
    left: 50%;
    top: 30%;
    max-width: 22rem;
    padding: var(--space-md, 12px);
    border-radius: var(--radius-md, 6px);
    background: var(--surface-raised, #fff);
    color: var(--ink, #1b1b1b);
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.25);
  }
  .bubble h2 {
    margin: 0 0 0.25rem;
    font-size: 1rem;
  }
  .progress {
    margin: 0;
    font-size: 0.8rem;
    opacity: 0.7;
  }
  .actions {
    display: flex;
    gap: 0.5rem;
    justify-content: flex-end;
    margin-top: 0.75rem;
  }
  .actions [data-tour-skip] {
    margin-right: auto;
  }
</style>
