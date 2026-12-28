<script>
  // Onglet Pièces (S24.7) : une ligne par pièce avec nom, usage, surface de plancher et surface
  // habitable de `surface.report` (REQ-01), groupées par niveau avec le total du rapport
  // (REQ-02) ; nom et usage modifiables sur la ligne (REQ-04) ; avertissements traduits avec la
  // règle citée (REQ-05) ; repère « règle non vérifiée » (REQ-11) ; état vide (REQ-12).
  import { tick } from "svelte";
  import { m2, codeKey, warningText } from "./rooms.js";

  let {
    groups = [],
    usages = [],
    checked = [],
    unverified = false,
    lang = "fr",
    t,
    onSelect = () => {},
    onToggle = () => {},
    onUpdate = () => {},
  } = $props();

  let editing = $state(null);
  let field = $state();
  let draft = $state("");

  function startRename(room) {
    editing = room.room_id;
    draft = room.name;
  }

  // Entrée et Échap retirent le champ : la perte du focus qui suit ne renomme pas une seconde fois.
  function commitRename(room) {
    if (editing !== room.room_id) return;
    const name = draft.trim();
    editing = null;
    if (name && name !== room.name) onUpdate(room.room_id, { name });
  }

  // Les deux touches restent au champ : Échap ne quitte pas l'outil en cours dans le plan, et Entrée
  // n'active pas le nom, qui reprend le focus.
  async function renameKey(e, room) {
    if (e.key !== "Enter" && e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    const row = field?.closest("tr");
    if (e.key === "Enter") commitRename(room);
    else editing = null;
    await tick();
    row?.querySelector("[data-room-select]")?.focus();
  }

  let empty = $derived(groups.every((g) => !g.rooms.some((r) => !r.not_closed)));
</script>

{#if empty}
  <p class="empty" data-rooms-empty>{t("panel-rooms-empty")}</p>
{/if}
{#each groups as g (g.level_id)}
  <table class="rooms" data-rooms-level={g.level_id}>
    {#if groups.length > 1}
      <caption>{g.name}</caption>
    {/if}
    <thead>
      <tr>
        <td></td>
        <th>{t("panel-rooms-name-col")}</th>
        <th>{t("panel-rooms-usage")}</th>
        <th class="num">{t("panel-rooms-floor")}</th>
        <th class="num">{t("panel-rooms-habitable")}</th>
      </tr>
    </thead>
    <tbody>
      {#each g.rooms as r (r.room_id)}
        <tr data-room={r.room_id} class:open={r.not_closed}>
          <td>
            <input
              type="checkbox"
              aria-label={r.name}
              checked={checked.includes(r.room_id)}
              onchange={(e) => onToggle(r.room_id, e.currentTarget.checked)}
            />
          </td>
          <td>
            {#if editing === r.room_id}
              <!-- svelte-ignore a11y_autofocus -->
              <input
                data-room-name-input
                aria-label={t("panel-rooms-name-col")}
                bind:value={draft}
                autofocus
                onfocus={(e) => e.currentTarget.select()}
                bind:this={field}
                onkeydown={(e) => renameKey(e, r)}
                onblur={() => commitRename(r)}
              />
            {:else}
              <button
                type="button"
                class="name"
                data-room-select={r.room_id}
                title={t("panel-rooms-select-hint")}
                onclick={() => onSelect(r.room_id)}
                ondblclick={() => startRename(r)}
              >{r.name}</button>
            {/if}
            {#each r.warnings as w (w.code + (w.rule_id ?? ""))}
              <span class="warning" data-room-warning={w.code} title={w.rule_id ?? ""}>
                {warningText(t, w)}{#if w.rule_id}<code>{w.rule_id}</code>{/if}
              </span>
            {/each}
          </td>
          <td>
            <select
              data-room-usage={r.room_id}
              aria-label={t("panel-rooms-usage")}
              value={r.usage ?? ""}
              onchange={(e) => onUpdate(r.room_id, { usage: e.currentTarget.value || null })}
            >
              <option value="">–</option>
              {#each usages as u (u)}
                <option value={u}>{t(codeKey("room-usage", u))}</option>
              {/each}
            </select>
          </td>
          <td class="num" data-room-floor>{r.not_closed ? "–" : m2(r.floor_mm2, lang)}</td>
          <td class="num" data-room-habitable>
            {r.not_closed ? "–" : m2(r.habitable_mm2, lang)}
            {#if unverified && r.habitable_mm2 !== undefined && !r.not_closed}
              <span class="badge" data-rule-unverified title={t("panel-rooms-unverified-badge-hint")}>{t("panel-rooms-unverified-badge")}</span>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
    <tfoot>
      <tr data-rooms-total={g.level_id}>
        <td></td>
        <th colspan="2">{t("panel-rooms-total")}</th>
        <td class="num">{m2(g.totals?.floor_mm2, lang)}</td>
        <td class="num">{m2(g.totals?.habitable_mm2, lang)}</td>
      </tr>
    </tfoot>
  </table>
{/each}

<style>
  .rooms { width: calc(100% - 12px); margin: 0 6px 8px; border-collapse: collapse; font-size: 0.75rem; }
  caption { text-align: left; font-weight: 600; padding: 4px 0; }
  th { text-align: left; color: var(--muted); font-weight: normal; padding: 2px 4px; }
  td { padding: 2px 4px; border-top: 1px solid var(--line); vertical-align: top; }
  .num { text-align: right; white-space: nowrap; }
  .name { min-height: 24px; padding: 0; border: none; text-align: left; }
  tr.open { color: var(--muted); }
  .warning { display: block; color: var(--warn); font-size: 0.6875rem; }
  .warning code { margin-left: 4px; }
  .badge { display: inline-block; margin-left: 4px; padding: 0 4px; border-radius: var(--radius-small); background: var(--warn); color: var(--paper); font-size: 0.625rem; }
  .empty { color: var(--muted); padding: 10px; }
  select { max-width: 9em; }
</style>
