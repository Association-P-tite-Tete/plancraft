<script>
  // Onglet Décence (S05.4) : résultat de `decency.check` par logement, critères mesurés et seuils
  // par pièce principale possible. Aucun seuil ni calcul ici (INV-7).
  import { codeKey } from "../rooms/rooms.js";
  import { decencyWarnings, measure } from "./checks.js";

  let { report = null, lang = "fr", t, onPick = () => {} } = $props();
</script>

{#each decencyWarnings(t, report) as w (w.code + (w.rule_id ?? ""))}
  <p class="warning" data-decency-warning={w.code}>{w.text}</p>
{/each}
{#if report && !report.dwellings.length && report.thresholds}
  <p class="empty" data-decency-empty>{t("panel-decency-empty")}</p>
{/if}
{#each report?.dwellings ?? [] as d (d.lot_id ?? "")}
  <section class="dwelling" data-decency-dwelling={d.lot_id ?? ""} data-decency-ok={d.ok}>
    <h3>
      <span class:bad={!d.ok}>{d.ok ? "✓" : "✕"}</span>
      {d.number ? t("panel-decency-lot", { number: d.number }) : t("panel-decency-whole")} :
      <span class:bad={!d.ok}>{d.ok ? t("panel-decency-met") : t("panel-decency-not-met")}</span>
    </h3>
    {#if !d.rooms.length}
      <p class="empty">{t("panel-decency-no-room")}</p>
    {:else}
      <table>
        <thead>
          <tr>
            <th>{t("panel-rooms-name-col")}</th>
            {#each d.rooms[0].criteria as c (c.key)}
              <th class="num">{t(codeKey("panel-decency-criterion", c.key))}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each d.rooms as r (r.room_id)}
            <tr data-decency-room={r.room_id}>
              <td>
                <button type="button" class="pick" title={t("panel-checks-pick-hint")} onclick={() => onPick(r.room_id)}>
                  {r.ok ? "✓" : "✕"} {r.name}
                </button>
              </td>
              {#each r.criteria as c (c.key)}
                <td class="num" class:bad={!c.ok} data-decency-criterion={c.key}>
                  {measure(c.measured, c.unit, lang)}
                  <span class="limit">{t("panel-decency-min", { value: measure(c.threshold, c.unit, lang) })}</span>
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>
{/each}
{#if report?.dwellings?.length}
  <p class="empty">{t("panel-decency-hint")}</p>
{/if}

<style>
  .dwelling { padding: 0 6px; }
  h3 { font-size: 0.8125rem; margin: 8px 4px 4px; }
  table { width: 100%; border-collapse: collapse; font-size: 0.75rem; }
  th { text-align: left; color: var(--muted); font-weight: normal; padding: 2px 4px; }
  td { padding: 2px 4px; border-top: 1px solid var(--line); vertical-align: top; }
  th.num, .num { text-align: right; }
  .limit { display: block; color: var(--muted); }
  .bad { color: var(--warn); font-weight: 600; }
  .pick { min-height: 24px; text-align: left; }
  .warning { color: var(--warn); font-size: 0.75rem; margin: 4px 10px; }
  .empty { color: var(--muted); font-size: 0.75rem; margin: 4px 10px; }
</style>
