<script>
  // Dessins des types d'une lucarne ou d'une fenêtre de toit (S15.10) : les mêmes pour l'outil
  // actif (REQ-02, REQ-04) et pour l'objet choisi (REQ-08). `set(champ, valeur)` passe par la
  // commande, qui décide et rend l'erreur traduite.
  import { onMount } from "svelte";
  import Icon from "../Icon.svelte";
  import TypePicker from "./TypePicker.svelte";
  import { actions, changes, current, groups, states } from "./roof.js";

  /** `values` : valeurs actuelles des champs de `command`. */
  let { command, values = {}, disabled = false, t, call, set } = $props();
  let types = $state(null);
  let shown = $derived(groups(command, types));

  async function choose(g, value) {
    for (const [field, v] of changes(command, g, value, values)) await set(field, v);
  }

  onMount(async () => {
    types = await call("roof_opening.types", {});
  });
</script>

{#if shown.length}
  <div class="roof-types" data-roof-types={command}>
    {#each shown as g (g.field)}
      <div data-type-group={g.field}>
        <TypePicker legend={t(g.legend)} items={states(command, g)} value={current(g, values)} {disabled} {t} pick={(v) => choose(g, v)} />
        {#each actions(command, g) as a (a.value)}
          <button type="button" class="action" data-type-action={a.value} {disabled} onclick={() => choose(g, a.value)}>
            <Icon id={a.icon} size={24} />{t(a.action_key)}
          </button>
        {/each}
      </div>
    {/each}
  </div>
{/if}

<style>
  .roof-types { display: grid; gap: 10px; padding: 4px 10px 10px; }
  .action { display: flex; align-items: center; gap: 6px; margin-top: 6px; border: 1px solid var(--line); border-radius: var(--radius-medium); }
</style>
