<script>
  // Panneau Remarques (S14.17/REQ-06) : remarques du projet, reçues d'une page de revue ou d'un
  // autre logiciel. Un clic montre l'endroit : `issue.open` sélectionne les objets, place la vue 3D
  // et marque le point visé, puis le plan se cadre dessus.
  import { onDestroy } from "svelte";
  import { api, exporter } from "../../../../desktop/ui/src/lib/api.js";
  import WrittenFile from "../../export/WrittenFile.svelte";
  import { PLAN_VIEW } from "../../rooms/rooms.js";

  let { state: app, t, run } = $props();

  /** Format du dialogue Exporter qui écrit la page de revue. */
  const REVIEW = "review";
  /** Période de lecture de l'avancement, en millisecondes. */
  const POLL_MS = 150;

  let issues = $state([]);
  let error = $state(null);
  let share = $state(null);
  let current = $state(null);
  let timer = null;
  let gone = false;

  let doc = $derived(app?.status?.doc ?? null);
  let stamp = $derived(`${doc}|${app?.status?.history_len ?? 0}|${app?.status?.history_applied ?? 0}`);
  let running = $derived(share?.state === "running");

  // Rien ne passe d'un projet à l'autre.
  $effect(() => {
    doc;
    clearTimeout(timer);
    issues = [];
    error = null;
    share = null;
    current = null;
  });

  // Une réponse arrivée après une demande plus récente est ignorée.
  let reads = 0;
  async function load(asked) {
    const turn = ++reads;
    if (!asked) return;
    try {
      const found = (await api.call("issue.list", { doc: asked }))?.issues ?? [];
      if (turn === reads) issues = found;
    } catch (e) {
      if (turn === reads) error = e?.message ?? String(e);
    }
  }
  $effect(() => {
    stamp;
    load(doc);
  });

  const when = (date) => {
    const d = new Date(date);
    return Number.isNaN(d.getTime()) ? date : d.toLocaleDateString(app?.lang ?? "fr", { dateStyle: "medium" });
  };

  function goTo(i) {
    current = i.issue_id;
    return run(
      (async () => {
        if (i.level_id && (app.levels?.roof?.shown || i.level_id !== app.status.level_id)) await api.setLevel(i.level_id);
        await api.call("issue.open", { issue_id: i.issue_id });
        if (i.object_ids.length) await api.call("view.fit", { view_id: PLAN_VIEW, object_ids: i.object_ids });
        else if (i.point) await api.call("view.fit", { view_id: PLAN_VIEW, point: i.point });
      })(),
    );
  }

  /** Attend l'état `asked` du partage du projet affiché, puis le suit jusqu'à sa fin. */
  async function follow(asked) {
    const target = doc;
    clearTimeout(timer);
    let s = null;
    let failure = null;
    try {
      s = await asked;
    } catch (e) {
      failure = e?.message ?? String(e);
    }
    if (gone || doc !== target) return;
    clearTimeout(timer);
    share = s;
    if (s?.state === "failed") failure = s.error?.message ?? s.error?.code ?? "";
    if (failure !== null) error = failure;
    if (s?.state === "running") timer = setTimeout(() => follow(exporter.status()), POLL_MS);
  }
  function start() {
    error = null;
    share = null;
    return follow(exporter.start({ format: REVIEW, options: {} }));
  }
  const cancel = () => follow(exporter.cancel().then(() => exporter.status()));
  onDestroy(() => {
    gone = true;
    clearTimeout(timer);
  });
</script>

<section class="issues" aria-label={t("panel-issues-name")} data-issues-panel>
  <div class="actions">
    <button type="button" data-issue-share disabled={!doc || running} onclick={start}>{t("export-format-review")}</button>
    <button type="button" data-issue-import disabled={!doc} onclick={() => run(api.action("open"))}>{t("issue-panel-import")}</button>
  </div>
  {#if error}<p class="error" role="alert" data-issue-error>{error}</p>{/if}
  {#if running}
    <p class="share" role="status" data-issue-share-state="running">
      <progress max="100" value={share.percent ?? 0} aria-label={t("export-format-review")}></progress>
      {#if share.cancellable}<button type="button" data-issue-share-cancel onclick={cancel}>{t("export-dialog-cancel")}</button>{/if}
    </p>
  {:else if share?.state === "done"}
    <div class="share" data-issue-share-state="done"><WrittenFile path={share.path ?? ""} {t} /></div>
  {/if}
  {#each app?.status?.issue_notes ?? [] as note (note)}<p class="note" role="status" data-issue-note>{note}</p>{/each}
  {#if !issues.length}<p class="empty">{t("issue-panel-empty")}</p>{/if}
  <ul class="list">
    {#each issues as i (i.issue_id)}
      <li data-issue-row={i.issue_id}>
        <button
          type="button"
          class="go"
          data-issue-go={i.issue_id}
          aria-pressed={current === i.issue_id}
          title={t("issue-panel-see", { title: i.title })}
          onclick={() => goTo(i)}
        >
          <span class="text">{i.text ?? i.title}</span>
          <span class="meta">{i.author} · {when(i.created_at)}</span>
          {#if i.missing_guids.length && !i.object_ids.length}<span class="meta" data-issue-missing>{t("issue-panel-missing")}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
</section>

<style>
  .issues { display: flex; flex-direction: column; gap: 4px; padding: 4px 8px 8px; }
  .actions { display: flex; gap: 4px; flex-wrap: wrap; }
  .list { list-style: none; margin: 0; padding: 0; }
  .go { width: 100%; display: flex; flex-direction: column; align-items: flex-start; gap: 2px; text-align: left; border: none; background: none; padding: 4px; }
  .go[aria-pressed="true"] { background: var(--surface-pressed); }
  .text { white-space: pre-wrap; overflow-wrap: anywhere; }
  .meta { color: var(--muted); font-size: 0.923rem; }
  .error { color: var(--warn); margin: 2px 0; }
  .share { display: flex; gap: 6px; align-items: center; margin: 2px 0; }
  .note { margin: 2px 0; }
  .empty { color: var(--muted); margin: 2px 0; }
</style>
