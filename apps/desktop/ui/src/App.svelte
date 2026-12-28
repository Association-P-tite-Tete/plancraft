<script>
  // Panneau affiché dans cette webview : barre d'outils, panneau latéral ou barre d'état.
  import { onMount } from "svelte";
  import { api, exporter } from "./lib/api.js";
  import { translator } from "./lib/i18n.js";
  import Toolbar from "./Toolbar.svelte";
  import ViewTabs from "../../../shared/ui/views/ViewTabs.svelte";
  import TradeFilter from "../../../shared/ui/views/TradeFilter.svelte";
  import View3dTools from "../../../shared/ui/views/View3dTools.svelte";
  import SunBar from "../../../shared/ui/views/SunBar.svelte";
  import { open as openPanel } from "../../../shared/ui/panels/layout.js";
  import Rail from "../../../shared/ui/rail/Rail.svelte";
  import CommandBar from "../../../shared/ui/commandbar/CommandBar.svelte";
  import ProposalBand from "../../../shared/ui/proposal/ProposalBand.svelte";
  import ModelForm from "../../../shared/ui/library/ModelForm.svelte";
  import VariantCompare from "../../../shared/ui/variant/VariantCompare.svelte";
  import ViewKeys from "../../../shared/ui/a11y/ViewKeys.svelte";
  import About from "../../../shared/ui/about/About.svelte";
  import ExportDialog from "../../../shared/ui/export/ExportDialog.svelte";
  import PrintDialog from "../../../shared/ui/export/PrintDialog.svelte";
  import Side from "./Side.svelte";
  import StatusBar from "./StatusBar.svelte";
  import Preferences from "../../../shared/ui/prefs/Preferences.svelte";
  import Home from "../../../shared/ui/home/Home.svelte";
  import "./app.css";

  /** `viewKeys` : la vue de dessin est hors de la page (bureau), un relais prend son focus.
   *  `inlineField` : le champ de texte en place s'ouvre dans la barre de commande ; le navigateur
   *  le pose sur la vue. `only` : seul panneau montré par `side`, `dictate` : la demande ouverte
   *  est dictée (téléphone, S14.18). */
  let { panel = "side", viewKeys = false, inlineField = true, keys = undefined, only = null, dictate = false } = $props();
  let state = $state(null);
  let error = $state(null);
  let root = $state(null);
  let t = $derived(translator(state?.strings));

  // Thème (S14.7/REQ-06) : appliqué à la racine sans recharger, variables de design/tokens.json.
  $effect(() => {
    const theme = state?.status?.theme;
    if (theme) document.documentElement.dataset.theme = theme;
  });

  // Fenêtre Préférences (S25.2) : formulaire relu à chaque changement.
  let prefs = $state(null);
  // Écran d'accueil (S25.1) : relu à chaque changement, montré seulement sans projet ouvert.
  let home = $state(null);

  async function refresh() {
    try {
      state = await api.state();
      if (panel === "prefs") prefs = await api.prefs();
      if (panel === "home") home = state?.status?.project ? null : await api.home();
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }

  onMount(() => {
    refresh();
    let stop;
    api.onRefresh(refresh).then((u) => (stop = u));
    return () => stop?.();
  });

  // Bandeau de proposition (S14.13) : les erreurs s'affichent dans le bandeau.
  let dictating = $state(false);
  $effect(() => {
    dictating = dictate;
  });
  const then = (f) => async (...args) => {
    try {
      await f(...args);
    } finally {
      await refresh();
    }
  };

  async function run(promise) {
    try {
      error = null;
      await promise;
    } catch (e) {
      error = e?.message ?? String(e);
    }
    await refresh();
  }
  /** Ouvre le panneau `id` à droite (outils de la vue 3D, S24.24). */
  const showPanel = (id) => run(api.call("ui.layout.set", openPanel(state.layout, id, "right")));
  // Vue 3D affichée, seule ou à côté du plan (S24.24).
  let view3d = $derived(state?.views?.view3d ?? null);
  let planShown = $derived(
    !view3d ||
      [state.views.active?.left, state.views.split ? state.views.active?.right : null].some(
        (id) => state.views.tabs.find((x) => x.tab_id === id)?.kind === "plan",
      ),
  );

  // Bandes (barres d'outils, de commande, d'état, onglets) : la molette les fait défiler en
  // largeur quand leur contenu dépasse (S14.14/REQ-06).
  const BAND = ".panel.toolbar, .panel.status, .commandbar .flow, .commandbar, .views";
  function wheel(e) {
    const band = e.target.closest?.(BAND);
    if (!band || e.deltaX || e.ctrlKey || band.scrollWidth <= band.clientWidth) return;
    band.scrollLeft += e.deltaY;
  }
</script>

<svelte:window onkeydown={(e) => panel === "about" && e.key === "Escape" && exporter.close()} />

{#if state}
  <div class="panel {panel}" onwheel={wheel} bind:this={root} data-panel={panel} lang={state.lang}>
    {#if panel === "export"}
      <ExportDialog {exporter} {t} />
    {:else if panel === "print"}
      <PrintDialog {exporter} {t} />
    {:else if panel === "about"}
      <About {t} />
    {:else if panel === "toolbar"}
      <Toolbar {state} {t} {run} />
    {:else if panel === "views"}
      <ViewTabs
        views={state.views}
        disabled={!state.status.project}
        {t}
        call={(command, args) => run(api.call(command, args))}
        fit={() => run(api.action("fit"))}
      />
      <div class="viewtools" class:both={view3d && planShown}>
        {#if planShown && !state.levels?.roof?.shown}
          <TradeFilter
            views={state.views}
            disabled={!state.status.project}
            {t}
            call={(command, args) => run(api.call(command, args))}
          />
        {/if}
        {#if view3d}
          <!-- Autre document : réglage ouvert et curseurs repartent à zéro. -->
          {#key state.status.doc}
            <View3dTools
              view={view3d}
              levels={state.levels?.levels ?? []}
              idle={state.views.plan_only}
              {t}
              call={(command, args) => run(api.call(command, args))}
              materials={() => showPanel("materials")}
              image={() => run(api.action("export_3d"))}
              walked={() => root?.querySelector("[data-view-keys]")?.focus()}
            />
          {/key}
        {/if}
      </div>
      {#if viewKeys && state.status.project}
        <ViewKeys
          {t}
          onkey={(key) => run(api.key(key))}
          hint={view3d?.mode === "walk" ? t("views-3d-walk-hint") : null}
          tab={state.status.command_bar?.hint === "dimension-hint-tab"}
        />
      {/if}
    {:else if panel === "rail"}
      <Rail
        trades={state.status.palette ?? []}
        active={state.status.tool}
        roof={state.levels?.roof?.shown ?? false}
        disabled={!state.status.project}
        {t}
        pick={(id) => run(api.setTool(id))}
      />
    {:else if panel === "commandbar" || panel === "proposal"}
      {#key state.status.doc}
        <SunBar
          doc={state.status.doc}
          view={view3d}
          idle={state.views?.plan_only}
          {t}
          call={(command, args) => run(api.call(command, args))}
          locate={() => showPanel("site")}
        />
      {/key}
      {#key state.proposal?.model?.path}
        <ModelForm form={state.proposal?.model} {t} send={then(api.importModel)} />
      {/key}
      <ProposalBand
        band={state.proposal}
        {dictating}
        {t}
        ask={then(api.ask)}
        close={() => run(api.openAsk(false))}
        apply={then(api.applyProposal)}
        discard={then(api.discardProposal)}
        revise={then(api.reviseProposal)}
        connect={() => showPanel("assistant")}
      />
      {#if panel === "commandbar"}
      <!-- Autre document : recherche et saisie repartent à zéro. -->
      {#key state.status.doc}
      <CommandBar
        bar={state.status.command_bar}
        tool={state.status.tool}
        selectable={!state.status.tools || state.status.tools.includes("select")}
        trades={state.status.palette ?? []}
        disabled={!state.status.project}
        {t}
        pick={(id) => run(api.setTool(id))}
        setParam={async (name, value) => {
          await api.setToolParam(name, value);
          await refresh();
        }}
        applyTool={async () => {
          await api.applyTool();
          await refresh();
        }}
        redoTool={async () => {
          await api.key("Escape");
          await refresh();
        }}
        toggleAngles={async () => {
          await api.key("F10");
          await refresh();
        }}
        inlineText={inlineField ? state.status.inline_text : null}
        submitText={async (text) => {
          try {
            await api.annotationText(text);
          } finally {
            await refresh();
          }
        }}
        cancelText={async () => {
          await api.cancelText();
          await refresh();
        }}
        typeLength={async (text) => {
          await api.typeLength(text);
          await refresh();
        }}
        openAsk={(dictate) => {
          dictating = dictate;
          // Rien de connecté : le panneau où choisir son IA s'ouvre avec le champ (S14.25).
          const { available, assistant } = state.proposal ?? {};
          const opened = run(api.openAsk(true));
          return available && !assistant?.configured ? opened.then(() => showPanel("assistant")) : opened;
        }}
      />
      {/key}
      {/if}
    {:else if panel === "compare"}
      <VariantCompare
        variants={state.variants?.variants ?? []}
        lang={state.lang}
        {t}
        compare={(ids) => api.compareVariants(ids, 480, 360)}
        show={(id) => run(api.switchVariant(id))}
      />
    {:else if panel === "status"}
      <StatusBar {state} {t} {run} />
    {:else if panel === "home"}
      {#if home && !state.status.project}
        <Home
          {home}
          {t}
          lang={state.lang}
          onOpenRecent={(path) => run(api.openRecent(path))}
          onOpenFile={() => run(api.action("open"))}
          onForget={(path) => run(api.forgetRecent(path))}
          onCreate={(answers) => run(api.createProject(answers))}
        />
      {/if}
    {:else if panel === "prefs"}
      <Preferences
        form={prefs}
        {t}
        onSet={(key, value) => run(api.setPref(key, value))}
        onReset={(keys) => run(api.resetPrefs(keys))}
        keymap={{
          note: keys?.note,
          get: async () => {
            const { actions } = await api.call("keymap.get");
            return { actions: actions.filter((a) => !keys?.hidden.has(a.id.replace(/^menu:/, ""))) };
          },
          set: (action, shortcut) => api.call("keymap.set", { action, shortcut }),
          reset: (actions) => api.call("keymap.reset", { actions }),
          cheatsheet: () => run(api.action("cheatsheet")),
        }}
        lang={state.lang}
        kept={keys?.browser ? null : {
          list: async () => (await api.call("archive.kept")).items,
          open: (item) => api.openKept(item.project_id, item.archive_id),
          remove: ({ project_id, archive_id }) => api.call("archive.delete", { project_id, archive_id }),
        }}
      />
    {:else}
      <Side {state} {t} {run} {only} />
    {/if}
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}
  </div>
{/if}
