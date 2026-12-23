<script>
  // Panneau Pièces, surfaces et lots (S24.7, déclaré en S24.2) : aucun calcul propre (INV-7),
  // tout passe par `ui_call` (INV-1). Relu à chaque changement de l'historique, du niveau ou de
  // la phase choisie.
  import RoomsList from "../../../../shared/ui/rooms/RoomsList.svelte";
  import LotsList from "../../../../shared/ui/rooms/LotsList.svelte";
  import { groups, projectWarnings, unverified, warningText, enumOf, createLot, roomPhase, PLAN_VIEW } from "../../../../shared/ui/rooms/rooms.js";
  import { api } from "../lib/api.js";

  let { state: app, t, run } = $props();

  let tab = $state("rooms");
  let allLevels = $state(false);
  let phase = $state("projected");
  let checked = $state([]);
  let report = $state(null);
  let rooms = $state([]);
  let lots = $state(null);
  let usages = $state([]);
  let kinds = $state([]);
  let error = $state(null);

  let levelId = $derived(app.status.level_id);
  let stamp = $derived(`${app.status.project}|${app.status.history_len}|${app.status.history_applied}`);

  async function load(level, all, ph) {
    try {
      const scope = all || !level ? {} : { level_id: level };
      const [r, l, lr] = await Promise.all([
        api.call("surface.report", { ...scope, phase: ph }),
        api.call("room.list", { ...scope, phase: roomPhase(ph) }),
        api.call("lot.report", {}),
      ]);
      report = r;
      rooms = l?.rooms ?? [];
      lots = lr;
      error = null;
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }

  $effect(() => {
    stamp;
    if (app.status.project) load(levelId, allLevels, phase);
  });

  $effect(() => {
    if (!app.status.project || usages.length) return;
    Promise.all([
      api.call("command.describe", { name: "room.update" }),
      api.call("command.describe", { name: "lot.create" }),
    ]).then(([room, lot]) => {
      usages = enumOf(room, "RoomUsage");
      kinds = enumOf(lot, "LotKind");
    });
  });

  // REQ-03 : la pièce devient la sélection du document et la vue plan la cadre.
  async function select(roomId) {
    checked = [roomId];
    await run(
      (async () => {
        await api.call("selection.set", { object_ids: [roomId] });
        await api.call("view.fit", { view_id: PLAN_VIEW, object_ids: [roomId] });
      })(),
    );
  }

  function toggle(roomId, on) {
    checked = on ? [...new Set([...checked, roomId])] : checked.filter((id) => id !== roomId);
    run(api.call("selection.set", { object_ids: checked }));
  }

  // REQ-04 : un seul champ par appel.
  function update(roomId, fields) {
    run(api.call("room.update", { room_id: roomId, ...fields }));
  }

  async function newLot(fields) {
    const roomIds = checked;
    await run(createLot(api.call, { ...fields, roomIds }));
    checked = [];
    tab = "lots";
  }

  let rows = $derived(groups(report, rooms));
  let general = $derived(projectWarnings(report));
</script>

<section class="rooms-panel" aria-label={t("panel-rooms-name")}>
  <div class="bar" role="tablist">
    <button type="button" role="tab" data-rooms-tab="rooms" aria-selected={tab === "rooms"} onclick={() => (tab = "rooms")}>
      {t("panel-rooms-tab-rooms")}
    </button>
    <button type="button" role="tab" data-rooms-tab="lots" aria-selected={tab === "lots"} onclick={() => (tab = "lots")}>
      {t("panel-lots-title")}
    </button>
  </div>
  <div class="filters">
    <label>
      <input type="checkbox" data-rooms-all bind:checked={allLevels} />
      {t("panel-rooms-all-levels")}
    </label>
    <select data-rooms-phase aria-label={t("panel-rooms-phase")} bind:value={phase}>
      <option value="existing">{t("panel-rooms-phase-existing")}</option>
      <option value="projected">{t("panel-rooms-phase-projected")}</option>
    </select>
  </div>
  {#each general as w (w.code + (w.rule_id ?? ""))}
    <p class="warning" data-rooms-warning={w.code}>{warningText(t, w)}</p>
  {/each}
  {#if tab === "rooms"}
    <RoomsList
      groups={rows}
      {usages}
      {checked}
      unverified={unverified(report)}
      lang={app.lang}
      {t}
      onSelect={select}
      onToggle={toggle}
      onUpdate={update}
    />
  {:else}
    <LotsList report={lots} {kinds} {checked} lang={app.lang} {t} onCreate={newLot} />
  {/if}
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
</section>

<style>
  .bar button[aria-selected="true"] { background: var(--surface-pressed); border-color: var(--accent); }
  .bar, .filters { display: flex; gap: 6px; align-items: center; padding: 4px 6px; }
  .filters label { display: inline-flex; gap: 4px; align-items: center; font-size: 0.75rem; }
  .warning { color: var(--warn); font-size: 0.75rem; margin: 2px 10px; }
</style>
