<script>
  // Onglet Métrés (S24.12) : totaux de `takeoff.compute` par groupe (REQ-01) ; un clic sur une
  // ligne sélectionne et cadre ses objets (REQ-12).
  import { byGroup, designation, groupName, quantity } from "./takeoff.js";

  let { totals = [], names = {}, lang = "fr", t, onPick = () => {} } = $props();
  let groups = $derived(byGroup(totals));
</script>

{#if !totals.length}
  <p class="empty" data-takeoff-empty>{t("panel-takeoff-empty")}</p>
{/if}
{#each groups as g (JSON.stringify(g.group))}
  <table class="takeoff" data-takeoff-group={groupName(t, g.group, names)}>
    <caption>{groupName(t, g.group, names)}</caption>
    <tbody>
      {#each g.rows as row, i (i)}
        <tr data-takeoff-row>
          <td>
            <button type="button" class="pick" title={t("panel-takeoff-pick-hint")} onclick={() => onPick(row.object_ids ?? [])}>
              {designation(t, row)}
            </button>
          </td>
          <td class="num" data-takeoff-qty>{quantity(row.quantity, row.unit, lang)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/each}

<style>
  .takeoff { width: calc(100% - 12px); margin: 0 6px 8px; border-collapse: collapse; font-size: 0.75rem; }
  caption { text-align: left; font-weight: 600; padding: 4px 0; }
  td { padding: 2px 4px; border-top: 1px solid var(--line); }
  .num { text-align: right; white-space: nowrap; }
  .pick { min-height: 24px; padding: 0; border: none; text-align: left; }
  .empty { color: var(--muted); padding: 10px; }
</style>
