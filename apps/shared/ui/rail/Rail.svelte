<script>
  // Rail des métiers et palette du métier choisi (S14.9) : générés depuis les outils déclarés au
  // registre (`status.palette`), déjà filtrés par le mode ; une pastille par métier, dans l'ordre
  // des jetons (REQ-03), outils triés par rang avec icône, nom et raccourci (REQ-04), outil actif
  // en pastille (REQ-06).
  import Icon from "../Icon.svelte";
  import { currentTrade, tradeColor, tradeKey } from "./rail.js";

  let { trades = [], active = undefined, disabled = false, t, pick } = $props();
  let chosen = $state(undefined);
  let shown = $derived(currentTrade(trades, chosen, active));
  let palette = $derived(trades.find((x) => x.id === shown));
</script>

<div class="rail">
  <nav class="trades" aria-label={t("tool-rail")}>
    {#each trades as trade (trade.id)}
      <button
        type="button"
        class="trade"
        data-trade={trade.id}
        aria-pressed={trade.id === shown}
        title={t(tradeKey(trade.id))}
        style:--trade={tradeColor(trade.id)}
        onclick={() => (chosen = trade.id)}
      >
        <Icon id={trade.icon} size={34} />
        <span class="name">{t(tradeKey(trade.id))}</span>
      </button>
    {/each}
  </nav>
  {#if palette}
    <ul
      class="palette"
      data-palette={palette.id}
      aria-label={t("tool-palette", { trade: t(tradeKey(palette.id)) })}
      style:--trade={tradeColor(palette.id)}
    >
      {#each palette.tools as tool (tool.id)}
        <li>
          <button
            type="button"
            class="tool"
            class:active={tool.id === active}
            data-tool={tool.id}
            data-command={tool.command}
            aria-pressed={tool.id === active}
            disabled={disabled || !tool.available}
            title={tool.available ? t(`tool-${tool.id}`) : t("tool-unavailable")}
            onclick={() => pick(tool.id)}
          >
            <Icon id={tool.icon} size={28} />
            <span class="label">{t(`tool-${tool.id}`)}</span>
            {#if tool.shortcut}
              <kbd title={t("tool-shortcut", { key: tool.shortcut })}>{tool.shortcut}</kbd>
            {/if}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .rail { display: flex; height: 100%; }
  .trades {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 6px 4px;
    width: 64px;
    border-right: 1px solid var(--line);
    overflow-y: auto;
  }
  .trade {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 4px 2px;
    border: 2px solid transparent;
    border-radius: 8px;
    background: none;
  }
  .trade[aria-pressed="true"] { border-color: var(--trade); }
  .name { font-size: 10px; line-height: 1.1; text-align: center; }
  .palette {
    list-style: none;
    margin: 0;
    padding: 6px;
    flex: 1;
    overflow-y: auto;
    border-left: 3px solid var(--trade);
  }
  .tool {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 4px 6px;
    border: 0;
    border-radius: 6px;
    background: none;
    text-align: left;
  }
  .tool.active { background: var(--trade); color: var(--paper); }
  .tool:disabled { opacity: 0.45; }
  .label { flex: 1; }
  kbd { font-size: 11px; opacity: 0.8; }
</style>
