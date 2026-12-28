<script>
  // Inspecteur (S14.1/REQ-05, REQ-06) : formulaire construit d'après les champs que donne
  // l'application (schéma de la commande `*.update` du type de l'objet). Chaque modification
  // appelle cette commande ; aucune règle n'est vérifiée ici.
  import { tick } from "svelte";
  import { api } from "./lib/api.js";
  import { label, valueLabel } from "./lib/i18n.js";
  import PhaseSwatch from "../../../shared/ui/phase/PhaseSwatch.svelte";

  // `phases` : légende du projet ; l'état de l'objet s'affiche avec le même échantillon
  // (S14.12/REQ-06).
  let { form, selected = 0, phases = null, lang = null, t, run } = $props();
  let look = $derived(form?.phase ? phases?.states?.find((s) => s.state === form.phase) : null);

  // Nom propre à la commande, là où le nom commun dirait autre chose (comme la barre de commande).
  const fieldName = (command, f) => {
    const name = f.name.replaceAll(".", "-");
    const common = label(t, `inspector-field-${name}`, f.description || f.name);
    return label(t, `inspector-field-${String(command).replaceAll(".", "-")}-${name}`, common);
  };

  /** Enregistre `value`, puis remet dans la saisie `el` la valeur du projet : après un refus, celle
   *  d'avant. Une nouvelle saisie commencée entre-temps reste. */
  async function save(el, prefix, field, value, reset) {
    const sent = el.value;
    await run(api.setProperty(prefix + field.name, value));
    await tick();
    const id = prefix.slice(0, -1);
    const from = id ? form?.sections?.find((x) => x.id === id) : form;
    const now = from?.fields.find((f) => f.name === field.name);
    if (now && el.value === sent) reset(now);
  }

  function commit(el, prefix, field, raw, reset) {
    if (unclear(field, raw)) {
      const example = String(raw).trim().replace(",", ".");
      reset(field);
      return run(Promise.reject(new Error(t("inspector-number-unclear", { value: String(raw).trim(), example }))));
    }
    let value = raw;
    if (field.kind === "number") value = String(raw).trim() === "" ? null : decimal(raw);
    else if (field.kind === "integer") value = raw === "" ? null : parseInt(raw, 10);
    else if (field.kind === "boolean") value = Boolean(raw);
    else if (field.kind === "choice") value = field.choices[Number(raw)]?.value ?? null;
    if (field.kind === "number" || field.kind === "integer") {
      // Texte qui n'est pas un nombre : la saisie reprend la valeur du projet.
      if (value !== null && Number.isNaN(value)) return reset(field);
    }
    save(el, prefix, field, value, reset);
  }

  function commitPoint(el, prefix, field, i) {
    const n = decimal(el.value);
    if (Number.isNaN(n)) return (el.value = shown(field.value?.[i]));
    const p = [...(field.value ?? [0, 0])];
    p[i] = n;
    save(el, prefix, field, p, (f) => (el.value = shown(f.value?.[i])));
  }

  // Affichage au centième de millimètre près, plus fin sous 1 (λ = 0,035) ; la valeur enregistrée
  // n'est pas arrondie.
  const shown = (v) => {
    if (typeof v !== "number") return v ?? "";
    const scale = Math.abs(v) < 1 ? 10000 : 100;
    return String(Math.round(v * scale) / scale).replace(".", separator);
  };
  // Virgule ou point selon la langue de l'application. Un champ `type="number"` suit celle du
  // navigateur : en anglais, « 1,3 » y devient 13.
  let separator = $derived(lang ? new Intl.NumberFormat(lang).formatToParts(1.5).find((p) => p.type === "decimal").value : ".");
  // En anglais, « 1,200 » est 1200 : une virgule et trois chiffres séparent les milliers.
  const THOUSANDS = /^[-+]?[1-9]\d{0,2}(,\d{3})+(\.\d*)?$/;
  const grouped = (raw) => separator === "." && THOUSANDS.test(String(raw).replace(/\s/g, ""));
  const decimal = (raw) => {
    const s = String(raw).replace(/\s/g, "");
    const n = Number(grouped(raw) ? s.replaceAll(",", "") : s.replace(",", "."));
    return s === "" || !Number.isFinite(n) ? NaN : n;
  };
  // Réglage qui n'atteint jamais 1000 (λ, Uw, Sw) : « 1,200 » peut y vouloir dire 1,2 ; à redire.
  const unclear = (field, raw) => field.kind === "number" && field.maximum !== null && field.maximum < 1000 && grouped(raw);

  const choiceIndex = (field) =>
    field.choices.findIndex((c) => JSON.stringify(c.value) === JSON.stringify(field.value));
</script>

<!-- Champ `field` de `command` ; `prefix` désigne la section (`<section>/`). -->
{#snippet control(field, command, prefix)}
  <label class="field" data-field={prefix + field.name} title={field.description}>
    <span class="name">{fieldName(command, field)}</span>
    {#if field.kind === "number"}
      <input
        type="text"
        inputmode="decimal"
        autocomplete="off"
        aria-describedby={field.note ? `note-${prefix}${field.name}` : undefined}
        value={shown(field.value)}
        onchange={({ currentTarget: el }) => commit(el, prefix, field, el.value, (f) => (el.value = shown(f.value)))}
      />
    {:else if field.kind === "integer"}
      <input
        type="number"
        step="1"
        min={field.minimum ?? undefined}
        max={field.maximum ?? undefined}
        value={shown(field.value)}
        onchange={({ currentTarget: el }) => commit(el, prefix, field, el.value, (f) => (el.value = shown(f.value)))}
      />
    {:else if field.kind === "text"}
      <input type="text" value={field.value ?? ""} onchange={({ currentTarget: el }) => commit(el, prefix, field, el.value, (f) => (el.value = f.value ?? ""))} />
    {:else if field.kind === "boolean"}
      <input type="checkbox" checked={Boolean(field.value)} onchange={({ currentTarget: el }) => commit(el, prefix, field, el.checked, (f) => (el.checked = Boolean(f.value)))} />
    {:else if field.kind === "choice"}
      <select value={String(choiceIndex(field))} onchange={({ currentTarget: el }) => commit(el, prefix, field, el.value, (f) => (el.value = String(choiceIndex(f))))}>
        {#if choiceIndex(field) < 0}<option value="-1"></option>{/if}
        {#each field.choices as c, i (i)}
          <option value={String(i)}>{valueLabel(t, command, c.value, c.description || String(c.value))}</option>
        {/each}
      </select>
    {:else if field.kind === "point"}
      <span class="point">
        {#each [0, 1] as i (i)}
          <input type="text" inputmode="decimal" autocomplete="off" value={shown(field.value?.[i])} onchange={(e) => commitPoint(e.currentTarget, prefix, field, i)} />
        {/each}
      </span>
    {:else}
      <output>{field.value === null ? "" : "…"}</output>
    {/if}
  </label>
  {#if field.note}<p class="note" id={`note-${prefix}${field.name}`} data-field-note={prefix + field.name}>{t(field.note)}</p>{/if}
{/snippet}

{#if !form}
  <p class="empty">{selected > 0 ? t("inspector-readonly") : t("inspector-empty")}</p>
{:else}
  <p class="what" data-category={form.category}>
    {label(t, `inspector-category-${form.category}`, form.category)}
    {#if selected > 1}<span>({t("inspector-selected", { count: selected })})</span>{/if}
  </p>
  {#if look}
    <p class="phase" data-object-phase={look.state}>
      <PhaseSwatch {look} />{t("legend-phase-state", { state: t(`legend-phase-${look.state}`) })}
    </p>
  {/if}
  {#if form.advanced_hint}
    <p class="hint" data-advanced-hint>{t("inspector-advanced-hint")}</p>
  {/if}
  <form data-command={form.command} onsubmit={(e) => e.preventDefault()}>
    {#each form.fields as field (field.name)}
      {@render control(field, form.command, "")}
    {/each}
  </form>
  {#each form.sections ?? [] as section (section.id)}
    <form data-command={section.command} data-section={section.id} onsubmit={(e) => e.preventDefault()}>
      <h3>{t(section.title)}{#if section.name}{" : "}{section.name}{/if}</h3>
      {#if section.note}<p class="note" data-section-note>{t(section.note)}</p>{/if}
      {#each section.fields as field (field.name)}
        {@render control(field, section.command, `${section.id}/`)}
      {/each}
    </form>
  {/each}
{/if}

<style>
  .phase { display: flex; align-items: center; gap: 6px; margin: 4px 10px; }
  .empty, .what { margin: 4px 10px; color: var(--muted); }
  .what { color: var(--ink); font-weight: 600; }
  .hint { margin: 4px 10px; color: var(--muted); font-size: 0.923rem; font-style: italic; }
  .note { margin: 0; color: var(--muted); font-size: 0.923rem; }
  form { display: grid; gap: 6px; padding: 4px 10px 10px; }
  h3 { margin: 4px 0 0; font-size: 0.923rem; font-weight: 600; }
  .field { display: grid; grid-template-columns: 1fr 1.2fr; align-items: center; gap: 8px; }
  .name { color: var(--muted); }
  .point { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
  input[type="checkbox"] { justify-self: start; }
</style>
