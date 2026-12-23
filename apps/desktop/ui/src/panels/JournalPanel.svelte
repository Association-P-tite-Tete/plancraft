<script>
  // Panneau Journal (S14.11, déclaré en S24.2) : historique du projet par défaut, commandes
  // exécutées (S14.1) en second.
  import Log from "../Log.svelte";
  import Journal from "../../../../shared/ui/journal/Journal.svelte";
  import { api } from "../lib/api.js";
  let { state: app, t, run } = $props();
  let tab = $state("history");
  let version = $derived(`${app.status.history_len ?? 0}:${app.status.history_applied ?? 0}`);
</script>

<section class="log" aria-label={t("journal-title")}>
  <div class="tabs" role="tablist">
    <button type="button" role="tab" data-tab="history" aria-selected={tab === "history"} onclick={() => (tab = "history")}>
      {t("journal-tab-history")}
    </button>
    <button type="button" role="tab" data-tab="commands" aria-selected={tab === "commands"} onclick={() => (tab = "commands")}>
      {t("journal-tab-commands")}
    </button>
  </div>
  {#if tab === "history"}
    <Journal
      total={app.status.history_len ?? 0}
      {version}
      {t}
      rows={(from, to) => api.journalRows(from, to)}
      onUndoTo={(opId) => run(api.undoTo(opId))}
      onHover={(opId) => api.hoverOp(opId)}
    />
  {:else}
    <Log total={app.status.log_len} {t} />
  {/if}
</section>

<style>
  .log { display: flex; flex-direction: column; min-height: 0; height: 100%; }
  .tabs { display: flex; gap: 2px; margin: 6px 10px 4px; }
  .tabs button { font-family: var(--font-title); font-size: 0.923rem; text-transform: uppercase; letter-spacing: 0.04em; color: var(--muted); }
  .tabs button[aria-selected="true"] { color: var(--ink); border-color: var(--accent); }
</style>
