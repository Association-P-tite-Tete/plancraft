<script>
  // Barre de commande (S14.10) : pastille et nom de l'outil actif, pastilles de paramètre
  // construites d'après le schéma de sa commande (`status.command_bar`, REQ-01, REQ-02), nom de
  // la commande tel qu'au registre (REQ-09), saisie de longueur pendant un tracé (REQ-05),
  // recherche de commande (REQ-06). Aucune règle ici : l'application valide chaque valeur contre
  // le schéma et rend l'erreur traduite (REQ-03, REQ-04).
  import Icon from "../Icon.svelte";
  import InlineText from "../annotate/InlineText.svelte";
  import { label, valueLabel } from "../../../desktop/ui/src/lib/i18n.js";
  import { tradeColor } from "../rail/rail.js";
  import { search, shownValue } from "./commandbar.js";

  let { bar, trades = [], disabled = false, t, pick, setParam, typeLength, applyTool, openAsk, inlineText = null, submitText, cancelText } = $props();
  let query = $state("");
  let found = $derived(search(trades, t, query));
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
  {#if bar && bar.command}
    <span class="chip tool" style:--trade={bar.trade ? tradeColor(bar.trade) : undefined} data-chip="tool">
      {#if bar.icon}<Icon id={bar.icon} size={30} />{/if}
      <span class="name" data-name>{t(`tool-${bar.tool}`)}</span>
    </span>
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
    <button type="button" class="quit" title={t("commandbar-quit")} aria-label={t("commandbar-quit")} onclick={() => apply(pick("select"))}>✕</button>
  {:else}
    <span class="chip tool idle" data-chip="tool"><span class="name">{t("commandbar-select")}</span></span>
    <div class="params"></div>
  {/if}
  {#if inlineText}
    <!-- Bureau : aucune webview au-dessus de la surface de rendu (ADR 0001), le champ de texte
         en place s'ouvre donc ici (S24.10/REQ-09, REQ-12). -->
    {#key inlineText.text}
      <InlineText value={inlineText.text} {t} submit={(text) => apply(submitText(text))} cancel={() => apply(cancelText())} />
    {/key}
  {/if}
  <div class="search">
    <input
      type="search"
      aria-label={t("commandbar-search")}
      placeholder={t("commandbar-search-placeholder")}
      bind:value={query}
      {disabled}
      onkeydown={searchKeys}
    />
    {#if query.trim()}
      <ul class="found">
        {#each found as f (f.tool)}
          <li>
            <button type="button" data-found={f.tool} data-command={f.command} disabled={!f.available} onclick={() => choose(f.tool)}>
              <Icon id={f.icon} size={18} />
              <span>{f.label}</span>
              <code>{f.command}</code>
            </button>
          </li>
        {:else}
          <li class="none">{t("commandbar-no-result")}</li>
        {/each}
      </ul>
    {/if}
  </div>
  <!-- Demande à l'assistant (S14.13) : le champ s'ouvre au-dessus de la barre. -->
  <button type="button" data-dictate-button {disabled} onclick={() => apply(openAsk(true))}>{t("commandbar-dictate")}</button>
  <button type="button" data-ask-button {disabled} onclick={() => apply(openAsk(false))}>{t("commandbar-ask")}</button>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .commandbar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 0 0 40px;
    padding: 0 8px;
    overflow-x: auto;
    white-space: nowrap;
    background: var(--paper);
    border-top: 1px solid var(--line);
    position: relative;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 8px;
    border-radius: 999px;
    border: 1px solid var(--line);
  }
  .tool {
    font-weight: 600;
    border-color: var(--trade, var(--line));
  }
  .params {
    display: flex;
    gap: 6px;
    /* Ne rétrécit pas : la barre défile au lieu de superposer les réglages. */
    flex: 1 0 auto;
  }
  .key { color: var(--muted); }
  .param input[type="text"] { width: 7em; }
  .hidden, .hint { color: var(--muted); font-style: italic; }
  .note { font-variant-numeric: tabular-nums; }
  .note.warning { color: var(--warn, #b42318); }
  .apply { font-weight: 600; border-color: var(--accent); }
  .command {
    font-family: var(--font-mono);
    color: var(--muted);
  }
  .search { position: relative; }
  .found {
    position: absolute;
    bottom: 100%;
    left: 0;
    margin: 0;
    padding: 4px;
    list-style: none;
    background: var(--paper);
    border: 1px solid var(--line);
    min-width: 16em;
  }
  .found button {
    display: flex;
    gap: 6px;
    align-items: center;
    width: 100%;
    background: none;
    border: 0;
    text-align: start;
  }
  .found code { margin-inline-start: auto; color: var(--muted); }
  .none { color: var(--muted); }
  .error { margin: 0; }
</style>
