<script>
  // Fenêtre Préférences (S25.2/REQ-13) : formulaire généré depuis `prefs.schema` (groupes, type,
  // bornes et valeurs permises de chaque préférence) ; aucune liste de champs ici (INV-2).
  // Chaque champ s'applique tout de suite (`prefs.set`) ; « Rétablir » remet le groupe à ses
  // valeurs par défaut (`prefs.reset`). Libellés par clés `prefs-*` (INV-6).
  // Second onglet : raccourcis clavier (S25.3), quand l'hôte donne `keymap`.
  import Keymap from "./Keymap.svelte";

  let { form, t, onSet, onReset, keymap = null } = $props();
  let tab = $state("settings");

  const prop = (key) => form?.schema?.properties?.[key] ?? {};
  const kind = (p) => (p.enum ? "enum" : p.type);
  // Libellé d'une valeur permise : langue écrite dans sa langue, sinon la valeur.
  const option = (key, v) => (key === "language" ? t(`prefs-language-name-${v}`) : v);

  function change(key, p, ev) {
    const el = ev.currentTarget;
    let v = el.type === "checkbox" ? el.checked : el.value;
    if (p.type === "integer") {
      v = Number.parseInt(v, 10);
      if (Number.isNaN(v)) return;
    }
    onSet(key, v);
  }
</script>

{#if form}
  {#if keymap}
    <div class="tabs" role="tablist" aria-label={t("prefs-title")}>
      {#each ["settings", "shortcuts"] as id (id)}
        <button type="button" role="tab" aria-selected={tab === id} data-prefs-tab={id} onclick={() => (tab = id)}>{t(id === "settings" ? "keymap-settings" : "keymap-title")}</button>
      {/each}
    </div>
  {/if}
  {#if tab === "shortcuts"}
    <Keymap {t} {keymap} />
  {:else}
  <form class="prefs" data-prefs onsubmit={(e) => e.preventDefault()}>
    <h1>{t("prefs-title")}</h1>
    {#each form.groups as g (g.id)}
      <fieldset data-prefs-group={g.id}>
        <legend>{t(g.label_key)}</legend>
        {#each g.keys as key (key)}
          {@const p = prop(key)}
          <label data-pref={key}>
            <span>{t(p["x-plancraft-label"])}</span>
            {#if kind(p) === "enum"}
              <select value={form.values[key]} onchange={(e) => change(key, p, e)}>
                {#each p.enum as v (v)}
                  <option value={v}>{option(key, v)}</option>
                {/each}
              </select>
            {:else if kind(p) === "boolean"}
              <input type="checkbox" checked={form.values[key]} onchange={(e) => change(key, p, e)} />
            {:else if kind(p) === "integer"}
              <input
                type="number"
                min={p.minimum}
                max={p.maximum}
                value={form.values[key]}
                onchange={(e) => change(key, p, e)}
              />
            {:else}
              <input type="text" value={form.values[key]} onchange={(e) => change(key, p, e)} />
            {/if}
          </label>
        {/each}
        <button type="button" data-prefs-reset={g.id} onclick={() => onReset(g.keys)}>
          {t("prefs-reset-group")}
        </button>
      </fieldset>
    {/each}
  </form>
  {/if}
{/if}

<style>
  /* Fenêtre du bureau : la page ne défile pas (app.css), le formulaire défile lui-même. */
  .prefs { flex: 1 1 auto; min-height: 0; overflow-y: auto; align-content: start; display: grid; gap: var(--space-3, 12px); padding: var(--space-3, 12px); }
  .tabs { flex: none; display: flex; gap: 4px; padding: var(--space-2, 8px) var(--space-3, 12px) 0; border-bottom: 1px solid var(--line); }
  .tabs button { border: 0; border-bottom: 2px solid transparent; border-radius: 0; background: none; color: var(--ink); padding: 6px 10px; }
  .tabs button[aria-selected="true"] { border-bottom-color: var(--accent); font-weight: 600; }
  h1 { font-size: 1.1rem; margin: 0; }
  fieldset { display: grid; gap: 6px; border: 1px solid var(--line); border-radius: var(--radius-medium); }
  label { display: grid; grid-template-columns: 1fr auto; align-items: center; gap: 8px; }
  fieldset button { justify-self: end; }
</style>
