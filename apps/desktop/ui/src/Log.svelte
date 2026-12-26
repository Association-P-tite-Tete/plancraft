<script>
  // Journal des commandes (S14.1/REQ-04) : chaque commande, son origine (interface ou
  // assistant) et son issue ; liste virtualisée (REQ-13).
  import { api } from "./lib/api.js";
  import VirtualList from "../../../shared/ui/VirtualList.svelte";

  let { total, t, height = 0 } = $props();
</script>

<VirtualList {total} {height} follow fetch={(from, to) => api.logRows(from, to)}>
  {#snippet row(e)}
    <span class="seq">{e.seq}</span>
    <code data-command={e.command}>{e.command}</code>
    <span class="origin {e.origin}">{t(`log-origin-${e.origin}`)}</span>
    {#if e.error}<span class="err">{t("log-error", { code: e.error })}</span>{/if}
  {/snippet}
</VirtualList>

<style>
  .seq { color: var(--muted); width: 3.5em; flex: none; font-variant-numeric: tabular-nums; }
  code { font-size: 0.923rem; }
  .origin { margin-left: 8px; font-size: 0.846rem; color: var(--muted); }
  .origin.mcp { color: var(--ok); }
  .err { margin-left: 8px; color: var(--warn); font-size: 0.846rem; }
</style>
