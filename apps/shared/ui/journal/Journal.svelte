<script>
  // Panneau Journal (S14.11) : opérations de l'historique du projet, la plus récente en tête,
  // avec commande, résumé traduit et origine (REQ-01, REQ-02) ; liste virtualisée (REQ-07) ;
  // survol = objets surlignés dans la vue (REQ-06) ; « Revenir ici » = `history.undo {to}`
  // (REQ-04). Aucune logique métier : l'application fournit les lignes et exécute les actions.
  import VirtualList from "../VirtualList.svelte";

  let {
    total = 0,
    // Change à chaque modification de l'historique (nombre d'opérations, annulations) : les
    // lignes visibles sont redemandées, la nouvelle opération paraît en tête (REQ-03).
    version = "",
    t,
    rows,
    onUndoTo = () => {},
    onHover = () => {},
    height = 0,
  } = $props();

  let fetch = $derived(((v) => (from, to) => rows(from, to, v))(version));
  let hovered = null;

  function hover(opId) {
    if (hovered === opId) return;
    hovered = opId;
    onHover(opId);
  }
</script>

{#if total === 0}
  <p class="empty" data-journal-empty>{t("journal-empty")}</p>
{:else}
  <VirtualList {total} {height} {fetch}>
    {#snippet row(op)}
      <div
        class="op"
        class:undone={op.undone}
        data-op={op.op_id}
        role="group"
        aria-label={op.summary}
        onmouseenter={() => hover(op.op_id)}
        onmouseleave={() => hover(null)}
        onfocusin={() => hover(op.op_id)}
        oncontextmenu={(e) => {
          e.preventDefault();
          onUndoTo(op.op_id);
        }}
      >
        <code data-command={op.command}>{op.command}</code>
        <span class="summary">{op.summary}</span>
        <span class="origin {op.origin}" data-origin={op.origin}>{t(`journal-origin-${op.origin}`)}</span>
        {#if op.undone}<span class="sr">{t("journal-undone")}</span>{/if}
        <button
          type="button"
          class="back"
          data-back={op.op_id}
          title={t("journal-back-here-hint")}
          onclick={() => onUndoTo(op.op_id)}
        >
          {t("journal-back-here")}
        </button>
      </div>
    {/snippet}
  </VirtualList>
{/if}

<style>
  .empty { color: var(--muted); margin: 4px 10px; }
  .op { display: flex; align-items: center; gap: 8px; width: 100%; min-width: 0; }
  .op.undone { color: var(--muted); text-decoration: line-through; }
  code { font-family: var(--font-mono); font-size: 0.923rem; flex: none; }
  .summary { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .origin { font-size: 0.846rem; color: var(--muted); flex: none; text-decoration: none; }
  .origin.agent { color: var(--ok); font-weight: 600; }
  .back { opacity: 0; font-size: 0.846rem; padding: 0 4px; flex: none; text-decoration: none; }
  .op:hover .back, .op:focus-within .back { opacity: 1; }
  :global(.viewport.large) .op { width: max-content; }
  :global(.viewport.large) .summary { overflow: visible; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
</style>
