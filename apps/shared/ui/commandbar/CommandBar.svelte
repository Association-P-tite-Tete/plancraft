<script>
  // Barre de commande (S14.10) : pastille et nom de l'outil actif, pastilles de paramètre
  // construites d'après le schéma de sa commande (`status.command_bar`, REQ-01, REQ-02), nom de
  // la commande tel qu'au registre (REQ-09), saisie de longueur pendant un tracé (REQ-05),
  // recherche de commande (REQ-06). Aucune règle ici : l'application valide chaque valeur contre
  // le schéma et rend l'erreur traduite (REQ-03, REQ-04).
  import Icon from "../Icon.svelte";
  import InlineText from "../annotate/InlineText.svelte";
  import { label, valueLabel } from "../../../desktop/ui/src/lib/i18n.js";
  import { search, shownValue } from "./commandbar.js";

  // Aide des outils sans geste déclaré au registre.
  const HELP = { wall: "tool-wall-hint", partition: "tool-wall-hint", place: "tool-place-hint" };

  let { bar, tool = "select", selectable = true, trades = [], disabled = false, t, pick, setParam, typeLength, applyTool, openAsk, inlineText = null, submitText, cancelText } = $props();
  let query = $state("");
  let found = $derived(search(trades, t, query));
  let active = $derived(tool === "select" ? null : t("tool-active", { tool: t(`tool-${tool}`) }));
  let help = $derived(HELP[tool] ? t(HELP[tool]) : null);
  let error = $state(null);
  let length = $state("");

  const fieldName = (f) => label(t, `inspector-field-${f.name.replace(".", "-")}`, f.description || f.name);

  // Une valeur refusée garde l'ancienne (l'état n'a pas changé) et affiche l'erreur (REQ-04).
  async function apply(promise, input) {
    try {
      error = null;
      await promise;
    } catch (e) {
      error = e?.message ?? String(e);
      if (input) input.value = input.dataset.previous ?? "";
    }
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

  function searchKeys(e) {
    e.stopPropagation();
    if (e.key === "Enter" && found.length) {
      e.preventDefault();
      choose(found[0].tool);
    } else if (e.key === "Escape") {
      query = "";
    }
  }

  function choose(tool) {
    query = "";
    apply(pick(tool));
  }

  const choiceIndex = (f) => f.choices.findIndex((c) => JSON.stringify(c.value) === JSON.stringify(f.value));
</script>

<section class="commandbar" aria-label={t("commandbar-label")} data-tool={bar?.tool}>
  <div class="bar" class:wide={active || query.trim() || inlineText || error}>
    {#if selectable}
      <button
        type="button"
        class="chip"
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
        class="chip tool"
        data-chip="tool"
        data-active-tool={tool}
        role="note"
        title={help ? `${active}\n${help}` : active}
        aria-label={help ? `${active}. ${help}` : active}
      >
        {#if bar?.icon}<Icon id={bar.icon} size={24} />{/if}
        <span class="name" data-name>{t(`tool-${tool}`)}</span>
      </span>
    {/if}
    <!-- Ce qui dépend de l'outil défile ici : chercher, dicter et demander restent en vue. -->
    <div class="flow">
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
          {#each bar.fields as field (field.name)}
            <label class="chip param" data-field={field.name} title={field.description}>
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
          {#if bar.drawing}
            <label class="chip param length" data-length>
              <span class="key">{t("commandbar-length")}</span>
              <input
                type="text"
                size="9"
                placeholder={t("commandbar-length-placeholder")}
                bind:value={length}
                onkeydown={lengthKeys}
              />
            </label>
          {/if}
        </div>
        {#if bar.note}
          <span class="note" class:warning={bar.warning} data-note>{bar.note}</span>
        {:else if bar.hint && !inlineText}
          <span class="hint" data-gesture-hint>{t(bar.hint)}</span>
        {/if}
        {#if bar.apply === true}
          <button type="button" class="chip apply" data-apply title={t("commandbar-apply-hint")} {disabled} onclick={() => apply(applyTool())}>
            {t("commandbar-apply")}
          </button>
        {:else if bar.apply === false}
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
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
    {#if active}
      <button type="button" class="quit" title={t("commandbar-quit")} aria-label={t("commandbar-quit")} onclick={() => apply(pick("select"))}><Icon id="close" size={14} /></button>
    {/if}
    <input
      type="search"
      aria-label={t("commandbar-search")}
      placeholder={t("commandbar-search-placeholder")}
      bind:value={query}
      {disabled}
      onkeydown={searchKeys}
    />
    <!-- Demande à l'assistant (S14.13) : le champ s'ouvre au-dessus de la barre. -->
    <button type="button" class="quit" data-dictate-button aria-label={t("commandbar-dictate")} title={t("commandbar-dictate")} {disabled} onclick={() => apply(openAsk(true))}><Icon id="mic" size={18} /></button>
    <button type="button" class="chip tool" data-ask-button {disabled} onclick={() => apply(openAsk(false))}><Icon id="ask" size={18} />{t("commandbar-ask")}</button>
  </div>
</section>

<style>
  .commandbar { flex: 0 0 auto; padding: var(--space-s) var(--space-m); overflow-x: auto; background: var(--paper); }
  .bar { display: flex; align-items: center; gap: var(--space-m); width: fit-content; min-width: min-content; min-height: 46px; margin: 0 auto; padding: var(--space-s); border-radius: var(--radius-card); background: var(--bar-surface); color: var(--bar-text); white-space: nowrap; }
  .wide { width: 100%; }
  /* `contain` : la bande défile au lieu d'élargir la barre. */
  .flow { contain: inline-size; display: flex; flex: 1 1 0; align-items: center; gap: var(--space-m); min-width: 9rem; overflow-x: auto; scrollbar-width: none; }
  .bar:not(.wide) .flow { display: none; }
  .flow::-webkit-scrollbar { display: none; }
  .chip { display: inline-flex; flex: none; align-items: center; gap: var(--space-s); min-height: 34px; padding: var(--space-xs) var(--space-m); border: 1px solid var(--bar-line); border-radius: var(--radius-large); background: transparent; color: var(--bar-text); }
  .chip :global(.icon), .quit :global(.icon) { color: inherit; }
  button.chip:hover, .quit:hover { background: var(--bar-line); }
  .tool, button.tool:hover { border-color: transparent; background: var(--surface-panel); color: var(--ink); font-weight: 600; }
  .params { display: flex; flex: none; gap: var(--space-s); }
  .key, .hidden, .hint, .command { flex: none; color: var(--bar-muted); }
  .param input[type="text"] { width: 6em; }
  .note { flex: none; font-variant-numeric: tabular-nums; }
  .note.warning { font-weight: 600; }
  .note.warning::before { content: "⚠ " / ""; }
  .apply { background: var(--surface-panel); color: var(--ink); font-weight: 600; }
  code { font-family: var(--font-mono); font-size: 0.923rem; }
  .found code { color: var(--bar-muted); }
  /* `width` et non `flex-basis` : la largeur de la barre se calcule sur elle. */
  input[type="search"] { flex: none; box-sizing: border-box; width: 14em; min-height: 34px; padding: var(--space-xs) var(--space-m); border-color: var(--bar-line); border-radius: var(--radius-large); background: transparent; color: var(--bar-text); }
  /* Outil en main : la recherche laisse la place aux réglages, et la reprend quand on y tape. */
  .wide input[type="search"]:placeholder-shown:not(:focus) { width: 6em; text-overflow: ellipsis; }
  .param select { max-width: 9em; }
  input[type="search"]::placeholder { color: var(--bar-muted); opacity: 1; }
  .quit { flex: none; min-width: 30px; min-height: 34px; justify-content: center; border-radius: var(--radius-large); }
  .found { display: flex; gap: var(--space-s); margin: 0; padding: 0; list-style: none; }
  .error { flex: none; margin: 0; color: var(--bar-text); }
  /* Contour de focus lisible sur le fond sombre (S14.14/REQ-02). */
  .bar :global(:focus-visible) { outline-color: var(--bar-text); outline-offset: -2px; }
  .tool:focus-visible, .apply:focus-visible, .param :is(input, select):focus-visible { outline-color: var(--accent); }
</style>
