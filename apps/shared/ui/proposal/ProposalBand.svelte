<script>
  // Bandeau au-dessus de la barre de commande (S14.13) : champ de demande à l'assistant et
  // proposition en attente. Aucune règle ici : l'application lit les propositions, convertit
  // les valeurs saisies et appelle `proposal.*` et `assistant.*`. Une proposition d'un agent
  // connecté et une de l'assistant ont le même bandeau, seule l'origine écrite change (REQ-12).
  import { label, valueLabel } from "../../../desktop/ui/src/lib/i18n.js";

  let { band, dictating = false, t, ask, close, apply, discard, revise, configure } = $props();

  let text = $state("");
  let editing = $state(false);
  let settings = $state(false);
  let error = $state(null);
  let key = $state("");
  let model = $state("");
  let field = $state();
  let card = $state();

  let proposal = $derived(band?.proposal);
  let ready = $derived(Boolean(band?.available && band?.assistant?.configured));
  let sent = false;

  // Champ ouvert (bouton Demander ou Dicter) : la saisie, ou la dictée du système, y va (REQ-10).
  $effect(() => {
    void dictating;
    if (band?.open && !band.busy) field?.focus();
  });

  // Réponse à une demande faite ici : le bandeau prend le focus, Entrée valide, Échap rejette.
  // Une proposition venue d'ailleurs ne vole pas le focus.
  $effect(() => {
    if (!band?.busy && sent && proposal) {
      sent = false;
      text = "";
      card?.focus();
    } else if (!band?.busy && sent && band?.question) {
      sent = false;
      text = "";
    }
  });

  // Autre proposition montrée : sa retouche commence fermée, sauf si elle remplace celle qu'on
  // retouche (le nombre en attente ne change pas).
  let shown = null;
  $effect(() => {
    if (!proposal) editing = false;
    shown = proposal?.id ?? null;
  });

  async function run(promise) {
    try {
      error = null;
      await promise;
      return true;
    } catch (e) {
      error = e?.message ?? String(e);
      return false;
    }
  }

  async function send() {
    if (!text.trim() || band.busy) return;
    sent = true;
    if (!(await run(ask(text)))) sent = false;
  }

  function askKeys(e) {
    e.stopPropagation();
    // Entrée qui finit une composition (accent, dictée) : ce n'est pas un envoi.
    if (e.key === "Enter" && !e.isComposing) {
      e.preventDefault();
      send();
    } else if (e.key === "Escape") {
      e.preventDefault();
      close();
    }
  }

  const control = (el) => ["INPUT", "SELECT", "BUTTON", "TEXTAREA"].includes(el?.tagName);
  function cardKeys(e) {
    e.stopPropagation();
    if (e.repeat) return;
    if (e.key === "Enter" && !control(e.target)) {
      e.preventDefault();
      run(apply(shown));
    } else if (e.key === "Escape" && !(editing && control(e.target))) {
      e.preventDefault();
      run(discard(shown));
    }
  }

  const NAMES = { length: "proposal-banner-length", level_id: "proposal-banner-level", points: "proposal-banner-outline" };
  const paramName = (p) =>
    NAMES[p.name] ? t(NAMES[p.name]) : label(t, `inspector-field-${p.name}`, p.name);
  const paramText = (step, p) => {
    if (p.points) return t("proposal-banner-points", { count: p.points });
    if (p.kind === "choice") return choiceName(step, p.choices.find((c) => c.value === p.value) ?? { value: p.value });
    if (p.kind === "boolean") return p.value ? "✓" : "✕";
    return p.text;
  };
  const choiceName = (step, c) => valueLabel(t, step.command, c.value, String(c.value));

  async function commit(step, p, value, input) {
    if (input && value === p.text) return;
    if (!(await run(revise(shown, step, p.name, value))) && input) input.value = p.text;
  }

  function paramKeys(e, step, p) {
    e.stopPropagation();
    if (e.key === "Enter") {
      e.preventDefault();
      e.currentTarget.blur();
    } else if (e.key === "Escape") {
      e.currentTarget.value = p.text;
      e.currentTarget.blur();
    }
  }

  async function save(api_key) {
    const input = { provider: "anthropic", model: model.trim() || "auto" };
    if (api_key !== undefined) input.api_key = api_key;
    if (await run(configure(input))) settings = false;
    key = "";
  }
  function submit(e) {
    e.preventDefault();
    save(key.trim() ? key.trim() : undefined);
  }
  $effect(() => {
    model = band?.assistant?.model ?? "auto";
  });
</script>

{#if band?.height > 0}
  <div class="band" data-band>
    {#if band.open && (!band.available || !ready || settings)}
      <section class="setup" aria-label={t("assistant-settings")} data-setup>
        {#if !band.available}
          <p data-assistant-help>{t("assistant-help-web")}</p>
          <button type="button" onclick={close}>{t("assistant-close")}</button>
        {:else}
          {#if !ready}<p data-assistant-help>{t("assistant-help")}</p>{/if}
          <form onsubmit={submit}>
            <label>{t("assistant-provider")}
              <select disabled><option>{t("assistant-provider-anthropic")}</option></select>
            </label>
            <label title={t("assistant-model-hint")}>{t("assistant-model")}
              <input type="text" size="14" bind:value={model} data-model onkeydown={(e) => e.stopPropagation()} />
            </label>
            <label>{t("assistant-key")}
              <input
                type="password"
                autocomplete="off"
                bind:value={key}
                data-key
                placeholder={ready ? t("assistant-key-kept") : ""}
                onkeydown={(e) => e.stopPropagation()}
              />
            </label>
            <button type="submit" class="main" data-save>{t("assistant-save")}</button>
            {#if ready}<button type="button" data-forget onclick={() => save("")}>{t("assistant-forget")}</button>{/if}
            <button type="button" onclick={() => (settings && ready ? (settings = false) : close())}>{t("assistant-close")}</button>
          </form>
          <p class="note" data-privacy>{t("assistant-privacy")}</p>
        {/if}
      </section>
    {:else if band.open}
      <section class="ask" aria-label={t("assistant-ask-label")}>
        {#if band.question}<p class="question" data-question>{band.question}</p>{/if}
        <div class="row">
          <input
            type="text"
            aria-label={t("assistant-ask-label")}
            placeholder={t(band.question ? "assistant-answer-placeholder" : "assistant-ask-placeholder")}
            bind:this={field}
            bind:value={text}
            disabled={band.busy}
            data-ask
            onkeydown={askKeys}
          />
          <button type="button" class="main" data-send disabled={band.busy || !text.trim()} onclick={send}>{t("assistant-send")}</button>
          <button type="button" data-settings onclick={() => (settings = true)}>{t("assistant-settings")}</button>
          <button type="button" onclick={close}>{t("assistant-close")}</button>
        </div>
        {#if band.busy}
          <p class="note" role="status" data-busy>{t("assistant-working")}</p>
        {:else if dictating}
          <p class="note" data-dictate>{t("assistant-dictate-hint")}</p>
        {/if}
      </section>
    {/if}
    {#if band.error && !(band.error.code === "assistant_not_configured" && !ready)}
      <p class="error" role="alert">{band.error.message}</p>
    {/if}
    {#if proposal}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <section
        class="card"
        tabindex="0"
        aria-label={t("proposal-banner-label")}
        data-proposal={proposal.id}
        bind:this={card}
        onkeydown={cardKeys}
      >
        <header>
          <div class="what">
            <strong data-title>{proposal.request?.split("\n")[0] || proposal.title}</strong>
            <span class="note" data-source={proposal.source}>{t(`proposal-banner-source-${proposal.source}`)}</span>
            {#if proposal.pending > 1}
              <span class="note" data-pending>{t("proposal-banner-pending", { count: proposal.pending })}</span>
            {/if}
          </div>
          <button type="button" class="main" data-apply-proposal title={t("proposal-banner-apply-hint")} onclick={() => run(apply(proposal.id))}>
            {t("proposal-banner-apply")}
          </button>
          <button type="button" data-edit-proposal aria-pressed={editing} title={t("proposal-banner-edit-hint")} onclick={() => (editing = !editing)}>
            {t("proposal-banner-edit")}
          </button>
          <button type="button" data-discard-proposal title={t("proposal-banner-discard-hint")} onclick={() => run(discard(proposal.id))}>
            {t("proposal-banner-discard")}
          </button>
        </header>
        {#if proposal.conflicts}
          <p class="error" role="alert" data-conflict>{t("proposal-banner-conflict", { count: proposal.conflicts })}</p>
        {:else if error}
          <p class="error" role="alert">{error}</p>
        {:else}
          <p class="note">{t("proposal-banner-unchanged")}</p>
        {/if}
        <ol>
          {#each proposal.steps as step, i (i)}
            <li data-step={step.command}>
              <code>{step.command}</code>
              {#each step.params as p (p.name)}
                <label data-param={p.name} title={p.description}>
                  <span class="note">{paramName(p)}</span>
                  {#if !editing || !p.editable}
                    <span class="value">{paramText(step, p)}</span>
                  {:else if p.kind === "boolean"}
                    <input type="checkbox" checked={p.value} onchange={(e) => commit(i, p, e.currentTarget.checked)} />
                  {:else if p.kind === "choice"}
                    <select
                      value={String(p.choices.findIndex((c) => c.value === p.value))}
                      onchange={(e) => commit(i, p, p.choices[Number(e.currentTarget.value)]?.value)}
                    >
                      {#each p.choices as c, k (k)}<option value={String(k)}>{choiceName(step, c)}</option>{/each}
                    </select>
                  {:else}
                    <input
                      type="text"
                      size="8"
                      value={p.text}
                      onkeydown={(e) => paramKeys(e, i, p)}
                      onchange={(e) => commit(i, p, e.currentTarget.value, e.currentTarget)}
                    />
                  {/if}
                </label>
              {/each}
            </li>
          {/each}
        </ol>
      </section>
    {:else if error}
      <p class="error" role="alert">{error}</p>
    {/if}
  </div>
{/if}

<style>
  .band {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 6px 8px;
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
    background: var(--paper);
    border-top: 2px solid var(--selection);
  }
  p { margin: 0; }
  .note { color: var(--muted); font-size: 0.923rem; }
  .row, form, header { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .row input { flex: 1 1 16em; min-width: 0; }
  .setup, .ask, .card { display: grid; gap: 6px; }
  .question { font-weight: 600; }
  .main { font-weight: 600; border-color: var(--accent); }
  .card:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .what { display: flex; gap: 8px; align-items: baseline; flex: 1 1 auto; min-width: 0; flex-wrap: wrap; }
  ol { margin: 0; padding: 0; list-style: none; display: grid; gap: 4px; }
  li { display: flex; flex-wrap: wrap; gap: 4px 12px; align-items: baseline; }
  code { font-family: var(--font-mono); }
  label { display: inline-flex; gap: 4px; align-items: baseline; }
  form label { align-items: center; }
</style>
