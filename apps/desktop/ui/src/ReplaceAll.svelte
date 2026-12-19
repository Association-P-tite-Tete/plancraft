<script>
  // « Remplacer partout » (S14.6) : l'application donne le modèle sélectionné et les modèles de
  // la même catégorie ; le panneau choisit la cible et la portée puis appelle
  // `object.replace_all`. Aucune règle n'est vérifiée ici.
  import { api } from "./lib/api.js";

  let { options, t, run } = $props();

  let target = $state("");
  let scope = $state("project");
  let result = $state(null);

  $effect(() => {
    // Nouvelle source : première cible proposée.
    const first = options?.targets?.[0]?.model_id ?? "";
    if (!options?.targets?.some((m) => m.model_id === target)) target = first;
  });

  async function apply() {
    if (!target) return;
    result = null;
    await run(api.replaceAll(target, scope).then((r) => (result = r)));
  }
</script>

{#if options}
  <div class="replace" data-replace-all>
    <p class="source">{t("replace_all-source", { name: options.source.name, count: options.count })}</p>
    {#if options.targets.length === 0}
      <p class="muted">{t("replace_all-no-target")}</p>
    {:else}
      <label>
        <span>{t("replace_all-target")}</span>
        <select data-replace-target bind:value={target}>
          {#each options.targets as m (m.model_id)}
            <option value={m.model_id}>{m.name}</option>
          {/each}
        </select>
      </label>
      <label>
        <span>{t("replace_all-scope")}</span>
        <select data-replace-scope bind:value={scope}>
          <option value="project">{t("replace_all-scope-project")}</option>
          <option value="level">{t("replace_all-scope-level")}</option>
          <option value="selection">{t("replace_all-scope-selection")}</option>
        </select>
      </label>
      <button type="button" data-replace-apply onclick={apply}>{t("replace_all-apply")}</button>
    {/if}
    {#if result}
      <p class="result" data-replace-result>
        {t("replace_all-result", { replaced: result.replaced, skipped: result.skipped?.length ?? 0 })}
      </p>
    {/if}
  </div>
{/if}

<style>
  .replace { display: grid; gap: 6px; padding: 6px 10px 10px; border-top: 1px solid var(--line); }
  .source { margin: 0; font-weight: 600; }
  label { display: grid; grid-template-columns: 1fr 1.2fr; align-items: center; gap: 8px; }
  label span, .muted { color: var(--muted); }
  .muted, .result { margin: 0; }
  button { justify-self: end; }
</style>
