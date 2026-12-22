<script>
  // Nouveau projet guidé (S25.1/REQ-08 à REQ-12) : trois étapes obligatoires (nom, pays,
  // gabarit) et une étape d'options (unités, niveaux). Entrée passe à l'étape suivante, Échap
  // revient à l'accueil. Valeurs par défaut tirées des préférences (REQ-10) ; aucune logique
  // métier ici (INV-2) : la création est faite par l'application (`project.new`,
  // `project.set_locale`).
  let { home, t, lang = "fr", template = "", onCreate, onCancel } = $props();

  const STEPS = ["name", "country", "template", "options"];
  const UNITS_LENGTH = ["millimeter", "centimeter", "meter", "foot_inch"];
  const UNITS_AREA = ["square_meter", "square_foot"];

  // Valeurs de départ lues une fois : l'assistant garde ensuite les réponses de l'utilisateur.
  const start = (() => home?.defaults ?? {})();
  let step = $state(0);
  let name = $state("");
  let country = $state(start.country ?? "FR");
  let templateId = $state((() => template)());
  let length = $state(start.units?.length ?? "centimeter");
  let area = $state(start.units?.area ?? "square_meter");
  let count = $state(start.levels?.count ?? 1);
  let basement = $state(start.levels?.basement ?? false);
  let busy = $state(false);

  let empty = $derived(name.trim() === "");

  // Nom du pays dans la langue de l'interface, fourni par le navigateur.
  const countryName = (code) => {
    try {
      return new Intl.DisplayNames([lang], { type: "region" }).of(code) ?? code;
    } catch {
      return code;
    }
  };

  function next() {
    if (step === 0 && empty) return;
    if (step < STEPS.length - 1) step += 1;
    else create();
  }

  async function create() {
    if (empty || busy) return;
    busy = true;
    try {
      await onCreate({
        name: name.trim(),
        country,
        template_id: templateId || null,
        units: { length, area },
        levels: { count: Number(count), basement },
      });
    } finally {
      busy = false;
    }
  }

  function keydown(e) {
    if (e.key === "Escape") {
      e.preventDefault();
      onCancel();
    } else if (e.key === "Enter" && e.target?.tagName !== "BUTTON") {
      e.preventDefault();
      next();
    }
  }

  const focus = (el) => el.focus();
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form class="wizard" data-newproject data-step={STEPS[step]} onkeydown={keydown} onsubmit={(e) => e.preventDefault()}>
  <h1>{t("newproject-title")}</h1>
  <ol class="steps">
    {#each STEPS as s, i (s)}
      <li class:current={i === step} class:done={i < step}>{t(`newproject-step-${s}`)}</li>
    {/each}
  </ol>

  {#if step === 0}
    <label>
      <span>{t("newproject-name")}</span>
      <input data-newproject-name bind:value={name} use:focus autocomplete="off" />
    </label>
    {#if empty}
      <p class="reason" data-newproject-reason>{t("newproject-name-required")}</p>
    {/if}
  {:else if step === 1}
    <label>
      <span>{t("newproject-country")}</span>
      <select data-newproject-country bind:value={country} use:focus>
        {#each home?.countries ?? [] as c (c)}
          <option value={c}>{countryName(c)} ({c})</option>
        {/each}
      </select>
    </label>
  {:else if step === 2}
    <fieldset data-newproject-templates>
      <legend>{t("newproject-template")}</legend>
      <label>
        <input type="radio" name="template" value="" bind:group={templateId} use:focus />
        <span>{t("newproject-template-none")}</span>
      </label>
      {#each home?.templates ?? [] as tpl (tpl.template_id)}
        <label data-template={tpl.template_id}>
          <input type="radio" name="template" value={tpl.template_id} bind:group={templateId} />
          <span>{tpl.name}</span>
          <small>{t(`newproject-template-source-${tpl.source}`)}</small>
        </label>
      {/each}
    </fieldset>
  {:else}
    <fieldset>
      <legend>{t("newproject-options")}</legend>
      <label>
        <span>{t("newproject-units-length")}</span>
        <select data-newproject-length bind:value={length} use:focus>
          {#each UNITS_LENGTH as u (u)}
            <option value={u}>{t(`newproject-unit-${u}`)}</option>
          {/each}
        </select>
      </label>
      <label>
        <span>{t("newproject-units-area")}</span>
        <select data-newproject-area bind:value={area}>
          {#each UNITS_AREA as u (u)}
            <option value={u}>{t(`newproject-unit-${u}`)}</option>
          {/each}
        </select>
      </label>
      <label>
        <span>{t("newproject-levels")}</span>
        <input data-newproject-levels type="number" min="1" max="5" bind:value={count} />
      </label>
      <label class="check">
        <input data-newproject-basement type="checkbox" bind:checked={basement} />
        <span>{t("newproject-basement")}</span>
      </label>
    </fieldset>
  {/if}

  <div class="actions">
    <button type="button" data-newproject-cancel onclick={onCancel}>{t("newproject-cancel")}</button>
    {#if step > 0}
      <button type="button" data-newproject-back onclick={() => (step -= 1)}>{t("newproject-back")}</button>
    {/if}
    {#if step < STEPS.length - 1}
      <button type="button" data-newproject-next disabled={step === 0 && empty} onclick={next}>
        {t("newproject-next")}
      </button>
    {/if}
    <button type="button" class="primary" data-newproject-create disabled={empty || busy} onclick={create}>
      {t("newproject-create")}
    </button>
  </div>
</form>

<style>
  .wizard { display: grid; gap: var(--space-3, 12px); max-width: 480px; margin: 0 auto; padding: var(--space-4, 16px); }
  h1 { font-size: 1.2rem; margin: 0; }
  .steps { display: flex; gap: 12px; list-style: none; padding: 0; margin: 0; font-size: 0.85rem; color: var(--ink-2, #666); }
  .steps .current { color: var(--ink, #111); font-weight: 600; }
  .steps .done { color: var(--accent, #2563eb); }
  label { display: grid; gap: 4px; }
  label.check, fieldset label:has(input[type="radio"]) { grid-template-columns: auto 1fr auto; align-items: center; gap: 8px; }
  fieldset { display: grid; gap: 8px; border: 1px solid var(--line, #ddd); border-radius: var(--radius-2, 6px); }
  .reason { color: var(--danger, #b91c1c); margin: 0; font-size: 0.85rem; }
  .actions { display: flex; gap: 8px; justify-content: flex-end; }
  small { color: var(--ink-2, #666); }
</style>
