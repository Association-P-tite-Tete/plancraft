<script>
  // Réglages d'un format, tirés du schéma de sa commande (REQ-02) : les principaux d'abord, les
  // autres sous « Plus de réglages ».
  import { convert } from "./export.js";

  let { format, values = $bindable(), disabled = false, t } = $props();

  let main = $derived(format.options.filter((o) => o.main));
  let more = $derived(format.options.filter((o) => !o.main));
</script>

{#snippet field(o)}
  <label data-option={o.name} class:check={o.kind === "boolean"}>
    {#if o.kind === "boolean"}
      <input type="checkbox" checked={values[o.name] === true} onchange={(e) => (values[o.name] = e.currentTarget.checked)} />
      <span>{o.label}</span>
    {:else}
      <span>{o.label}{#if o.required && o.kind !== "choice"}&nbsp;*{/if}</span>
      {#if o.kind === "choice"}
        <select
          value={values[o.name] === null || values[o.name] === undefined ? "" : String(values[o.name])}
          onchange={(e) => (values[o.name] = convert(o, e.currentTarget.value))}
        >
          {#if !o.required}<option value="">{o.empty || t("export-dialog-default")}</option>{/if}
          {#each o.choices as c (String(c.value))}
            <option value={String(c.value)}>{c.label}</option>
          {/each}
        </select>
      {:else}
        <input
          type={o.kind === "number" || o.kind === "integer" ? "number" : "text"}
          min={o.minimum ?? undefined}
          max={o.maximum ?? undefined}
          value={values[o.name] ?? ""}
          onchange={(e) => (values[o.name] = convert(o, e.currentTarget.value))}
        />
      {/if}
    {/if}
  </label>
{/snippet}

{#if format.options.length}
  <fieldset data-options={format.id} aria-label={format.name} {disabled}>
    {#each main as o (o.name)}{@render field(o)}{/each}
    {#if more.length}
      <details data-more-options>
        <summary>{t("export-dialog-more")}</summary>
        {#each more as o (o.name)}{@render field(o)}{/each}
      </details>
    {/if}
  </fieldset>
{/if}

<style>
  fieldset { min-width: 0; margin: 0; padding: 0; border: 0; display: flex; flex-direction: column; gap: 12px; }
  label { display: flex; flex-direction: column; gap: 4px; font-weight: 500; }
  label.check { flex-direction: row; align-items: flex-start; }
  select, label:not(.check) input { width: 100%; min-height: 34px; padding: 4px 8px; font-weight: 400; }
  summary { min-height: 28px; color: var(--accent); cursor: pointer; }
  details[open] { display: flex; flex-direction: column; }
  details label { margin-top: 10px; }
</style>
