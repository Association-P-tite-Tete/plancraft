<script>
  // Barre de commande (S14.10) : pastille et nom de l'outil actif, pastilles de paramètre
  // construites d'après le schéma de sa commande (`status.command_bar`, REQ-01, REQ-02), nom de
  // la commande tel qu'au registre (REQ-09), saisie de longueur pendant un tracé (REQ-05),
  // recherche de commande (REQ-06). Aucune règle ici : l'application valide chaque valeur contre
  // le schéma et rend l'erreur traduite (REQ-03, REQ-04).
  import { tick } from "svelte";
  import Icon from "../Icon.svelte";
  import InlineText from "../annotate/InlineText.svelte";
  import { label, valueLabel } from "../../../desktop/ui/src/lib/i18n.js";
  import { ordered, search, shownValue } from "./commandbar.js";

  // Aide des outils sans geste déclaré au registre.
  const HELP = { wall: "tool-wall-hint", partition: "tool-wall-hint", place: "tool-place-hint" };

  let { bar, tool = "select", selectable = true, trades = [], disabled = false, t, pick, setParam, typeLength, applyTool, redoTool, toggleAngles, openAsk, inlineText = null, submitText, cancelText } = $props();
  let query = $state("");
  let found = $derived(search(trades, t, query));
  let active = $derived(tool === "select" ? null : t("tool-active", { tool: t(`tool-${tool}`) }));
  let help = $derived(HELP[tool] ? t(HELP[tool]) : null);
  let error = $state(null);
  /** Champ dont la saisie vient d'être refusée. */
  let refused = null;
  let length = $state("");
  // L'erreur d'un réglage n'a plus de sens avec un autre outil.
  let lastTool;
  $effect(() => {
    if (tool !== lastTool) error = null;
    lastTool = tool;
  });

  // Bande des réglages : ce qui dépasse d'un côté ou de l'autre se signale par une flèche.
  let flow = $state();
  let hiddenLeft = $state(false);
  let hiddenRight = $state(false);
  function measure() {
    if (!flow) return;
    hiddenLeft = flow.scrollLeft > 1;
    hiddenRight = flow.scrollWidth - flow.clientWidth - flow.scrollLeft > 1;
  }
  $effect(() => {
    if (!flow || typeof ResizeObserver === "undefined") return;
    const sizes = new ResizeObserver(measure);
    const watch = () => {
      sizes.disconnect();
      for (const x of [flow, ...flow.children]) sizes.observe(x);
      measure();
    };
    const children = new MutationObserver(watch);
    children.observe(flow, { childList: true });
    watch();
    return () => {
      sizes.disconnect();
      children.disconnect();
    };
  });
  function slide(way) {
    const still = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    flow?.scrollBy({ left: way * flow.clientWidth * 0.8, behavior: still ? "auto" : "smooth" });
  }

  // La valeur d'une longueur porte déjà son unité : « (mm) » serait faux dans un projet en cm.
  const tip = (f) => bar.help?.[f.name] ?? f.description;
  const fieldName = (f) => {
    const common = label(t, `inspector-field-${f.name.replace(".", "-")}`, tip(f) || f.name);
    // Nom propre à la commande, là où le nom commun dirait autre chose.
    const name = label(t, `inspector-field-${String(bar.command).replaceAll(".", "-")}-${f.name}`, common);
    return bar.lengths.includes(f.name) ? name.replace(/\s*\(mm\)$/, "") : name;
  };

  // Une valeur refusée garde l'ancienne (l'état n'a pas changé) et affiche l'erreur (REQ-04).
  async function apply(promise, input) {
    try {
      error = null;
      await promise;
    } catch (e) {
      error = e?.message ?? String(e);
      refused = input;
      if (input) input.value = input.dataset.previous ?? "";
    }
  }

  // Le bouton disparaît avec le message : le foyer revient au champ refusé.
  async function closeError() {
    error = null;
    // Vue étroite : le champ est caché tant que le message est là.
    await tick();
    refused?.focus();
  }

  function commit(field, input) {
    let value = input.value;
    if (field.kind === "boolean") value = input.checked;
    else if (field.kind === "choice") value = field.choices[Number(value)]?.value ?? null;
    apply(setParam(field.name, value), field.kind === "boolean" || field.kind === "choice" ? null : input);
  }

  // Entrée valide la pastille, Échap la rend : la saisie ne part pas vers les raccourcis.
  function keys(e, field) {
    e.stopPropagation();
    if (e.key === "Enter") {
      e.preventDefault();
      commit(field, e.currentTarget);
    } else if (e.key === "Escape") {
      e.currentTarget.value = e.currentTarget.dataset.previous ?? "";
      e.currentTarget.blur();
    }
  }

  function lengthKeys(e) {
    e.stopPropagation();
    if (e.key === "Enter" && length.trim()) {
      e.preventDefault();
      const text = length;
      apply(typeLength(text)).then(() => {
        if (!error) length = "";
      });
    } else if (e.key === "Escape") {
      length = "";
      apply(pick("select"));
    }
  }

  // Une longueur tapée sans Entrée compte aussi : c'est elle que l'utilisateur a sous les yeux.
  async function accept() {
    const text = length.trim();
    if (text) {
      await apply(typeLength(text));
      if (error) return;
      length = "";
    }
    await apply(applyTool());
  }

  async function redo() {
    length = "";
    await apply(redoTool());
  }

  function searchKeys(e) {
    e.stopPropagation();
    if (e.key === "Enter" && found.length) {
      e.preventDefault();
      choose(found[0].tool);
    } else if (e.key === "Escape") {
      if (query) query = "";
      else e.currentTarget.blur();
    }
  }

  function choose(tool) {
    query = "";
    apply(pick(tool));
  }

  const choiceIndex = (f) => f.choices.findIndex((c) => JSON.stringify(c.value) === JSON.stringify(f.value));
</script>

<section class="commandbar" aria-label={t("commandbar-label")} data-tool={bar?.tool}>
  <div class="bar" class:wide={active || query.trim() || inlineText || error} class:active class:searching={query.trim()}>
    {#if selectable}
      <button
        type="button"
        class="chip square"
        class:tool={!active}
        data-tool="select"
        aria-pressed={!active}
        aria-label={t("commandbar-select")}
        title={t("commandbar-select")}
        {disabled}
        onclick={() => apply(pick("select"))}
      >
        <Icon id="select" size={20} />
        {#if !active}<span class="name">{t("commandbar-select")}</span>{/if}
      </button>
    {/if}
    {#if active}
      <span
        class="chip tool current"
        data-chip="tool"
        data-active-tool={tool}
        role="note"
        title={help ? `${active}\n${help}` : active}
        aria-label={help ? `${active}. ${help}` : active}
      >
        {#if bar?.icon}<Icon id={bar.icon} size={24} />{/if}
        <span class="name">
          <span data-name>{t(`tool-${tool}`)}</span>
          <!-- Au téléphone, la bande défile : le nom de la commande reste sous celui de l'outil. -->
          {#if bar?.command}<code data-command-under>{bar.command}</code>{/if}
        </span>
      </span>
    {/if}
    <!-- Ce qui dépend de l'outil défile ici : chercher, dicter et demander restent en vue. -->
    <div class="band">
    <div class="flow" bind:this={flow} onscroll={measure}>
      {#if query.trim()}
        <ul class="found">
          {#each found as f (f.tool)}
            <li>
              <button type="button" class="chip" data-found={f.tool} data-command={f.command} disabled={!f.available} onclick={() => choose(f.tool)}>
                <Icon id={f.icon} size={18} />
                <span>{f.label}</span>
                <code>{f.command}</code>
              </button>
            </li>
          {:else}
            <li class="hint">{t("commandbar-no-result")}</li>
          {/each}
        </ul>
      {:else if bar?.command}
        <div class="params">
          {#if bar.drawing}
            <label class="chip param length" data-length>
              <span class="key">{t("commandbar-length")}</span>
              <input
                type="text"
                aria-label={t("commandbar-length")}
                size="9"
                placeholder={bar.length ?? t("commandbar-length-placeholder")}
                bind:value={length}
                onkeydown={lengthKeys}
              />
            </label>
          {/if}
          {#each ordered(bar) as field (field.name)}
            <label class="chip param" data-field={field.name} title={tip(field)}>
              <span class="key">{fieldName(field)}</span>
              {#if field.kind === "boolean"}
                <input type="checkbox" checked={Boolean(field.value)} {disabled} onchange={(e) => commit(field, e.currentTarget)} />
              {:else if field.kind === "choice"}
                <select value={String(choiceIndex(field))} {disabled} onchange={(e) => commit(field, e.currentTarget)}>
                  {#if choiceIndex(field) < 0}<option value="-1"></option>{/if}
                  {#each field.choices as c, i (i)}
                    <option value={String(i)}>{valueLabel(t, bar.command, c.value, c.description || String(c.value))}</option>
                  {/each}
                </select>
              {:else}
                <input
                  type="text"
                  inputmode={bar.lengths.includes(field.name) ? "decimal" : "numeric"}
                  size="7"
                  placeholder={bar.placeholders?.[field.name]}
                  value={shownValue(bar, field)}
                  data-previous={shownValue(bar, field)}
                  {disabled}
                  onkeydown={(e) => keys(e, field)}
                  onchange={(e) => commit(field, e.currentTarget)}
                />
              {/if}
            </label>
          {/each}
          {#if bar.hidden}
            <span class="hidden" data-hidden>{t("commandbar-hidden", { count: bar.hidden })}</span>
          {/if}
        </div>
        {#if bar.note}
          <span class="note" class:warning={bar.warning} data-note>{bar.note}</span>
        {:else if bar.hint && !inlineText}
          <span class="hint" data-gesture-hint>{t(bar.hint)}</span>
        {/if}
        {#if bar.apply === false && !bar.finish}
          <span class="hint" data-place-hint>{t("commandbar-place-hint")}</span>
        {/if}
        <code class="command" data-command>{bar.command}</code>
      {:else if help}
        <span class="hint" data-hint={tool}>{help}</span>
      {/if}
      {#if inlineText}
        <!-- Bureau : aucune webview au-dessus de la surface de rendu (ADR 0001), le champ de texte
             en place s'ouvre donc ici (S24.10/REQ-09, REQ-12). -->
        {#key inlineText.text}
          <InlineText value={inlineText.text} {t} submit={(text) => apply(submitText(text))} cancel={() => apply(cancelText())} />
        {/key}
      {/if}
    </div>
    {#if hiddenLeft}
      <button type="button" class="more left" tabindex="-1" data-more="left" title={t("commandbar-more-left")} aria-label={t("commandbar-more-left")} onclick={() => slide(-1)}><Icon id="chev" size={16} /></button>
    {/if}
    {#if hiddenRight}
      <button type="button" class="more right" tabindex="-1" data-more="right" title={t("commandbar-more-right")} aria-label={t("commandbar-more-right")} onclick={() => slide(1)}><Icon id="chev" size={16} /></button>
    {/if}
    </div>
    <!-- Ce qui conclut le geste ne défile pas : toujours en vue et sous le doigt (S14.15). -->
    {#if bar?.command && !query.trim()}
      {#if bar.angles !== undefined}
        <!-- Magnétisme du Croquis (S14.16) : même réglage que F10, sous le doigt. -->
        <button type="button" class="chip" class:tool={bar.angles} data-angles aria-pressed={bar.angles} title={t("sketch-angles-hint")} {disabled} onclick={() => apply(toggleAngles())}>
          {t("sketch-angles")}
        </button>
      {/if}
      {#if bar.length}
        <!-- Mur ou cloison reconnu (S14.16) : garder la proposition, ou refaire le trait. -->
        <button type="button" class="chip apply done" data-accept title={t("sketch-accept-hint")} {disabled} onclick={accept}>
          {t("sketch-accept")}
        </button>
        <button type="button" class="chip done" data-redo title={t("sketch-redo-hint")} {disabled} onclick={redo}>
          {t("sketch-redo")}
        </button>
      {:else if bar.finish}
        <button type="button" class="chip apply done" data-finish title={t("commandbar-finish-hint")} {disabled} onclick={accept}>
          {t("commandbar-finish")}
        </button>
      {:else if bar.apply === true}
        <button type="button" class="chip apply done" data-apply title={t("commandbar-apply-hint")} {disabled} onclick={() => apply(applyTool())}>
          {t("commandbar-apply")}
        </button>
      {/if}
    {/if}
    {#if error}
      <!-- Hors de la bande qui défile : toujours lisible (S14.10/REQ-04). -->
      <p class="error" role="alert" title={error}>{error}</p>
      <button type="button" class="quit" data-error-close title={t("commandbar-error-close")} aria-label={t("commandbar-error-close")} onclick={closeError}><Icon id="close" size={14} /></button>
    {:else}
    {#if active}
      <button type="button" class="quit leave" title={t("commandbar-quit")} aria-label={t("commandbar-quit")} onclick={() => apply(pick("select"))}><Icon id="close" size={14} /></button>
    {/if}
    <label class="search" title={t("commandbar-search")}>
      <Icon id="search" size={18} />
      <input
        type="search"
        aria-label={t("commandbar-search")}
        placeholder={t("commandbar-search-placeholder")}
        bind:value={query}
        {disabled}
        onkeydown={searchKeys}
      />
    </label>
    <!-- Demande à l'assistant (S14.13) : le champ s'ouvre au-dessus de la barre. -->
    <button type="button" class="quit square aside" data-dictate-button aria-label={t("commandbar-dictate")} title={t("commandbar-dictate")} {disabled} onclick={() => apply(openAsk(true))}><Icon id="mic" size={18} /></button>
    <button type="button" class="chip tool square ask aside" data-ask-button title={t("commandbar-ask")} aria-label={t("commandbar-ask")} {disabled} onclick={() => apply(openAsk(false))}><Icon id="ask" size={18} /><span class="name">{t("commandbar-ask")}</span></button>
    {/if}
  </div>
</section>

<style>
  .commandbar { container-type: inline-size; flex: 0 0 auto; padding: var(--space-s) var(--space-m); overflow-x: auto; background: var(--paper); }
  .bar { display: flex; align-items: center; gap: var(--space-m); width: fit-content; min-width: min-content; min-height: 46px; margin: 0 auto; padding: var(--space-s); border-radius: var(--radius-card); background: var(--bar-surface); color: var(--bar-text); white-space: nowrap; }
  .wide { gap: var(--space-s); width: 100%; }
  /* `contain` : la bande défile au lieu d'élargir la barre. */
  .band { contain: inline-size; position: relative; flex: 1 1 0; min-width: 6rem; }
  .bar:not(.wide) .band { display: none; }
  .flow { display: flex; align-items: center; gap: var(--space-m); overflow-x: auto; scroll-padding: 0 28px; scrollbar-width: none; }
  .flow::-webkit-scrollbar { display: none; }
  /* Suite des réglages : fondu et flèche au bord de la bande. */
  .more { position: absolute; top: 0; bottom: 0; width: 28px; justify-content: center; padding: 0; border: 0; border-radius: 0; color: var(--bar-text); }
  .more:hover { background: var(--bar-surface); }
  .more.right { right: 0; background: linear-gradient(to right, transparent, var(--bar-surface) 45%); }
  .more.left { left: 0; background: linear-gradient(to left, transparent, var(--bar-surface) 45%); }
  .more :global(.icon) { color: inherit; }
  .more.left :global(.icon) { transform: rotate(180deg); }
  .chip { display: inline-flex; flex: none; align-items: center; gap: var(--space-s); min-height: 34px; padding: var(--space-xs) var(--space-m); border: 1px solid var(--bar-line); border-radius: var(--radius-large); background: transparent; color: var(--bar-text); }
  .chip :global(.icon), .quit :global(.icon) { color: inherit; }
  button.chip:hover, .quit:hover { background: var(--bar-line); }
  .tool, button.tool:hover { border-color: transparent; background: var(--surface-panel); color: var(--ink); font-weight: 600; }
  .params { display: flex; flex: none; gap: var(--space-s); }
  [data-command-under] { display: none; }
  .key, .hidden, .hint, .command { flex: none; color: var(--bar-muted); }
  .param input[type="text"] { width: 5.5em; }
  .length input[type="text"] { width: 7em; }
  .note { flex: none; font-variant-numeric: tabular-nums; }
  .note.warning { font-weight: 600; }
  .note.warning::before { content: "⚠ " / ""; }
  .apply { background: var(--surface-panel); color: var(--ink); font-weight: 600; }
  code { font-family: var(--font-mono); font-size: 0.923rem; }
  .found code { color: var(--bar-muted); }
  /* `width` et non `flex-basis` : la largeur de la barre se calcule sur elle. */
  .search { position: relative; display: inline-flex; flex: none; width: 14em; }
  .search :global(.icon) { position: absolute; left: 7px; top: 50%; color: var(--bar-muted); pointer-events: none; transform: translateY(-50%); }
  .search input { width: 100%; min-height: 34px; padding: var(--space-xs) var(--space-m) var(--space-xs) 30px; border-color: var(--bar-line); border-radius: var(--radius-large); background: transparent; color: var(--bar-text); text-overflow: ellipsis; }
  .search input::placeholder { color: var(--bar-muted); opacity: 1; }
  /* Outil en main : la recherche se replie sur son icône et s'ouvre quand on y tape. */
  .active .search:not(:focus-within):has(input:placeholder-shown) { width: 34px; }
  .active .search:not(:focus-within) input:placeholder-shown { padding-right: 0; cursor: pointer; }
  .active .search:not(:focus-within) input::placeholder { color: transparent; }
  .param select { max-width: 9em; }
  .quit { flex: none; min-width: 30px; min-height: 34px; justify-content: center; border-radius: var(--radius-large); }
  .found { display: flex; gap: var(--space-s); margin: 0; padding: 0; list-style: none; }
  .error { flex: 0 1 auto; max-width: 55%; max-height: 51px; margin: 0; overflow-y: auto; color: var(--bar-text); line-height: 17px; white-space: normal; }
  /* Vue moyenne : « Demander » se réduit à son icône pendant qu'un outil est en main. */
  @container (max-width: 62rem) {
    .active .ask .name { display: none; }
    .searching .aside, .searching .leave, .searching .current { display: none; }
    /* Une proposition attend sa réponse (S14.16) : sa longueur, l'aimant, Valider et Refaire ont
       toute la barre. */
    .bar:has([data-accept]) :is(.current, .length .key, .aside, .search, .more) { display: none; }
  }
  @container (max-width: 40rem) {
    .search { width: 9em; }
  }
  /* Vue étroite : icônes seules, tout reste en vue ; la palette dit déjà l'outil en main. */
  @container (max-width: 30rem) {
    .bar { gap: var(--space-s); width: 100%; min-width: 0; }
    .square { min-width: 30px; padding: var(--space-xs); justify-content: center; }
    .square .name, .current, .leave { display: none; }
    .band { min-width: 0; }
    /* Le message prend la place des réglages, qui reviennent quand on le ferme. */
    .bar:has(.error) :is(.band, .done) { display: none; }
    .error { flex: 1 1 0; max-width: none; }
    .more { width: 16px; }
    .bar:not(.active) .search { flex: 1 1 0; width: 0; }
    .active .search:focus-within { width: 8em; }
    /* Croquis (S14.16) : l'aimant et la proposition prennent la place de la recherche. */
    .bar:has([data-angles]) .search { display: none; }
    .bar:has([data-accept]) .square { display: none; }
    .bar:has([data-accept]) > .chip { padding-inline: var(--space-s); }
    .length input[type="text"] { width: 6em; }
  }
  /* Tablette debout, panneau ouvert : la longueur entière à côté des trois boutons. */
  @container (max-width: 22rem) {
    .bar:has([data-accept]) .length { padding-inline: 2px; }
    .bar:has([data-accept]) .length input[type="text"] { width: 5.3em; padding-inline: 0; text-align: center; }
  }
  /* Contour de focus lisible sur le fond sombre (S14.14/REQ-02). */
  .bar :global(:focus-visible) { outline-color: var(--bar-text); outline-offset: -2px; }
  .tool:focus-visible, .apply:focus-visible, .param :is(input, select):focus-visible { outline-color: var(--accent); }
</style>
