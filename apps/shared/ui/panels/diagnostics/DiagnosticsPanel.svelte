<script>
  // Panneau Diagnostics (S21.1) : diagnostics du projet avec pastille de statut et fin de
  // validité, alertes d'expiration, ajout (type, date, usage, rapport) et retrait. Tout passe par
  // le registre (`diagnostic.*`).
  import { onMount } from "svelte";
  import { api } from "../../../../desktop/ui/src/lib/api.js";
  import { TYPES, TYPE_KEYS, USAGE_KEYS, statusKey, isAlert, validDate } from "./diagnostics.js";

  let { state: app, t, run } = $props();

  let list = $state({ diagnostics: [], alerts: [] });
  let type = $state("dpe");
  let date = $state("");
  let usage = $state("sale");
  let file = $state("");

  let stamp = $derived(`${app?.status?.history_len ?? 0}/${app?.status?.history_applied ?? 0}/${app?.status?.project ?? ""}`);

  async function load() {
    if (!app?.status?.project) {
      list = { diagnostics: [], alerts: [] };
      return;
    }
    try {
      list = await api.call("diagnostic.list", {});
    } catch {
      list = { diagnostics: [], alerts: [] };
    }
  }

  onMount(load);
  $effect(() => {
    stamp;
    load();
  });

  const call = (command, args) => run(api.call(command, args));
  async function add() {
    const args = { type, date, usage };
    if (file.trim()) args.file_path = file.trim();
    await call("diagnostic.add", args);
    date = "";
    file = "";
  }
  const remove = (d) => call("diagnostic.delete", { diagnostic_id: d.id });
</script>

<section class="diagnostics" aria-label={t("panel-diagnostics-name")} data-diagnostics-panel>
  <h2>{t("panel-diagnostics-name")}</h2>
  {#if list.alerts?.length}
    <p class="alert" role="alert" data-diagnostic-alerts>{t("panel-diagnostics-alerts", { count: list.alerts.length })}</p>
  {/if}
  {#if !list.diagnostics?.length}
    <p class="empty">{t("panel-diagnostics-empty")}</p>
  {/if}
  <ul class="list">
    {#each list.diagnostics ?? [] as d (d.id)}
      <li data-diagnostic-row={d.id} class:warn={isAlert(d.status)}>
        <span class="badge" data-status={d.status}>{t(statusKey(d.status))}</span>
        <span class="name">{t(TYPE_KEYS[d.type] ?? d.type)}</span>
        <span class="meta">
          {d.date} · {t(USAGE_KEYS[d.usage] ?? d.usage)}
          {#if d.valid_until}
            · {t("panel-diagnostics-until", { date: d.valid_until })}
          {:else if d.status === "valid"}
            · {t("panel-diagnostics-unlimited")}
          {/if}
          {#if d.file}
            · <span data-diagnostic-file title={d.file}>{t("panel-diagnostics-file")}</span>
          {/if}
        </span>
        <button type="button" data-diagnostic-delete={d.id} aria-label={t("panel-diagnostics-delete")} onclick={() => remove(d)}>×</button>
      </li>
    {/each}
  </ul>

  <h3>{t("panel-diagnostics-add")}</h3>
  <div class="form">
    <select data-diagnostic-type bind:value={type} aria-label={t("panel-diagnostics-type")}>
      {#each TYPES as ty}
        <option value={ty}>{t(TYPE_KEYS[ty])}</option>
      {/each}
    </select>
    <input data-diagnostic-date type="date" bind:value={date} aria-label={t("panel-diagnostics-date")} />
    <select data-diagnostic-usage bind:value={usage} aria-label={t("panel-diagnostics-usage")}>
      <option value="sale">{t(USAGE_KEYS.sale)}</option>
      <option value="rental">{t(USAGE_KEYS.rental)}</option>
    </select>
    <input data-diagnostic-path bind:value={file} placeholder={t("panel-diagnostics-path")} />
    <button type="button" data-diagnostic-add disabled={!app?.status?.project || !validDate(date)} onclick={add}>{t("panel-diagnostics-add")}</button>
  </div>
</section>

<style>
  .diagnostics { display: flex; flex-direction: column; gap: 4px; padding: 0 8px 8px; overflow: auto; }
  .list { list-style: none; margin: 0; padding: 0; }
  .list li { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .badge { font-size: 0.846rem; padding: 0 6px; border-radius: var(--radius-badge); background: var(--surface-pressed); }
  .badge[data-status="expired"] { background: var(--warn); color: var(--surface-panel); }
  .badge[data-status="expiring_soon"] { background: var(--warn); color: var(--surface-panel); }
  .meta { color: var(--muted); font-size: 0.923rem; flex-basis: 100%; }
  .alert { color: var(--warn); margin: 2px 0; }
  .empty { color: var(--muted); margin: 2px 0; }
  h3 { font-size: 0.923rem; color: var(--muted); margin: 8px 0 2px; }
  .form { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
  .form input, .form select { font: inherit; width: 100%; }
</style>
