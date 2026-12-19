<script>
  // Panneau latéral : inspecteur en haut, bibliothèque d'objets (S14.4), journal des commandes
  // en bas.
  import Inspector from "./Inspector.svelte";
  import Library from "./Library.svelte";
  import Log from "./Log.svelte";
  import ReplaceAll from "./ReplaceAll.svelte";
  import Journal from "../../../shared/ui/journal/Journal.svelte";
  import { api } from "./lib/api.js";
  let { state: app, t, run } = $props();
  // Journal (S14.11) : historique du projet par défaut, commandes exécutées (S14.1) en second.
  let tab = $state("history");
  let version = $derived(`${app.status.history_len ?? 0}:${app.status.history_applied ?? 0}`);
</script>

<section class="inspector" aria-label={t("inspector-title")}>
  <h2>{t("inspector-title")}</h2>
  <Inspector form={app.inspector} selected={app.selection_count} phases={app.status.phases} {t} {run} />
  <ReplaceAll options={app.replace} {t} {run} />
</section>
<section class="library" aria-label={t("panel-library-title")}>
  <h2>{t("panel-library-title")}</h2>
  <Library open={Boolean(app.status.project)} selected={app.selection_count} {t} {run} />
</section>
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
  .inspector { flex: 1 1 35%; overflow: auto; border-bottom: 1px solid var(--line); }
  .library { flex: 1 1 40%; overflow: auto; border-bottom: 1px solid var(--line); }
  .log { flex: 1 1 25%; display: flex; flex-direction: column; min-height: 0; }
  .tabs { display: flex; gap: 2px; margin: 6px 10px 4px; }
  .tabs button { font-family: var(--font-title); font-size: 12px; text-transform: uppercase; letter-spacing: 0.04em; color: var(--muted); }
  .tabs button[aria-selected="true"] { color: var(--ink); border-color: var(--accent); }
</style>
