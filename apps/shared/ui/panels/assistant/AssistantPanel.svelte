<script>
  // Panneau Assistant (S14.25) : choisir son IA et la connecter. Aucune règle ici : le catalogue
  // vient de `assistant.providers`, l'essai de `assistant.test`, le réglage de
  // `assistant.configure`. La clé reste dans le champ le temps de l'essai, puis il est vidé.
  // L'essai et la recherche tournent en tâche : un modèle local peut mettre des minutes.
  import { tick } from "svelte";
  import { api } from "../../../../desktop/ui/src/lib/api.js";
  import { failure, gigabytes, request, usable } from "./assistant.js";

  let { state: app, t, run } = $props();

  let status = $derived(app?.proposal?.assistant ?? null);
  let available = $derived(app?.proposal?.available ?? false);
  let usage = $derived(app?.proposal?.usage ?? null);
  // Écran demandé : `ways`, `key`, `local` ; sans demande, la connexion en cours ou le choix.
  let asked = $state(null);
  let step = $derived(asked ?? (status?.configured ? "connected" : "ways"));

  let providers = $state(null);
  let picked = $state(null);
  let address = $state("");
  let key = $state("");
  let model = $state("");
  let local = $state(null);
  let busy = $state(null);
  let failed = $state(null);
  let tested = $state(false);

  let online = $derived((providers ?? []).filter((p) => p.kind !== "local"));
  let engines = $derived((providers ?? []).filter((p) => p.kind === "local"));
  let current = $derived(online.find((p) => p.id === picked) ?? null);
  let name = $derived(current?.name || t("assistant-provider-custom"));
  let number = $derived(new Intl.NumberFormat(app?.lang || undefined, { maximumFractionDigits: 1 }));

  async function look() {
    busy = "look";
    failed = null;
    try {
      providers = (await api.task("assistant.providers")).providers;
      const found = engines.flatMap((e) => (e.models ?? []).map((m) => ({ provider: e.id, ...m })));
      if (!found.some((m) => m.provider === local?.provider && m.id === local?.id)) local = usable(found);
    } catch (e) {
      failed = failure(e);
    } finally {
      busy = null;
    }
  }

  // Étape demandée par l'utilisateur : le clavier va à son titre, le bouton d'avant a disparu.
  let root = $state();
  async function show(to) {
    asked = to;
    await tick();
    root?.querySelector("h2")?.focus();
  }

  function go(to) {
    show(to);
    failed = null;
    tested = false;
    key = "";
    if (to !== "key" && to !== "local") return;
    if (to === "key") pick(status?.provider);
    look();
  }

  function pick(id) {
    picked = id && !["ollama", "lmstudio", "test"].includes(id) ? id : "mistral";
    const same = status?.provider === picked;
    model = same && status.model !== "auto" ? status.model : "";
    address = same ? (status.base_url ?? "") : "";
    // Une clé collée pour un fournisseur ne part pas chez le suivant.
    key = "";
    failed = null;
  }

  async function connect(input) {
    if (busy) return;
    busy = "test";
    failed = null;
    let done = false;
    try {
      await api.task("assistant.test", input);
      await api.call("assistant.configure", input);
      key = "";
      tested = done = true;
    } catch (e) {
      failed = failure(e);
    } finally {
      busy = null;
      await run(Promise.resolve());
      if (done) await show(null);
    }
  }

  function submit(e) {
    e.preventDefault();
    connect(request({ provider: picked, address, key, model }));
  }

  async function forget() {
    tested = false;
    await run(api.call("assistant.configure", { provider: status.provider, api_key: "" }));
    await show(null);
  }

  const stop = (e) => e.stopPropagation();
</script>

{#snippet problem()}
  {#if failed}
    <div class="problem" role="alert" data-failure={failed.reason ?? failed.code}>
      {#if failed.reason}
        <strong>⚠ {t(`assistant-fail-${failed.reason}`)}</strong>
        <span>{t(step === "local" && failed.reason === "network" ? "assistant-fail-network-local-do" : `assistant-fail-${failed.reason}-do`)}</span>
        {#if failed.reason === "billing" && current?.billing_url}
          <button type="button" class="link" data-billing onclick={() => api.openUrl(current.billing_url)}>{t("assistant-fail-billing-open")} ↗</button>
        {/if}
      {:else}
        <span>⚠ {failed.message}</span>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet testing()}
  {#if busy === "test"}
    <p class="note" role="status" data-testing>{t("assistant-testing")}</p>
    <button type="button" class="plain" data-cancel onclick={() => api.cancelTask()}>{t("assistant-cancel")}</button>
  {/if}
{/snippet}

{#snippet head(title)}
  <header>
    <button type="button" data-back aria-label={t("assistant-back")} title={t("assistant-back")} disabled={busy === "test"} onclick={() => go(step === "ways" ? null : "ways")}>←</button>
    <h2 tabindex="-1">{title}</h2>
  </header>
{/snippet}

<section class="assistant-panel" bind:this={root} aria-label={t("panel-assistant-name")} data-assistant-panel={available ? step : "web"}>
  {#if !available}
    <p data-assistant-web>{t("assistant-help-web")}</p>
  {:else if step === "ways"}
    {#if status?.configured}{@render head(t("assistant-connect"))}{:else}<h2 tabindex="-1">{t("assistant-connect")}</h2>{/if}
    <p class="note">{t("assistant-intro")}</p>
    {#each ["key", "local"] as way (way)}
      <button type="button" class="way" data-way={way} onclick={() => go(way)}>
        <span class="split"><strong>{t(`assistant-way-${way}`)}</strong><span class="tag">{t(`assistant-way-${way}-price`)}</span></span>
        <span class="note">{t(`assistant-way-${way}-about`)}</span>
      </button>
    {/each}
  {:else if step === "key"}
    {@render head(t("assistant-way-key"))}
    {#if providers}
      <form onsubmit={submit}>
        <fieldset disabled={busy === "test"}>
          <legend class="hidden">{t("assistant-provider")}</legend>
          {#each online as p (p.id)}
            <label class="choice" class:on={picked === p.id} data-provider={p.id}>
              <input type="radio" name="assistant-provider" value={p.id} checked={picked === p.id} onchange={() => pick(p.id)} />
              <span class="grow"><strong>{p.name || t("assistant-provider-custom")}</strong><span class="note">{t(`assistant-about-${p.id}`)}</span></span>
              <span class="price">{p.cost_estimate ? t("assistant-cost", { min: p.cost_estimate.min_cents, max: p.cost_estimate.max_cents }) : t("assistant-cost-custom")}</span>
            </label>
          {/each}
        </fieldset>
        {#if current?.cost_estimate}
          <p class="note" data-cost>
            {t("assistant-cost-note", { date: new Date(`${current.estimated_on}T12:00:00`).toLocaleDateString(app?.lang || undefined) })}
            <button type="button" class="link" data-pricing onclick={() => api.openUrl(current.pricing_url)}>{t("assistant-pricing", { name })} ↗</button>
          </p>
        {/if}
        {#if picked === "custom"}
          <label class="field">
            <span>{t("assistant-address")}</span>
            <input type="url" bind:value={address} required placeholder="https://" disabled={busy === "test"} data-address onkeydown={stop} />
            <span class="note">{t("assistant-address-hint")}</span>
          </label>
        {:else if current?.key_url}
          <div class="split">
            <span><strong>1.</strong> {t("assistant-key-create")}</span>
            <button type="button" class="plain" data-key-page onclick={() => api.openUrl(current.key_url)}>{t("assistant-key-open", { name })} ↗</button>
          </div>
        {/if}
        <label class="field">
          <span>{#if picked !== "custom"}<strong>2.</strong>{" "}{/if}{t(picked === "custom" ? "assistant-key" : "assistant-key-paste")}</span>
          <input
            type="password"
            autocomplete="off"
            bind:value={key}
            required={picked !== "custom" && !current?.configured}
            placeholder={current?.configured && picked !== "custom" ? t("assistant-key-saved") : ""}
            disabled={busy === "test"}
            data-key
            onkeydown={stop}
          />
        </label>
        <label class="field">
          <span>{t("assistant-model")}</span>
          <input type="text" bind:value={model} placeholder={t("assistant-model-auto")} disabled={busy === "test"} data-model onkeydown={stop} />
          <span class="note">{t("assistant-model-hint")}</span>
        </label>
        <!-- Avant l'enregistrement de la clé : ce qui part, et chez qui (REQ-12). -->
        <div class="box" data-privacy>
          <p>{picked === "custom" ? t("assistant-sent-custom") : t("assistant-sent", { name })}</p>
          {#if picked === "mistral"}<p>{t("assistant-sent-mistral")}</p>{/if}
          <p>{t("assistant-key-kept")}</p>
        </div>
        {@render problem()}
        <button type="submit" class="main" disabled={Boolean(busy)} data-connect>{t("assistant-test")}</button>
      </form>
      {@render testing()}
    {:else}
      {@render problem()}
    {/if}
  {:else if step === "local"}
    {@render head(t("assistant-way-local"))}
    {#if busy === "look"}<p class="note" role="status" data-looking>{t("assistant-local-looking")}</p>{/if}
    {#if providers}
      {#each engines as e (e.id)}
        {#if e.available}
          <p class="ok" data-engine={e.id}>✓ {t("assistant-local-open", { name: e.name })}</p>
          {#if e.models?.length}
            <fieldset disabled={busy === "test"}>
              <legend>{t("assistant-local-models")}</legend>
              {#each e.models as m (m.id)}
                {@const on = local?.provider === e.id && local?.id === m.id}
                <label class="choice" class:on data-model={m.id}>
                  <input type="radio" name="assistant-model" checked={on} disabled={m.tools === false} onchange={() => (local = { provider: e.id, ...m })} />
                  <span class="grow">
                    <strong>{m.id}</strong>
                    {#if m.tools !== undefined}<span class="note">{t(m.tools ? "assistant-tools-yes" : "assistant-tools-no")}</span>{/if}
                  </span>
                  {#if m.size_bytes}<span class="price">{t("assistant-size", { size: number.format(gigabytes(m.size_bytes)) })}</span>{/if}
                </label>
              {/each}
            </fieldset>
          {:else}
            <p>{t("assistant-local-empty", { name: e.name })}</p>
          {/if}
        {:else}
          <div class="split" data-engine={e.id}>
            <span class="note">{t("assistant-local-closed", { name: e.name })}</span>
            <button type="button" class="link" data-download={e.id} onclick={() => api.openUrl(e.download_url)}>{t("assistant-local-download", { name: e.name })} ↗</button>
          </div>
        {/if}
      {/each}
      {#if !engines.some((e) => e.available)}<p>{t("assistant-local-none")}</p>{/if}
      {#if local}<p data-memory>{t("assistant-local-memory", { name: engines.find((e) => e.id === local.provider)?.name })}</p>{/if}
    {/if}
    {@render problem()}
    <div class="row">
      <button type="button" class="main" data-connect disabled={!local || Boolean(busy)} onclick={() => connect({ provider: local.provider, model: local.id })}>{t("assistant-test")}</button>
      <button type="button" class="plain" data-again disabled={Boolean(busy)} onclick={look}>{t("assistant-local-again")}</button>
    </div>
    {@render testing()}
    <div class="box" data-privacy>
      <p>{t("assistant-local-note")}</p>
      {#if engines.some((e) => e.id === "lmstudio" && e.available)}<p data-link>{t("assistant-local-link")}</p>{/if}
    </div>
  {:else}
    <h2 tabindex="-1" data-connected>{t("assistant-connected", { name: app.proposal.provider_name || status.base_url || t("assistant-provider-custom") })}</h2>
    {#if tested}<p class="ok" role="status">✓ {t("assistant-tested")}</p>{/if}
    <p>{t("assistant-ready")}</p>
    <p class="split"><span>{t("assistant-model")}</span><span class="note">{status.model === "auto" ? t("assistant-model-auto") : status.model}</span></p>
    {#if usage}
      <p class="split" data-usage>
        <span>{t("assistant-last")}</span>
        <span class="note">{t("assistant-last-tokens", { count: number.format(usage.input_tokens + usage.output_tokens) })}{#if usage.cost_cents !== undefined}, {t("assistant-last-cost", { cents: number.format(usage.cost_cents) })}{/if}</span>
      </p>
    {/if}
    <div class="row">
      <button type="button" class="plain" data-change onclick={() => go("ways")}>{t("assistant-change")}</button>
      <button type="button" class="plain" data-forget onclick={forget}>{t(["ollama", "lmstudio"].includes(status.provider) ? "assistant-disconnect" : "assistant-forget")}</button>
    </div>
  {/if}
</section>

<style>
  .assistant-panel, form { display: flex; flex-direction: column; gap: 12px; }
  .assistant-panel { padding: 12px; }
  h2 { margin: 0; font-size: 1.15rem; overflow-wrap: anywhere; }
  p { margin: 0; }
  header, .row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  header button { min-width: 28px; justify-content: center; }
  .note, .price { color: var(--muted); font-size: 0.923rem; }
  .split { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  .way { font-weight: 400; display: flex; flex-direction: column; align-items: stretch; gap: 6px; padding: 12px; text-align: left; border-color: var(--line); border-radius: var(--radius-medium); }
  .tag { font-size: 0.923rem; font-weight: 600; white-space: nowrap; }
  fieldset { margin: 0; padding: 0; border: 0; min-width: 0; }
  legend { padding: 0 0 4px; font-weight: 600; }
  .hidden { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .choice { display: flex; align-items: center; gap: 10px; padding: 8px 10px; border: 1px solid var(--line); border-bottom-width: 0; }
  .choice:last-of-type { border-bottom-width: 1px; }
  .choice.on { background: var(--surface-pressed); }
  /* Sur le fond de la ligne choisie, le gris n'aurait plus assez de contraste. */
  .choice.on .note, .choice.on .price { color: var(--ink); }
  .choice input { flex: none; }
  .grow { flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column; overflow-wrap: anywhere; }
  .price { white-space: nowrap; }
  .field { display: flex; flex-direction: column; gap: 4px; }
  .field input { padding: 6px 8px; }
  .plain { border-color: var(--line); }
  .main { font-weight: 600; border-color: var(--accent); padding: 6px 12px; align-self: flex-start; }
  .link { padding: 0 2px; color: var(--accent); text-decoration: underline; min-height: 24px; text-align: left; }
  .box { display: flex; flex-direction: column; gap: 6px; padding: 10px; background: var(--surface-paper); border-radius: var(--radius-medium); font-size: 0.923rem; }
  .problem { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; padding: 10px; border: 1px solid var(--warn); border-radius: var(--radius-medium); }
  .problem strong { color: var(--warn); }
  .ok { color: var(--ok); font-weight: 600; }
</style>
