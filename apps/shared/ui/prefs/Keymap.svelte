<script>
  // Raccourcis clavier (S25.3) : tableau des actions de `keymap.get`, changées par `keymap.set` et
  // `keymap.reset`. Conflits et raccourcis réservés sont décidés par la commande ; son refus
  // s'affiche sous la ligne.
  import { onMount, tick } from "svelte";
  import { shortcutLabel, shortcutOf, shortcutText } from "../a11y/keys.js";

  /** `keymap.note` : ce que l'hôte ne peut pas suivre (raccourcis gardés par le navigateur). */
  let { t, keymap } = $props();
  let table = $state();

  let actions = $state([]);
  let query = $state("");
  /** Action dont le raccourci est en train d'être tapé. */
  let capture = $state(null);
  /** Dernier refus : `{ id, message }`. */
  let refusal = $state(null);

  const label = (s) => shortcutLabel(s, t);
  const plain = (s) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  let groups = $derived.by(() => {
    const q = plain(query.trim());
    const out = [];
    for (const a of actions) {
      const name = t(a.label_key);
      const keys = a.effective ? label(a.effective) : "";
      if (q && ![name, t(a.group_key), keys].some((s) => plain(s).includes(q))) continue;
      if (out.at(-1)?.key !== a.group_key) out.push({ key: a.group_key, rows: [] });
      out.at(-1).rows.push({ ...a, name, keys });
    }
    return out;
  });

  async function load() {
    actions = (await keymap.get()).actions;
  }
  onMount(() => {
    load().catch((e) => (refusal = { id: null, message: e?.message ?? String(e) }));
  });

  async function change(id, work) {
    refusal = null;
    capture = null;
    try {
      await work();
      await load();
    } catch (e) {
      // La commande écrit `CmdOrCtrl+Shift` ; le lecteur voit les touches de son clavier.
      refusal = { id, message: shortcutText(e?.message ?? String(e), t) };
    }
    // Le bouton ↺ disparaît avec la ligne rétablie : le focus reste sur la ligne.
    await tick();
    if (id && document.activeElement === document.body) table?.querySelector(`[data-action="${id}"] [data-keymap-key]`)?.focus();
  }

  function keydown(e, id) {
    if (capture !== id) return;
    // Tab laisse le champ comme il était et passe au suivant.
    if (e.key === "Tab") {
      capture = null;
      return;
    }
    e.preventDefault();
    e.stopPropagation();
    const bare = !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey;
    if (bare && e.key === "Escape") capture = null;
    else if (bare && (e.key === "Delete" || e.key === "Backspace")) change(id, () => keymap.set(id, null));
    else {
      const shortcut = shortcutOf(e);
      if (shortcut) change(id, () => keymap.set(id, shortcut));
    }
  }
</script>

<div class="keymap" data-keymap>
  <div class="head">
    <input type="search" bind:value={query} placeholder={t("keymap-filter")} aria-label={t("keymap-filter")} data-keymap-filter />
    <button type="button" data-keymap-cheatsheet onclick={() => keymap.cheatsheet()}>{t("keymap-cheatsheet")}</button>
    <button type="button" data-keymap-reset-all onclick={() => change(null, () => keymap.reset([]))}>{t("keymap-reset-all")}</button>
  </div>
  {#if refusal && refusal.id === null}<p class="refusal" role="alert">{refusal.message}</p>{/if}
  {#if keymap.note}<p class="muted" data-keymap-note>{keymap.note}</p>{/if}
  <table bind:this={table}>
    <thead>
      <tr><th scope="col">{t("keymap-action")}</th><th scope="col">{t("keymap-context")}</th><th scope="col">{t("keymap-shortcut")}</th></tr>
    </thead>
    {#each groups as g (g.key)}
      <tbody>
        <tr class="group"><th scope="rowgroup" colspan="3">{t(g.key)}</th></tr>
        {#each g.rows as a (a.id)}
          <tr data-action={a.id}>
            <td>{a.name}</td>
            <td class="muted">{t(`keymap-context-${a.context}`)}</td>
            <td class="keys">
              <button
                type="button"
                class="key"
                class:none={!a.effective}
                aria-label={`${t("keymap-change", { name: a.name })} : ${capture === a.id ? t("keymap-press") : a.keys || t("keymap-none")}`}
                aria-describedby={capture === a.id ? "keymap-press-hint" : undefined}
                aria-pressed={capture === a.id}
                data-keymap-key
                onclick={() => { refusal = null; capture = capture === a.id ? null : a.id; }}
                onkeydown={(e) => keydown(e, a.id)}
                onblur={() => { if (capture === a.id) capture = null; }}
              >{capture === a.id ? t("keymap-press") : a.keys || t("keymap-none")}</button>
              {#if a.effective !== a.default}
                <button type="button" class="undo" data-keymap-reset title={t("keymap-reset", { name: a.name })} aria-label={t("keymap-reset", { name: a.name })} onclick={() => change(a.id, () => keymap.reset([a.id]))}>↺</button>
              {/if}
            </td>
          </tr>
          {#if capture === a.id}
            <tr><td colspan="3" class="muted note" id="keymap-press-hint">{t("keymap-press-hint")}</td></tr>
          {/if}
          {#if refusal?.id === a.id}
            <tr><td colspan="3"><span class="refusal note" role="alert" data-keymap-refusal>{refusal.message}</span></td></tr>
          {/if}
        {/each}
      </tbody>
    {:else}
      {#if actions.length}<tbody><tr><td colspan="3" class="muted">{t("keymap-empty")}</td></tr></tbody>{/if}
    {/each}
  </table>
</div>

<style>
  .keymap { flex: 1 1 auto; min-height: 0; overflow-y: auto; padding: var(--space-3, 12px); display: grid; align-content: start; gap: var(--space-3, 12px); }
  p { margin: 0; }
  .head { display: flex; flex-wrap: wrap; gap: 8px; }
  .head input { flex: 1 1 14rem; min-width: 0; }
  table { width: 100%; border-collapse: collapse; }
  th { text-align: left; font-weight: 600; }
  td, th { padding: 4px 6px; border-bottom: 1px solid var(--line); }
  .group th { padding-top: 12px; }
  .muted { color: var(--muted); }
  .keys { white-space: nowrap; }
  .key { min-width: 8rem; text-align: center; }
  .key.none { color: var(--muted); }
  .key[aria-pressed="true"] { outline: 2px solid var(--accent); }
  .undo { border: 0; background: none; }
  .note { border-bottom: 0; }
  .refusal { color: var(--warn); }
</style>
