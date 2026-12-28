<script>
  // Rail des métiers et palette du métier choisi (S14.9) : générés depuis les outils déclarés au
  // registre (`status.palette`), déjà filtrés par le mode ; une pastille par métier, dans l'ordre
  // des jetons (REQ-03), outils triés par rang avec icône, nom et raccourci (REQ-04), outil actif
  // en pastille (REQ-06).
  import { untrack } from "svelte";
  import { shortcutLabel } from "../a11y/keys.js";
  import Icon from "../Icon.svelte";
  import { currentTrade, tradeColor, tradeKey } from "./rail.js";

  let { trades = [], active = undefined, roof = false, disabled = false, t, pick } = $props();
  let chosen = $state(undefined);
  // Toiture choisie dans les niveaux (S24.23/REQ-06) : sa palette s'ouvre, et se referme avec elle.
  $effect(() => {
    if (roof) chosen = "roof";
    else if (untrack(() => chosen) === "roof") chosen = undefined;
  });
  let shown = $derived(currentTrade(trades, chosen, active));
  let palette = $derived(trades.find((x) => x.id === shown));

  // Infobulle enrichie (S25.4/REQ-09) : après 800 ms de survol d'un outil, son nom, son raccourci
  // et la première phrase de sa page d'aide.
  const TOOLTIP_DELAY_MS = 800;
  let hint = $state(null);
  let timer;
  function hover(tool) {
    clearTimeout(timer);
    timer = setTimeout(() => (hint = tool.id), TOOLTIP_DELAY_MS);
  }
  function leave() {
    clearTimeout(timer);
    hint = null;
  }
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
        <Icon id={trade.icon} size={36} />
        <span class="name">{t(tradeKey(trade.id))}</span>
      </button>
    {/each}
  </nav>
  {#if palette}
    <div class="drawer">
    <h2>{t(tradeKey(palette.id))}</h2>
    <!-- Sans projet, tous les outils sont éteints : la liste, qui peut défiler, prend le foyer. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <ul
      class="palette"
      data-palette={palette.id}
      tabindex={disabled ? 0 : undefined}
      aria-label={t("tool-palette", { trade: t(tradeKey(palette.id)) })}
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
            onpointerenter={() => hover(tool)}
            onpointerleave={leave}
            onfocus={() => hover(tool)}
            onblur={leave}
            aria-describedby={hint === tool.id ? `hint-${tool.id}` : undefined}
          >
            <Icon id={tool.icon} size={24} />
            <span class="label">{t(`tool-${tool.id}`)}</span>
            {#if tool.shortcut}
              <kbd title={t("tool-shortcut", { key: shortcutLabel(tool.shortcut, t) })}>{shortcutLabel(tool.shortcut, t)}</kbd>
            {/if}
          </button>
          {#if hint === tool.id}
            <div class="hint" role="tooltip" id="hint-{tool.id}" data-hint={tool.id}>
              <strong>{t(`tool-${tool.id}`)}</strong>
              {#if tool.shortcut}<kbd>{shortcutLabel(tool.shortcut, t)}</kbd>{/if}
              {#if tool.help}<p>{tool.help}</p>{/if}
            </div>
          {/if}
        </li>
      {/each}
    </ul>
    </div>
  {/if}
</div>

<style>
  .rail { display: flex; height: 100%; }
  /* Sans barre de défilement (S24.25/REQ-05) : sous macOS et Windows, visible, elle couvrirait les
     noms. La molette, le doigt et la tabulation font défiler ; un métier coupé montre la suite. */
  .trades {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-s);
    padding: var(--space-m) var(--space-s);
    width: 6.7rem;
    border-right: 1px solid var(--line);
    overflow-y: auto;
    scrollbar-width: none;
  }
  .trades::-webkit-scrollbar { display: none; }
  .trade {
    display: flex;
    flex: none;
    flex-direction: column;
    align-items: center;
    gap: var(--space-s);
    padding: var(--space-m) var(--space-xs);
    border: 2px solid transparent;
    border-radius: var(--radius-card);
    background: none;
  }
  .trade:hover { background: var(--surface-hover); }
  .trade[aria-pressed="true"] { border-color: var(--trade); background: color-mix(in srgb, var(--trade) 10%, var(--surface-panel)); }
  .name { font-size: 0.923rem; font-weight: 500; line-height: 1.15; text-align: center; }
  .drawer { display: flex; flex: 1; flex-direction: column; min-width: 0; background: var(--surface-paper); }
  h2 { margin: var(--space-l) var(--space-l) var(--space-s); }
  .palette {
    list-style: none;
    margin: 0;
    padding: var(--space-s) var(--space-s) var(--space-m);
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .tool {
    display: flex;
    align-items: center;
    gap: var(--space-m);
    width: 100%;
    min-height: 36px;
    padding: var(--space-s) var(--space-m);
    border: 2px solid transparent;
    border-radius: var(--radius-large);
    background: none;
    font-weight: 500;
    text-align: left;
  }
  .tool:hover { background: var(--surface-hover); }
  .tool.active { background: var(--surface-panel); border-color: var(--ink); font-weight: 700; }
  .tool:disabled { opacity: 0.45; }
  .label { flex: 1; min-width: 0; overflow-wrap: anywhere; hyphens: auto; }
  kbd { flex: none; font-family: var(--font-mono); font-size: 0.846rem; font-weight: 400; color: var(--muted); }
  li { position: relative; }
  .hint {
    position: absolute;
    left: var(--space-m);
    right: var(--space-m);
    top: 100%;
    z-index: 10;
    padding: var(--space-m);
    border: 1px solid var(--line);
    border-radius: var(--radius-badge);
    background: var(--surface-panel);
    box-shadow: 0 2px 8px rgb(0 0 0 / 0.15);
    font-size: 0.923rem;
  }
  .hint p { margin: var(--space-s) 0 0; }
</style>
