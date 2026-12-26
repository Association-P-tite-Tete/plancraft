<script>
  // Inspecteur (S14.1/REQ-05, REQ-06) : formulaire construit d'après les champs que donne
  // l'application (schéma de la commande `*.update` du type de l'objet). Chaque modification
  // appelle cette commande ; aucune règle n'est vérifiée ici.
  import { api } from "./lib/api.js";
  import { label, valueLabel } from "./lib/i18n.js";
  import PhaseSwatch from "../../../shared/ui/phase/PhaseSwatch.svelte";

  // `phases` : légende du projet ; l'état de l'objet s'affiche avec le même échantillon
  // (S14.12/REQ-06).
  let { form, selected = 0, phases = null, t, run } = $props();
  let look = $derived(form?.phase ? phases?.states?.find((s) => s.state === form.phase) : null);

  // Nom propre à la commande, là où le nom commun dirait autre chose (comme la barre de commande).
  const fieldName = (f) => {
    const common = label(t, `inspector-field-${f.name}`, f.description || f.name);
    return label(t, `inspector-field-${String(form.command).replaceAll(".", "-")}-${f.name}`, common);
  };

  function commit(field, raw) {
    let value = raw;
    if (field.kind === "number") value = raw === "" ? null : Number(String(raw).replace(",", "."));
    else if (field.kind === "integer") value = raw === "" ? null : parseInt(raw, 10);
    else if (field.kind === "boolean") value = Boolean(raw);
    else if (field.kind === "choice") value = field.choices[Number(raw)]?.value ?? null;
    if (field.kind === "number" || field.kind === "integer") {
      if (value !== null && Number.isNaN(value)) return;
    }
    run(api.setProperty(field.name, value));
  }

  function commitPoint(field, i, raw) {
    const n = Number(String(raw).replace(",", "."));
    if (Number.isNaN(n)) return;
    const p = [...(field.value ?? [0, 0])];
    p[i] = n;
    run(api.setProperty(field.name, p));
  }

  // Affichage au centième de millimètre près ; la valeur enregistrée n'est pas arrondie.
  const shown = (v) => (typeof v === "number" ? Math.round(v * 100) / 100 : (v ?? ""));

  const choiceIndex = (field) =>
    field.choices.findIndex((c) => JSON.stringify(c.value) === JSON.stringify(field.value));
</script>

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
      <label class="field" data-field={field.name} title={field.description}>
        <span class="name">{fieldName(field)}</span>
        {#if field.kind === "number" || field.kind === "integer"}
          <input
            type="number"
            step={field.kind === "integer" ? 1 : "any"}
            min={field.minimum ?? undefined}
            max={field.maximum ?? undefined}
            value={shown(field.value)}
            onchange={(e) => commit(field, e.currentTarget.value)}
          />
        {:else if field.kind === "text"}
          <input type="text" value={field.value ?? ""} onchange={(e) => commit(field, e.currentTarget.value)} />
        {:else if field.kind === "boolean"}
          <input type="checkbox" checked={Boolean(field.value)} onchange={(e) => commit(field, e.currentTarget.checked)} />
        {:else if field.kind === "choice"}
          <select value={String(choiceIndex(field))} onchange={(e) => commit(field, e.currentTarget.value)}>
            {#if choiceIndex(field) < 0}<option value="-1"></option>{/if}
            {#each field.choices as c, i (i)}
              <option value={String(i)}>{valueLabel(t, form.command, c.value, c.description || String(c.value))}</option>
            {/each}
          </select>
        {:else if field.kind === "point"}
          <span class="point">
            {#each [0, 1] as i (i)}
              <input type="number" step="any" value={shown(field.value?.[i])} onchange={(e) => commitPoint(field, i, e.currentTarget.value)} />
            {/each}
          </span>
        {:else}
          <output>{field.value === null ? "" : "…"}</output>
        {/if}
      </label>
    {/each}
  </form>
{/if}

<style>
  .phase { display: flex; align-items: center; gap: 6px; margin: 4px 10px; }
  .empty, .what { margin: 4px 10px; color: var(--muted); }
  .what { color: var(--ink); font-weight: 600; }
  .hint { margin: 4px 10px; color: var(--muted); font-size: 0.923rem; font-style: italic; }
  form { display: grid; gap: 6px; padding: 4px 10px 10px; }
  .field { display: grid; grid-template-columns: 1fr 1.2fr; align-items: center; gap: 8px; }
  .name { color: var(--muted); }
  .point { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
  input[type="checkbox"] { justify-self: start; }
</style>
