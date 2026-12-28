<script>
  // Outils dans le volet bas du téléphone (S14.18/REQ-04) : les métiers, puis les outils du métier
  // touché ; ou une liste d'outils donnée (`tools`, relevé). Mêmes données que le rail (S14.9).
  import Icon from "../../Icon.svelte";
  import { tradeColor, tradeKey } from "../../rail/rail.js";

  let { trades = [], tools = null, active = undefined, disabled = false, t, pick } = $props();
  let chosen = $state(null);
  let trade = $derived(trades.find((x) => x.id === chosen));
  let shown = $derived(tools ?? trade?.tools);
</script>

{#if shown}
  {#if trade && !tools}
    <button type="button" class="back" data-trades-back onclick={() => (chosen = null)}>
      <Icon id="chev" size={16} />{t(tradeKey(trade.id))}
    </button>
  {/if}
  <ul class="grid" data-phone-tools={tools ? "survey" : trade.id} aria-label={trade && !tools ? t("tool-palette", { trade: t(tradeKey(trade.id)) }) : t("nav-survey")}>
    {#each shown as tool (tool.id)}
      <li>
        <button
          type="button"
          class="tool"
          data-tool={tool.id}
          data-command={tool.command}
          aria-pressed={tool.id === active}
          disabled={disabled || !tool.available}
          title={tool.available ? undefined : t("tool-unavailable")}
          onclick={() => pick(tool.id)}
        >
          <Icon id={tool.icon} size={24} />
          <span>{t(`tool-${tool.id}`)}</span>
        </button>
      </li>
    {/each}
  </ul>
{:else}
  <ul class="grid" data-phone-trades aria-label={t("tool-rail")}>
    {#each trades as x (x.id)}
      <li>
        <button type="button" class="tool" data-trade={x.id} style:--trade={tradeColor(x.id)} onclick={() => (chosen = x.id)}>
          <Icon id={x.icon} size={28} />
          <span>{t(tradeKey(x.id))}</span>
        </button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(5.4rem, 1fr)); gap: var(--space-s); margin: 0; padding: var(--space-s); list-style: none; }
  .tool { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; width: 100%; min-height: 58px; padding: var(--space-xs); border: 2px solid transparent; border-radius: var(--radius-large); background: var(--surface-paper); font-size: 0.923rem; line-height: 1.15; text-align: center; hyphens: auto; }
  .tool span { max-width: 100%; overflow-wrap: anywhere; }
  .tool[aria-pressed="true"] { border-color: var(--ink); font-weight: 600; }
  .tool:disabled { opacity: 0.45; }
  .back { display: inline-flex; align-items: center; gap: var(--space-s); margin: var(--space-xs) var(--space-s) 0; border: 0; background: none; font-weight: 600; }
  .back :global(.icon) { transform: rotate(180deg); }
</style>
