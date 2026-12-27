<script>
  // Fiche d'un objet 3D déposé (glTF, OBJ) : nom, catégorie, licence et auteur, exigés par
  // `import.model`. L'application importe, puis met l'objet sous le pointeur.
  let { form, t, send } = $props();

  // svelte-ignore state_referenced_locally
  let name = $state(form?.name ?? "");
  // svelte-ignore state_referenced_locally
  let category = $state(form?.categories[0]?.id ?? "");
  // svelte-ignore state_referenced_locally
  let spdx = $state(form?.licenses[0] ?? "");
  let author = $state("");
  let source = $state("");
  let error = $state(null);
  let busy = $state(false);

  async function run(answers) {
    if (busy) return;
    busy = true;
    try {
      error = null;
      await send(answers);
    } catch (e) {
      error = e?.message ?? String(e);
    } finally {
      busy = false;
    }
  }
  function submit(e) {
    e.preventDefault();
    run({ name, category, license: { spdx, author, source_url: source } });
  }
  function keys(e) {
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      run(null);
    }
  }
  const focus = (el) => el.focus();
</script>

{#if form}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <form class="model" aria-label={t("model-import-title")} data-model-form onsubmit={submit} onkeydown={keys}>
    <p>
      <strong>{t("model-import-title")}</strong> <span class="note">{form.file}</span>
      {#if form.waiting}<span class="note">{t("model-import-waiting", { count: form.waiting })}</span>{/if}
    </p>
    <div class="row">
      <label>{t("model-import-name")} <input type="text" size="16" required bind:value={name} data-model-name /></label>
      <label>{t("model-import-category")}
        <select bind:value={category} data-model-category>
          {#each form.categories as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
        </select>
      </label>
      <label>{t("model-import-license")}
        <select bind:value={spdx} data-model-license>
          {#each form.licenses as l (l)}<option value={l}>{t(`model-import-license-${l.toLowerCase().replaceAll(".", "-")}`)}</option>{/each}
        </select>
      </label>
      <label>{t("model-import-author")} <input type="text" size="16" required bind:value={author} data-model-author use:focus /></label>
      <label>{t("model-import-source")} <input type="url" size="18" bind:value={source} data-model-source /></label>
      <button type="submit" class="main" disabled={busy} data-model-import>{t("model-import-apply")}</button>
      <button type="button" disabled={busy} data-model-cancel onclick={() => run(null)}>{t("model-import-cancel")}</button>
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{:else}<p class="note">{t("model-import-help")}</p>{/if}
  </form>
{/if}

<style>
  .model { display: grid; grid-template-columns: minmax(0, 1fr); align-content: start; gap: 6px; padding: 6px 8px; background: var(--paper); border-top: 2px solid var(--selection); flex: 0 1 auto; min-height: 0; overflow: auto; }
  p { margin: 0; }
  .note { color: var(--muted); font-size: 0.923rem; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 12px; }
  label { display: inline-flex; flex-wrap: wrap; align-items: center; gap: 4px; min-width: 0; max-width: 100%; }
  input, select { max-width: 100%; }
  .main { font-weight: 600; border-color: var(--accent); }
</style>
