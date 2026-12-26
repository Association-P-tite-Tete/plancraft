<script>
  // Panneau Tableau (S24.8) : tableaux du projet, différentiels et circuits, avec le nombre
  // d'appareils de chaque circuit (REQ-08). Il n'appelle que les commandes `elec.*` par l'appel
  // générique (INV-1) : création d'un circuit (REQ-09), affectation de la sélection par
  // glisser-déposer ou bouton (REQ-10), retrait d'un appareil (REQ-11), schéma unifilaire
  // (REQ-12). Le survol d'un circuit surligne ses appareils dans la vue (REQ-13). Sans tableau,
  // le panneau propose l'outil Tableau (REQ-14).
  import { onMount } from "svelte";
  import { api } from "../../../../desktop/ui/src/lib/api.js";
  import { USAGES, tree, selectedDevices, kindKey } from "./elec.js";
  import Autoplace from "./Autoplace.svelte";
  import Diagram from "./Diagram.svelte";

  let { state: app, t, run } = $props();

  let panels = $state([]);
  let circuits = $state([]);
  let devices = $state([]);
  let open = $state({});
  let diagram = $state(null);
  let notice = $state(null);
  let error = $state(null);
  let loaded = $state(false);

  let kindOf = $derived(Object.fromEntries(devices.map((d) => [d.device_id, d.kind])));

  async function load() {
    if (!app?.status?.project) return;
    try {
      const [p, c, d] = await Promise.all([
        api.call("elec.panel.list"),
        api.call("elec.circuit.list"),
        api.call("elec.list"),
      ]);
      panels = p?.panels ?? [];
      circuits = c?.circuits ?? [];
      devices = d?.devices ?? [];
    } catch (e) {
      error = e?.message ?? String(e);
    }
    loaded = true;
  }

  onMount(() => {
    load();
    let stop;
    api.onRefresh(load).then((u) => (stop = u));
    return () => stop?.();
  });

  async function act(command, args, after) {
    error = null;
    notice = null;
    try {
      const out = await api.call(command, args);
      after?.(out);
    } catch (e) {
      error = e?.message ?? String(e);
    }
    await load();
  }

  function create(panelId, usage) {
    if (!usage) return;
    // Section et calibre proposés par le référentiel : rien d'imposé ici (INV-7).
    act("elec.circuit.create", { panel_id: panelId, usage });
  }

  async function assign(circuitId) {
    let selection;
    try {
      selection = await api.call("selection.get");
    } catch (e) {
      error = e?.message ?? String(e);
      return;
    }
    const ids = selectedDevices(selection, devices);
    if (!ids.length) {
      notice = t("panel-elec-no-selection");
      return;
    }
    act("elec.circuit.assign", { circuit_id: circuitId, device_ids: ids }, (out) => {
      const moved = out?.moved_from?.length ?? 0;
      if (moved) notice = t("panel-elec-moved", { count: moved });
    });
  }

  function unassign(deviceId) {
    act("elec.circuit.unassign", { device_ids: [deviceId] });
  }

  async function showDiagram(panelId) {
    error = null;
    try {
      const out = await api.call("elec.panel.diagram", { panel_id: panelId });
      diagram = { panelId, ...out };
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }

  function hover(ids) {
    api.hoverIds(ids);
  }
</script>

<section class="elec" aria-label={t("panel-elec-name")}>
  <h2>{t("panel-elec-name")}</h2>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if notice}<p class="notice" role="status">{notice}</p>{/if}
  <Autoplace {app} {t} />
  {#if loaded && !panels.length}
    <p class="empty">{t("panel-elec-empty")}</p>
    <button type="button" data-elec-place-panel onclick={() => run(api.setTool("panel"))}>
      {t("panel-elec-place-panel")}
    </button>
  {/if}
  {#each panels as p (p.id)}
    <div class="board" data-elec-panel={p.id}>
      <div class="head">
        <strong>{p.name}</strong>
        <button type="button" data-elec-diagram={p.id} onclick={() => showDiagram(p.id)}>
          {t("panel-elec-diagram")}
        </button>
      </div>
      {#each tree(p, circuits) as g (g.rcd?.id ?? "none")}
        <div class="rcd" data-elec-rcd={g.rcd?.id ?? ""}>
          <span class="rcd-name">
            {g.rcd
              ? `${t("elec-panel-equipment-rcd")}${g.rcd.sensitivity_ma ? ` ${g.rcd.sensitivity_ma} mA` : ""}`
              : t("panel-elec-no-rcd")}
          </span>
          <ul>
            {#each g.circuits as c (c.circuit_id)}
              <li
                data-elec-circuit={c.circuit_id}
                class:overloaded={c.overloaded}
                ondragover={(e) => e.preventDefault()}
                ondrop={(e) => {
                  e.preventDefault();
                  assign(c.circuit_id);
                }}
                onmouseenter={() => hover(c.devices)}
                onmouseleave={() => hover([])}
              >
                <button
                  type="button"
                  class="row"
                  aria-expanded={!!open[c.circuit_id]}
                  onclick={() => (open[c.circuit_id] = !open[c.circuit_id])}
                >
                  <span class="num">C{c.number}</span>
                  <span class="usage">{c.label ?? t(`elec-circuit-usage-${c.usage}`)}</span>
                  <span class="spec">{c.section_mm2} mm² · {c.breaker_a} A</span>
                  <span class="count" data-elec-count>{t("panel-elec-devices", { count: c.devices.length })}</span>
                </button>
                <button type="button" class="assign" data-elec-assign={c.circuit_id} onclick={() => assign(c.circuit_id)}>
                  {t("panel-elec-assign")}
                </button>
                {#if open[c.circuit_id]}
                  <ul class="devices">
                    {#each c.devices as id (id)}
                      <li>
                        <span>{t(kindKey(kindOf[id] ?? ""))}</span>
                        <button
                          type="button"
                          data-elec-unassign={id}
                          aria-label={t("panel-elec-unassign")}
                          onclick={() => unassign(id)}
                        >×</button>
                      </li>
                    {/each}
                  </ul>
                {/if}
              </li>
            {/each}
          </ul>
        </div>
      {/each}
      <label class="new">
        {t("panel-elec-new-circuit")}
        <select data-elec-new-usage={p.id} onchange={(e) => { create(p.id, e.currentTarget.value); e.currentTarget.value = ""; }}>
          <option value="">—</option>
          {#each USAGES as u (u)}
            <option value={u}>{t(`elec-circuit-usage-${u}`)}</option>
          {/each}
        </select>
      </label>
    </div>
  {/each}
  {#if diagram}
    <div class="diagram" data-elec-diagram-view={diagram.panelId}>
      <div class="head">
        <strong>{t("panel-elec-diagram")}</strong>
        <button type="button" data-elec-diagram-close onclick={() => (diagram = null)}>{t("panel-close")}</button>
      </div>
      <Diagram diagram={diagram.diagram} title={t("panel-elec-diagram")} />
    </div>
  {/if}
</section>

<style>
  .elec { padding: 6px 10px; display: flex; flex-direction: column; gap: 6px; }
  h2 { font-family: var(--font-title); font-size: 0.923rem; text-transform: uppercase; letter-spacing: 0.04em; margin: 0; }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
  .rcd-name { font-size: 0.846rem; color: var(--muted); }
  ul { list-style: none; margin: 2px 0; padding: 0; }
  li[data-elec-circuit] { border-left: 3px solid var(--trade-electricity, var(--accent)); margin: 2px 0; padding-left: 4px; }
  li.overloaded { border-left-color: var(--warn); }
  .row { display: flex; gap: 6px; width: 100%; border: none; background: none; text-align: left; font-size: 0.923rem; }
  .num { font-weight: 600; }
  .spec, .count { color: var(--muted); }
  .assign { font-size: 0.846rem; }
  .devices li { display: flex; justify-content: space-between; font-size: 0.846rem; }
  .devices button { min-width: 24px; min-height: 24px; }
  .error { color: var(--warn); }
  .notice, .empty { color: var(--muted); }
  .new { display: flex; gap: 6px; font-size: 0.923rem; align-items: center; }
</style>
