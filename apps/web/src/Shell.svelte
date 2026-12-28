<script>
  // Page de l'application navigateur (S14.2) : barre de fichiers, panneaux du bureau (barre
  // d'outils, rail des métiers, panneau latéral, barre d'état) autour de la vue plan dessinée
  // dans un canevas.
  import { onMount, tick } from "svelte";
  import ContextMenu from "../../shared/ui/context/ContextMenu.svelte";
  import App from "../../desktop/ui/src/App.svelte";
  import { modal } from "../../shared/ui/a11y/modal.js";
  import About from "../../shared/ui/about/About.svelte";
  import ExportDialog from "../../shared/ui/export/ExportDialog.svelte";
  import PrintDialog from "../../shared/ui/export/PrintDialog.svelte";
  import { exporter } from "../../desktop/ui/src/lib/api.js";
  import { translator } from "../../desktop/ui/src/lib/i18n.js";
  import InlineText from "../../shared/ui/annotate/InlineText.svelte";
  import { focusedPanel } from "../../shared/ui/help/help.js";
  import { isCombo, keptByControl, nextRegion, shortcutOf, viewKey } from "../../shared/ui/a11y/keys.js";
  import { DESKTOP_ONLY, pageAction } from "./shortcuts.js";
  import { HOLD_MS, contact, drawFan } from "./touch.js";
  import PhoneBar from "../../shared/ui/layout/phone/PhoneBar.svelte";
  import PhoneHead from "../../shared/ui/layout/phone/PhoneHead.svelte";
  import PhoneTools from "../../shared/ui/layout/phone/PhoneTools.svelte";
  import Survey from "../../shared/ui/survey/Survey.svelte";
  import { SINGLE, layoutOf, surveyTools } from "../../shared/ui/layout/phone/phone.js";

  let { backend, strings, lang, gpu, files, keep = undefined, rescue = null, projects = [], onopenstored, onremovestored, ondropfiles, leave, dialog = null, status = null, proposal = null } = $props();
  /** Champ de texte en place (S24.10) : posé au point cliqué de la vue. */
  let inline = $derived(status?.inline_text);
  let t = $derived(translator(strings));

  let page = $state();
  let host = $state();
  let canvas = $state();
  let overlay = $state();
  let showStored = $state(false);
  let error = $state(null);
  /** Dépôt en cours (S25.9) : texte de la zone surlignée, `null` hors survol. */
  let dropping = $state(null);
  /** Erreurs du dernier dépôt, une par fichier. */
  let dropErrors = $state([]);
  let dragDepth = 0;

  /** Pas de la molette (comme le bureau) et tolérance d'un clic, en pixels. */
  const WHEEL_STEP = 1.15;
  const CLICK_SLOP = 4;

  const dpr = () => window.devicePixelRatio || 1;
  const at = (e) => [e.offsetX * dpr(), e.offsetY * dpr()];

  async function act(name, args) {
    try {
      // Un simple survol n'efface pas le message d'un clic refusé (S24.10/REQ-08).
      if (args?.kind !== "move") error = null;
      await backend.call(name, args);
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }

  // Le cœur décide de l'appui, du mouvement et du relâchement (S24.17) : clic, rectangle de
  // sélection ou poignée. Clic droit sans glisser : menu contextuel de la sélection.
  let panFrom = null;
  let rightDown = null;
  /** Menu contextuel ouvert : `{ entries, x, y }`. */
  let menu = $state(null);

  // Stylet et doigts (S14.15) : le cœur arbitre, la page passe les contacts et l'appui long.
  /** Forme d'écran donnée par le cœur : `desktop`, `tablet` ou `phone`. */
  let form = $state("desktop");
  /** Contacts posés sur la vue, par identifiant : départ et attente d'appui long de chacun. */
  const contacts = new Map();
  // Téléphone (S14.18) : tout en bas, un volet à la fois au-dessus de la barre de navigation. Une
  // fenêtre trop étroite pour trois colonnes prend la même disposition.
  let width = $state(window.innerWidth);
  let layout = $derived(layoutOf(form, width));
  let phone = $derived(layout === "phone");
  /** Volet ouvert : `tools`, `survey`, `sheets`, `journal`, `panels` ou `menu`. */
  let sheet = $state(null);
  let tall = $state(false);
  let dictate = $state(false);
  // Relevé guidé en cours (S14.19) : le volet se déplie pour montrer son croquis.
  let surveying = $state(false);
  $effect(() => {
    if (surveying && sheet === "survey") tall = true;
  });
  const command = (name, args) => backend.call("ui_call", { command: name, args });
  async function surveyed({ wall_ids }) {
    openSheet(null);
    await act("ui_call", { command: "view.fit", args: { view_id: "plan", object_ids: wall_ids } });
  }
  /** Place prise par le clavier virtuel, en pixels : les commandes remontent au-dessus. */
  let keyboard = $state(0);
  $effect(() => {
    // Sans projet, seul le menu a de quoi montrer : ouvrir un projet du navigateur.
    if (!phone || (!status?.project && sheet !== "menu")) sheet = null;
  });
  // Relevés gardés en secours (S14.19), proposés à l'accueil : page rechargée, téléphone éteint.
  let rescued = $state([]);
  // Page rechargée : le navigateur ne rend pas tout de suite le verrou de la page d'avant, et sa copie
  // passe pour celle d'un autre onglet. La liste est donc relue pendant quelques secondes.
  const LOCK_MS = 500;
  // Une seule relecture à la fois : la dernière demandée remplace les autres.
  let look = 0;
  let nextLook = null;
  function lookForRescues(more = 10) {
    const mine = ++look;
    clearTimeout(nextLook);
    rescue?.list().then((list) => {
      if (mine !== look) return;
      rescued = list;
      if (list.held && more && !status?.project) nextLook = setTimeout(() => lookForRescues(more - 1), LOCK_MS);
    }).catch(() => {});
  }
  $effect(() => {
    if (!status?.project) lookForRescues();
  });
  const when = (ms) => new Intl.DateTimeFormat(lang, { dateStyle: "medium", timeStyle: "short" }).format(ms);
  const resumeLabel = (r) => t(r.survey ? "web-resume" : "web-resume-project");
  async function resume({ file, survey }) {
    error = null;
    try {
      if (await rescue.resume(file)) return openSheet(phone && survey ? "survey" : null);
      error = t("web-resume-gone");
      lookForRescues();
    } catch (e) {
      error = e?.message ?? String(e);
      lookForRescues();
    }
  }
  async function forget({ file, name }) {
    if (!confirm(t("web-resume-confirm", { name }))) return;
    error = null;
    try {
      if (!(await rescue.discard(file))) error = t("web-resume-gone");
    } catch (e) {
      error = e?.message ?? String(e);
    }
    lookForRescues();
  }
  const shown = (file) => file.replace(/\.plancraft$/i, "");
  async function removeStored(name) {
    if (!confirm(t("web-stored-delete-confirm", { name: shown(name) }))) return;
    error = null;
    await onremovestored(name).catch((e) => (error = e?.message ?? String(e)));
  }
  /** Projet affiché, supprimé du navigateur dans un autre onglet. */
  export function storedGone(name) {
    error = t("web-stored-gone", { name: shown(name) });
  }
  // Proposition de l'assistant (S14.13) : un volet ouvert la cacherait.
  $effect(() => {
    if (proposal) sheet = null;
  });
  function openSheet(id) {
    sheet = id;
    tall = false;
  }
  async function pickTool(name) {
    openSheet(null);
    await act("ui_set_tool", { name });
  }
  async function ask(aloud) {
    dictate = aloud;
    await act("ui_open_ask", { open: true });
  }
  function touch(e, phase) {
    const id = e.pointerId;
    if (phase === "down") {
      closeHold(id);
      const down = { id, at: at(e), offset: [e.offsetX, e.offsetY], client: [e.clientX, e.clientY] };
      down.timer = setTimeout(() => hold(down), HOLD_MS);
      contacts.set(id, down);
    } else if (phase !== "move") {
      closeHold(id);
      contacts.delete(id);
    } else {
      const [x, y] = contacts.get(id).offset;
      if (Math.hypot(e.offsetX - x, e.offsetY - y) > CLICK_SLOP * 2) closeHold(id);
    }
    act("web_contact", contact(e, phase, at(e)));
  }
  function closeHold(id) {
    clearTimeout(contacts.get(id)?.timer);
  }
  /** Appui long : coins de l'éventail, sinon menu contextuel comme un clic droit. Le cœur dit si ce
      contact compte. */
  async function hold({ id, at: p, client }) {
    try {
      if (!(await backend.call("web_hold", { id, x: p[0], y: p[1] }))) openMenu(p, ...client);
    } catch (err) {
      error = err?.message ?? String(err);
    }
  }
  function cancel(e) {
    if (contacts.has(e.pointerId)) return touch(e, "cancel");
    panFrom = rightDown = null;
    if (e.pointerType !== "mouse") return;
    act("web_pointer", { kind: "cancel", x: 0, y: 0 });
  }

  function pointerdown(e) {
    canvas.focus();
    // Bouton du stylet : comme le clic droit de la souris. Sa gomme ne dessine pas.
    if (e.pointerType !== "mouse" && e.button === 0) {
      canvas.setPointerCapture?.(e.pointerId);
      return touch(e, "down");
    }
    const p = at(e);
    if (e.button === 0) act("web_pointer", { kind: "down", x: p[0], y: p[1] });
    else if (e.button === 1 || e.button === 2) {
      panFrom = p;
      rightDown = e.button === 2 ? [e.offsetX, e.offsetY] : null;
    }
    canvas.setPointerCapture?.(e.pointerId);
  }
  function pointermove(e) {
    // Un stylet survole aussi sans toucher : l'aperçu de l'outil le suit comme la souris.
    // Survol d'un contact encore suivi : sa fin s'est perdue.
    if (contacts.has(e.pointerId)) return touch(e, e.buttons === 0 ? "cancel" : "move");
    const p = at(e);
    if (panFrom) {
      act("web_pan", { dx: p[0] - panFrom[0], dy: p[1] - panFrom[1] });
      panFrom = p;
      return;
    }
    act("web_pointer", { kind: "move", x: p[0], y: p[1] });
  }
  function pointerup(e) {
    if (contacts.has(e.pointerId)) return touch(e, "up");
    const p = at(e);
    if (e.button === 0) act("web_pointer", { kind: "up", x: p[0], y: p[1], shift: e.shiftKey });
    if (e.button === 1 || e.button === 2) panFrom = null;
    if (e.button === 2 && rightDown && Math.hypot(e.offsetX - rightDown[0], e.offsetY - rightDown[1]) <= CLICK_SLOP) {
      openMenu(p, e.clientX, e.clientY);
    }
    rightDown = null;
  }

  async function openMenu(p, x, y) {
    try {
      const entries = await backend.call("web_context_menu", { x: p[0], y: p[1] });
      menu = entries.length ? { entries, x, y } : null;
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }

  function closeMenu() {
    menu = null;
    canvas.focus();
  }
  // Double-clic (S24.10/REQ-12) : texte visé ouvert en édition.
  function dblclick(e) {
    if (e.button !== 0) return;
    const p = at(e);
    act("web_double_click", { x: p[0], y: p[1] });
  }
  function closeText(name, args) {
    act(name, args);
    canvas.focus();
  }
  function wheel(e) {
    e.preventDefault();
    const steps = -e.deltaY / (e.deltaMode === 1 ? 1 : 40);
    if (steps === 0) return;
    const p = at(e);
    act("web_zoom", { factor: WHEEL_STEP ** steps, x: p[0], y: p[1] });
  }

  const typing = (el) => el && (el.tagName === "INPUT" || el.tagName === "SELECT" || el.tagName === "TEXTAREA");
  // Alt maintenu : accrochages suspendus (S24.18/REQ-07).
  function alt(e) {
    if (e.key === "Alt") act("web_snap_suspend", { on: e.type === "keydown" });
  }

  // Fenêtre Préférences (S25.2/REQ-13) : Ctrl+, (Cmd+, sur macOS), boîte modale dans la page.
  let prefsOpen = $state(false);

  /** Ouvrir ou enregistrer : un échec est dit, le projet affiché n'a pas changé. */
  async function file(name) {
    error = null;
    try {
      await files(name);
    } catch (e) {
      const detail = e?.message ?? String(e);
      error = name === "open" ? detail : t("web-error-save", { detail });
    }
  }

  function menuAction(name) {
    if (["new", "close"].includes(name) && !leave()) return;
    if (name === "prefs") prefsOpen = !prefsOpen;
    else if (name === "help") act("ui_help", { panel: focusedPanel(document.activeElement) });
    else if (["open", "save", "save_as"].includes(name)) file(name);
    else act("ui_action", { name });
  }

  function keydown(e) {
    if (e.key === "Alt") return alt(e);
    // F1 (S25.4/REQ-02) : panneau Aide sur l'aide de l'outil actif, sinon du panneau qui a le
    // focus, sinon le sommaire.
    if (e.key === "F1") {
      e.preventDefault();
      act("ui_help", { panel: focusedPanel(document.activeElement) });
      return;
    }
    const mod = e.ctrlKey || e.metaKey;
    const shortcut = shortcutOf(e);
    // Raccourcis des menus (S25.3), au clavier choisi par l'utilisateur : le dialogue de
    // PlanCraft, pas celui du navigateur.
    const action = pageAction(shortcut, status?.shortcuts);
    if (action) {
      e.preventDefault();
      menuAction(action);
      return;
    }
    if (e.key === "Escape" && dialog === "about") {
      backend.call("ui_close_dialog");
      return;
    }
    // Imprimer et Exporter ferment d'eux-mêmes, sauf pendant un export (`export/keyboard.js`).
    if (e.key === "Escape" && dialog) return;
    if (e.key === "Escape" && prefsOpen) {
      e.preventDefault();
      prefsOpen = false;
      return;
    }
    // Raccourci d'un outil avec Ctrl (Cmd) ou une touche de fonction.
    const combo = isCombo(shortcut) && status?.palette?.some((p) => p.tools.some((x) => x.shortcut === shortcut));
    if (combo && !typing(document.activeElement) && !document.querySelector('[aria-modal="true"]')) {
      e.preventDefault();
      act("web_key", { key: shortcut });
      return;
    }
    if (shortcut === "CmdOrCtrl+Y" && !combo) {
      e.preventDefault();
      menuAction("redo");
      return;
    }
    const edit = { c: "copy", v: "paste", d: "duplicate" }[e.key.toLowerCase()];
    // Un texte choisi dans un panneau garde la copie du navigateur.
    if (mod && edit && !typing(document.activeElement) && !String(window.getSelection() ?? "")) {
      e.preventDefault();
      act("ui_action", { name: `edit:${edit}` });
      return;
    }
    // F6 (S14.14/REQ-01) : zone suivante de la page, Maj+F6 la précédente.
    if (e.key === "F6") {
      e.preventDefault();
      nextRegion([...page.querySelectorAll("[data-region]")].filter((r) => r.getClientRects().length), document.activeElement, e.shiftKey)?.focus();
      return;
    }
    // Tab pendant la pose d'une cote linéaire : orientation (S24.10/REQ-06), pas le focus.
    if (e.key === "Tab") {
      if (mod || e.altKey || document.activeElement !== canvas || status?.command_bar?.hint !== "dimension-hint-tab") return;
      e.preventDefault();
      act("web_key", { key: "Tab" });
      return;
    }
    const focused = document.activeElement;
    if (typing(focused)) return;
    // Un bouton ou une liste au focus garde Entrée, Espace et les flèches.
    const inView = !focused || focused === document.body || focused === canvas;
    if (!inView && keptByControl(e, focused)) return;
    const key = viewKey(e);
    if (!key) return;
    // Boîte modale ouverte : une lettre ne choisit pas un outil derrière elle.
    if ([...key].length === 1 && document.querySelector('[aria-modal="true"]')) return;
    if (inView && keptByControl(e)) e.preventDefault();
    act("web_key", { key });
  }

  /** Types qu'un dépôt importe dans le projet ouvert (le reste s'ouvre comme un projet). */
  const IMPORT_TYPE = /^(image\/|application\/pdf|model\/)|dxf|dwg|obj/i;
  const hasFiles = (e) => [...(e.dataTransfer?.types ?? [])].includes("Files");
  function dragenter(e) {
    if (!hasFiles(e)) return;
    e.preventDefault();
    dragDepth += 1;
    const items = [...(e.dataTransfer.items ?? [])];
    const opened = backend.raw("web_document") !== null;
    const imports = opened && items.length > 0 && items.every((i) => IMPORT_TYPE.test(i.type));
    dropping = imports ? t("drop-import") : t("drop-open");
  }
  function dragover(e) {
    if (!hasFiles(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
  }
  function dragleave(e) {
    if (!hasFiles(e)) return;
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) dropping = null;
  }
  async function drop(e) {
    if (!hasFiles(e)) return;
    const taken = e.defaultPrevented;
    e.preventDefault();
    dragDepth = 0;
    dropping = null;
    // Photo déjà prise par un désordre du panneau (S24.19/REQ-08).
    if (taken) return;
    const results = await ondropfiles([...e.dataTransfer.files]);
    dropErrors = results
      .filter((r) => r.error)
      .map((r) => t("drop-error", { name: r.name, message: r.error }));
  }

  onMount(() => {
    const ro = new ResizeObserver(() => {
      const r = host.getBoundingClientRect();
      const w = Math.max(1, Math.round(r.width * dpr()));
      const h = Math.max(1, Math.round(r.height * dpr()));
      for (const c of [canvas, overlay]) {
        c.width = w;
        c.height = h;
      }
      act("web_resize", { width: w, height: h });
    });
    ro.observe(host);
    const coarse = window.matchMedia?.("(pointer: coarse)");
    const screen = async () => {
      width = window.innerWidth;
      form = await backend.call("web_screen", {
        // Petit côté de l'écran, pas hauteur de la fenêtre : un clavier à l'écran ne fait pas d'une
        // tablette un téléphone, et l'écran de l'iPhone garde ses mesures debout quand on le
        // couche. Largeur de la fenêtre : la moitié d'un écran partagé en est un.
        width,
        height: Math.min(window.screen.width, window.screen.height),
        coarse: Boolean(coarse?.matches),
        scale: dpr(),
      });
    };
    screen();
    const vv = window.visualViewport;
    const cover = () => {
      keyboard = vv ? Math.max(0, Math.round(window.innerHeight - vv.height * vv.scale - vv.offsetTop)) : 0;
      // Clavier ouvert, la place change : le champ en cours de saisie reste en vue.
      if (phone && keyboard) tick().then(() => document.activeElement?.scrollIntoView?.({ block: "nearest", inline: "nearest" }));
    };
    vv?.addEventListener("resize", cover);
    coarse?.addEventListener("change", screen);
    window.addEventListener("resize", screen);
    window.addEventListener("keydown", keydown);
    window.addEventListener("keyup", alt);
    return () => {
      ro.disconnect();
      contacts.forEach((_, id) => closeHold(id));
      coarse?.removeEventListener("change", screen);
      vv?.removeEventListener("resize", cover);
      window.removeEventListener("resize", screen);
      window.removeEventListener("keydown", keydown);
      window.removeEventListener("keyup", alt);
    };
  });

  /** Tracés par-dessus la vue (sélection, aperçu de l'outil), rendus par le cœur. */
  let last = null;
  export function drawOverlay(o) {
    last = o;
    const g = overlay?.getContext("2d");
    if (!g) return;
    g.clearRect(0, 0, overlay.width, overlay.height);
    if (!o) return;
    const rgba = (c) => `rgba(${c[0]}, ${c[1]}, ${c[2]}, ${c[3] / 255})`;
    const line = (pts, width, color) => {
      if (pts.length < 2) return;
      g.lineWidth = width;
      g.strokeStyle = color;
      g.lineJoin = "round";
      g.beginPath();
      g.moveTo(pts[0][0], pts[0][1]);
      for (const p of pts.slice(1)) g.lineTo(p[0], p[1]);
      g.stroke();
    };
    // Liaisons électriques en arcs, outil Liaison actif (S24.8/REQ-07).
    for (const l of o.links ?? []) line(l, 2, rgba(o.links_rgba));
    // Défauts du réseau de plomberie et sanitaires raccordés (S24.9/REQ-09 à REQ-11).
    for (const i of o.issues ?? []) {
      line(i.points, i.error ? 5 : 3, rgba(o.issues_rgba));
      const m = i.points[Math.floor((i.points.length - 1) / 2)];
      if (m && i.label) {
        g.fillStyle = rgba(o.issues_rgba);
        g.font = "12px sans-serif";
        g.textAlign = "start";
        g.fillText(`▲ ${i.label}`, m[0] + 6, m[1] - 6);
      }
    }
    g.fillStyle = rgba(o.connected_rgba ?? [0, 0, 0, 255]);
    for (const p of o.connected ?? []) {
      g.beginPath();
      g.arc(p[0], p[1], 5, 0, Math.PI * 2);
      g.fill();
    }
    // Proposition en attente (S14.13/REQ-01) : tireté magenta, longueurs, objets en conflit.
    const p = o.proposal;
    if (p) {
      g.setLineDash(p.dash);
      for (const l of p.lines) line(l, 2, rgba(p.rgba));
      g.setLineDash([]);
      for (const l of p.conflicts) line(l, 4, rgba(p.conflict_rgba));
      g.font = `600 ${13 * dpr()}px sans-serif`;
      g.textAlign = "center";
      for (const [text, [x, y]] of p.labels) {
        g.lineWidth = 4;
        g.strokeStyle = "white";
        g.strokeText(text, x, y);
        g.fillStyle = rgba(p.rgba);
        g.fillText(text, x, y);
      }
    }
    for (const l of o.selection) line(l, 3, rgba(o.selection_rgba));
    // Aperçu coté d'une ouverture (S24.4).
    for (const l of o.opening ?? []) line(l, 2, rgba(o.opening_rgba));
    for (const m of o.marks ?? []) line(m.points, m.width, rgba(m.rgba));
    line(o.preview, 2, rgba(o.preview_rgba));
    // Accroche proposée d'un appareil, en tireté (S24.8/REQ-03).
    g.setLineDash([8, 6]);
    line(o.suggestion ?? [], 2, rgba(o.preview_rgba));
    g.setLineDash([]);
    g.fillStyle = rgba(o.preview_rgba);
    for (const p of o.preview) {
      g.beginPath();
      g.arc(p[0], p[1], 3, 0, Math.PI * 2);
      g.fill();
    }
    drawFan(g, o.fan ?? [], dpr(), () => drawOverlay(last));
  }

  export function canvasElement() {
    return canvas;
  }
</script>

<!-- Dépôt de fichiers sur toute la page : le même geste existe au clavier (Ouvrir). -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  bind:this={page}
  class="web"
  data-gpu={gpu ?? "none"}
  data-form={layout}
  data-sheet={phone ? (sheet ?? "none") : undefined}
  class:tall
  class:typing={phone && keyboard > 0}
  style:--keyboard="{phone ? keyboard : 0}px"
  ondragenter={dragenter}
  ondragover={dragover}
  ondragleave={dragleave}
  ondrop={drop}
>
  {#if phone && sheet}
    <div class="head"><PhoneHead {sheet} {tall} {t} resize={() => (tall = !tall)} close={() => openSheet(null)} /></div>
  {/if}
  <div class="top">
  <header class="files" data-region="files">
    <button type="button" data-file="new" onclick={() => menuAction("new")}>{t("menu-file-new")}</button>
    <button type="button" data-file="open" onclick={() => file("open")}>{t("menu-file-open")}</button>
    <button type="button" data-file="stored" onclick={() => (showStored = !showStored)} aria-expanded={showStored}>
      {t("web-stored")}
    </button>
    <button type="button" data-file="save" onclick={() => file("save")}>{t("menu-file-save")}</button>
    <button type="button" data-file="save_as" onclick={() => file("save_as")}>{t("menu-file-save_as")}</button>
    <button type="button" data-file="export" onclick={() => act("ui_action", { name: "export" })}>{t("menu-file-export")}</button>
    <button type="button" data-file="print" onclick={() => act("ui_action", { name: "print" })}>{t("menu-file-print")}</button>
    <span class="spacer"></span>
    <span class="local" title={t("web-local-hint")}>{t("web-local")}</span>
    <button type="button" data-file="about" title={t("about-menu")} onclick={() => menuAction("about")}>{t("about-short")}</button>
  </header>
  {#if showStored}
    <ul class="stored" data-stored>
      {#each projects as name (name)}
        <li>
          <button type="button" data-stored-project={name} onclick={() => { showStored = false; openSheet(null); onopenstored(name); }}>{name}</button>
          <button type="button" data-stored-delete={name} aria-label={t("web-stored-delete-name", { name: shown(name) })} onclick={() => removeStored(name)}>{t("web-stored-delete")}</button>
        </li>
      {:else}
        <li class="muted">{t("web-stored-empty")}</li>
      {/each}
    </ul>
  {/if}
  {#if phone}<div class="state" data-phone-state><App panel="status" /></div>{/if}
  <div class="toolbar" data-region="toolbar"><App panel="toolbar" /></div>
  <div class="rail" data-region="rail"><App panel="rail" /></div>
  <div class="viewtabs" data-region="views"><App panel="views" /></div>
  </div>
  {#if phone && (sheet === "tools" || sheet === "survey")}
    <div class="tools" data-region="rail">
      {#if sheet === "survey"}
        <Survey
          doc={status?.doc}
          level={status?.level_id}
          stamp="{status?.history_len}|{status?.history_applied}"
          language={lang}
          {t}
          call={command}
          {keep}
          save={() => files("save_as")}
          finished={surveyed}
          bind:active={surveying}
        />
      {/if}
      {#if sheet === "tools" || !surveying}
        {#key sheet}
          <PhoneTools
            trades={status?.palette ?? []}
            tools={sheet === "survey" ? surveyTools(status?.palette ?? []) : null}
            active={status?.tool}
            {t}
            pick={pickTool}
          />
        {/key}
      {/if}
    </div>
  {/if}
  <main bind:this={host} class="view" data-region="view">
    {#if !gpu}
      <p class="nogpu" role="alert" data-no-gpu>{t("web-no-gpu")}</p>
    {/if}
    <!-- svelte-ignore a11y_no_interactive_element_to_noninteractive_role -->
    <canvas
      bind:this={canvas}
      tabindex="0"
      role="application"
      aria-label={t("web-view")}
      aria-describedby="view-hint"
      data-region-focus
      onpointerdown={pointerdown}
      onpointermove={pointermove}
      onpointerup={pointerup}
      onpointercancel={cancel}
      onwheel={wheel}
      ondblclick={dblclick}
      oncontextmenu={(e) => e.preventDefault()}
    ></canvas>
    <p class="view-hint" id="view-hint" data-view-hint>{t("a11y-view-hint")}</p>
    <canvas bind:this={overlay} class="overlay" aria-hidden="true"></canvas>
    {#if inline}
      {#key inline.text}
        <div class="inline" style:left="{inline.at[0] / dpr()}px" style:top="{inline.at[1] / dpr()}px">
          <InlineText
            value={inline.text}
            {t}
            submit={(text) => closeText("ui_annotation_text", { text })}
            cancel={() => closeText("ui_cancel_text")}
          />
        </div>
      {/key}
    {/if}
    <!-- Écran d'accueil (S25.1) : par-dessus la vue, monté seulement sans projet ouvert. -->
    <div class="home">
      {#if !status?.project && rescued.length}
        <section class="rescued" aria-label={resumeLabel(rescued[0])} data-rescued>
          {#each rescued as r (r.file)}
            <div>
              <button type="button" class="resume" data-resume={r.name} onclick={() => resume(r)}>
                <strong>{resumeLabel(r)}</strong><span>{t("web-resume-from", { name: r.name, date: when(r.at) })}</span>
              </button>
              <button type="button" data-resume-forget onclick={() => forget(r)}>{t("web-resume-forget")}</button>
            </div>
          {/each}
        </section>
      {/if}
      <App panel="home" />
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if dropping}<div class="dropzone" data-dropzone>{dropping}</div>{/if}
    {#if dropErrors.length}
      <ul class="drop-errors">
        {#each dropErrors as message, i (i)}
          <li role="alert" data-drop-error>
            {message}
            <button type="button" aria-label={t("a11y-dismiss")} onclick={() => (dropErrors = dropErrors.filter((_, j) => j !== i))}>×</button>
          </li>
        {/each}
      </ul>
    {/if}
  </main>
  <div class="proposal" data-region="commandbar"><App panel="commandbar" inlineField={false} {dictate} /></div>
  {#if menu}
    <ContextMenu
      entries={menu.entries}
      x={menu.x}
      y={menu.y}
      label={t("inspector-title")}
      {t}
      onaction={(id) => act("ui_action", { name: `edit:${id}` })}
      onclose={closeMenu}
    />
  {/if}
  <aside class="side" aria-label={t("menu-view-panels")} data-region="side">{#key phone && SINGLE[sheet]}<App panel="side" only={(phone && SINGLE[sheet]) || null} />{/key}</aside>
  <footer class="status" data-region="status"><App panel="status" /></footer>
  {#if phone}
    <div class="nav" data-region="nav">
      <PhoneBar {sheet} disabled={!status?.project} {t} open={openSheet} {ask} undo={() => menuAction("undo")} />
    </div>
  {/if}
  {#if prefsOpen}
    <div class="modal" role="dialog" aria-modal="true" aria-label={t("prefs-title")} data-prefs-modal tabindex="-1" use:modal>
      <App panel="prefs" keys={{ browser: true, note: t("keymap-browser-note"), hidden: DESKTOP_ONLY }} />
      <button type="button" class="close" onclick={() => (prefsOpen = false)}>{t("web-close")}</button>
    </div>
  {/if}
  {#if dialog === "about"}
    <div class="modal about" role="dialog" aria-modal="true" aria-label={t("about-menu")} data-about-modal tabindex="-1" use:modal>
      <About {t} />
      <button type="button" class="close" onclick={() => backend.call("ui_close_dialog")}>{t("web-close")}</button>
    </div>
  {:else if dialog}
    <div class="dialog-modal" role="dialog" aria-modal="true" aria-label={t(dialog === "print" ? "print-dialog-title" : "export-dialog-title")} tabindex="-1" use:modal>
      {#if dialog === "print"}<PrintDialog {exporter} {t} />{:else}<ExportDialog {exporter} {t} />{/if}
    </div>
  {/if}
</div>

<style>
  .web {
    display: grid;
    /* Mêmes largeurs qu'au bureau (layout.rs) ; `rem` suit le texte agrandi. */
    grid-template-columns: clamp(220px, 20vw + 22.154rem - 288px, min(22.154rem, 30vw)) minmax(0, 1fr) clamp(320px, 31.25vw + 30.769rem - 400px, min(30.769rem, 35vw));
    grid-template-rows: auto minmax(56px, auto) auto minmax(0, 1fr) auto minmax(30px, auto);
    grid-template-areas: "files files files" "toolbar toolbar toolbar" "rail viewtabs side" "rail view side" "rail proposal side" "status status status";
    height: 100vh;
  }
  .top { display: contents; }
  .files { grid-area: files; display: flex; flex-wrap: wrap; align-items: center; gap: 4px; padding: 4px 8px; border-bottom: 1px solid var(--line); }
  .local { font-size: 0.923rem; color: var(--muted); }
  .stored { position: absolute; top: 40px; left: 8px; z-index: 2; margin: 0; padding: 6px; list-style: none; background: var(--paper); border: 1px solid var(--line); border-radius: var(--radius-medium); min-width: 240px; }
  .stored li { display: flex; gap: var(--space-s); align-items: center; }
  .stored [data-stored-project] { flex: 1; min-width: 0; overflow-wrap: anywhere; text-align: left; }
  .muted { color: var(--muted); padding: 4px 6px; }
  .toolbar { grid-area: toolbar; }
  .viewtabs { grid-area: viewtabs; min-width: 0; }
  .rail { grid-area: rail; min-height: 0; overflow: auto; }
  .view { grid-area: view; position: relative; overflow: hidden; min-width: 0; min-height: 0; }
  .view canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; touch-action: none; }
  .view canvas:focus-visible { outline-offset: -2px; }
  .view-hint { position: absolute; left: 0; right: 0; bottom: 0; z-index: 1; margin: 0; padding: 4px 8px; background: var(--paper); color: var(--ink); border-top: 1px solid var(--line); visibility: hidden; pointer-events: none; }
  canvas:focus-visible + .view-hint { visibility: visible; }
  .overlay { pointer-events: none; }
  .home { position: absolute; inset: 0; z-index: 1; display: flex; flex-direction: column; pointer-events: none; }
  .home > :global(:last-child) { flex: 1 1 0; min-height: 0; }
  .rescued { flex: none; display: grid; gap: var(--space-s); max-height: 50%; overflow: auto; padding: var(--space-m); background: var(--surface-panel); border-bottom: 1px solid var(--line); pointer-events: auto; }
  .rescued div { display: flex; flex-wrap: wrap; gap: var(--space-s); }
  .rescued button { min-height: 44px; }
  .resume { flex: 1 1 14rem; display: flex; flex-direction: column; align-items: flex-start; border-color: var(--ink); text-align: left; }
  .home :global([data-panel="home"]:has([data-home], [data-newproject])) { pointer-events: auto; height: 100%; overflow: auto; background: var(--paper); }
  .inline { position: absolute; z-index: 2; transform: translateY(-50%); }
  .nogpu { position: absolute; inset: auto 0 auto 0; top: 40%; text-align: center; z-index: 2; color: var(--warn); font-weight: 600; }
  .proposal { grid-area: proposal; min-width: 0; max-height: 40vh; overflow: auto; }
  .proposal :global(.panel) { height: auto; }
  .side { grid-area: side; min-height: 0; overflow: hidden; }
  .status { grid-area: status; }
  .error { position: absolute; bottom: 4px; left: 8px; z-index: 1; }
  .modal { position: fixed; top: 8vh; left: 50%; transform: translateX(-50%); z-index: 3; width: min(560px, 94vw); max-height: 84vh; overflow: auto; background: var(--paper); border: 1px solid var(--line); border-radius: var(--radius-medium); }
  :is(.modal, .dialog-modal):focus { outline: none; }
  .modal.about { width: min(400px, 94vw); }
  .modal .close { position: absolute; top: 8px; right: 8px; }
  .dropzone { position: absolute; inset: 8px; z-index: 3; display: grid; place-items: center; border: 2px dashed var(--accent, var(--line)); border-radius: var(--radius-medium); background: color-mix(in srgb, var(--paper) 80%, transparent); font-size: 1.538rem; font-weight: 600; pointer-events: none; }
  .drop-errors { position: absolute; top: 8px; right: 8px; z-index: 3; margin: 0; padding: 0; list-style: none; display: grid; gap: 4px; max-width: 60%; }
  .drop-errors li { display: flex; gap: 8px; align-items: start; padding: 6px 8px; background: var(--paper); border: 1px solid var(--warn); border-radius: var(--radius-medium); }
  .drop-errors button { border: 0; background: none; cursor: pointer; }
  /* Tablette (S14.15) : le rail replié en éventail dans la vue ; la liste revient par-dessus la vue
     quand le clavier y entre. Cibles de 44 px au moins (REQ-07). */
  .web[data-form="tablet"] { grid-template-columns: 0 minmax(0, 1fr) clamp(320px, 34vw, 30.769rem); }
  .web[data-form="tablet"] .rail:not(:focus-within) { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .web[data-form="tablet"] .rail:focus-within { z-index: 4; width: 22.154rem; background: var(--paper); border-right: 1px solid var(--line); }
  .web:is([data-form="tablet"], [data-form="phone"]) :global(:is(button, input:not([type="checkbox"], [type="radio"]), select, summary, [role="button"])) { min-width: 44px; min-height: 44px; }
  .web:is([data-form="tablet"], [data-form="phone"]) :global(label:has(> :is([type="checkbox"], [type="radio"]))) { display: inline-flex; align-items: center; min-width: 44px; min-height: 44px; }
  /* Même hauteur avec et sans champs : la vue ne bouge pas sous le doigt quand l'outil change. */
  .web[data-form="tablet"] .proposal :global(.commandbar .bar) { min-height: 62px; }
  /* Téléphone (S14.18) : le plan en haut, les commandes et la navigation dans le tiers bas ; un
     volet ouvert prend la place de la barre de commande et rétrécit la vue sans la couvrir. */
  .web[data-form="phone"] {
    --safe-top: env(safe-area-inset-top, 0px);
    --safe-right: env(safe-area-inset-right, 0px);
    --safe-bottom: env(safe-area-inset-bottom, 0px);
    --safe-left: env(safe-area-inset-left, 0px);
    --page: calc(100dvh - var(--keyboard));
    --bar: 52px;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) auto auto auto auto;
    grid-template-areas: "view" "head" "sheet" "proposal" "nav";
    height: var(--page);
    padding: var(--safe-top) var(--safe-right) var(--safe-bottom) var(--safe-left);
    box-sizing: border-box;
    background: var(--surface-panel);
  }
  .web[data-form="phone"] .head { grid-area: head; }
  .web[data-form="phone"] :is(.top, .tools, .side) { grid-area: sheet; box-sizing: border-box; height: max(120px, calc(var(--page) / 3 - var(--bar) - 45px - var(--safe-bottom))); overflow: auto; background: var(--surface-panel); }
  .web[data-form="phone"].tall :is(.top, .tools, .side) { height: max(120px, calc(var(--page) * 0.66 - var(--bar))); }
  .web[data-form="phone"]:not([data-sheet="menu"]) .top,
  .web[data-form="phone"]:not([data-sheet="panels"], [data-sheet="sheets"], [data-sheet="journal"]) .side,
  .web[data-form="phone"]:not([data-sheet="none"]) .proposal,
  .web[data-form="phone"] :is(.rail, .status) { display: none; }
  .web[data-form="phone"] .top { display: block; }
  .web[data-form="phone"]:not([data-sheet="menu"]) .top { display: none; }
  .web[data-form="phone"] .top :global(.panel) { flex-wrap: wrap; height: auto; padding-block: var(--space-s); }
  .web[data-form="phone"] .stored { position: static; margin: 0 var(--space-s); }
  .web[data-form="phone"] .state :global(.panel) { gap: var(--space-s) var(--space-m); padding-inline: var(--space-m); }
  .web[data-form="phone"] .proposal { max-height: max(66px, calc(var(--page) / 3 - 2 * var(--bar) - var(--safe-bottom))); }
  .web[data-form="phone"] .nav { grid-area: nav; }
  .web[data-form="phone"] .nav :global(nav button) { min-height: 50px; }
  /* Demander, dicter et chercher un outil sont dans la barre du bas ; l'outil garde sa pastille. */
  .web[data-form="phone"] .proposal :global(:is(.search, .aside)), .web[data-form="phone"] .proposal :global(section.commandbar:not(:has(.active))) { display: none; }
  .web[data-form="phone"] .proposal :global(.bar:not(:has([data-accept])) .current) { display: inline-flex; }
  .web[data-form="phone"] .proposal :global([data-command-under]) { display: block; overflow: hidden; color: inherit; font-size: 0.846rem; font-weight: 400; line-height: 1.1; text-overflow: ellipsis; }
  .web[data-form="phone"] .proposal :global([data-command]) { display: none; }
  .web[data-form="phone"] .modal { top: auto; bottom: calc(var(--safe-bottom) + 8px); }
  /* Écran haut : les réglages de l'outil ont leur ligne, sous son nom et les boutons qui concluent. */
  @media (min-height: 700px) {
    .web[data-form="phone"] .proposal :global(.commandbar .bar) { flex-wrap: wrap; }
    .web[data-form="phone"] .proposal :global(.commandbar .bar .current.current) { display: inline-flex; flex: 1 1 0; min-width: 0; }
    .web[data-form="phone"] .proposal :global(.commandbar .band) { flex: 1 0 100%; order: 1; }
  }
  /* Couché : le volet ouvert se range à droite, sur toute la hauteur, et laisse sa part au plan. */
  @media (orientation: landscape) and (min-width: 560px) and (max-height: 600px) {
    .web[data-form="phone"] .proposal { max-height: calc(var(--page) / 3 - var(--bar) - var(--safe-bottom)); }
    .web[data-form="phone"] .proposal :global(:is(section.commandbar, .commandbar .bar)) { padding-block: 2px; }
    .web[data-form="phone"]:not([data-sheet="none"]) {
      grid-template-columns: minmax(0, 1fr) min(50%, 24rem);
      grid-template-rows: auto minmax(0, 1fr) auto;
      grid-template-areas: "view head" "view sheet" "nav nav";
    }
    .web[data-form="phone"]:not([data-sheet="none"]) :is(.top, .tools, .side) { height: auto; min-height: 0; border-left: 1px solid var(--line); }
    .web[data-form="phone"] .head :global([data-sheet-size]) { display: none; }
  }
  /* Clavier à l'écran : la navigation s'efface, le volet ou la barre prend la place qui reste. */
  .web[data-form="phone"].typing .nav { display: none; }
  .web[data-form="phone"].typing .proposal { max-height: var(--page); }
  .web[data-form="phone"].typing:not([data-sheet="none"]) { grid-template-columns: minmax(0, 1fr); grid-template-rows: 0 auto minmax(0, 1fr); grid-template-areas: "view" "head" "sheet"; }
  .web[data-form="phone"].typing :is(.top, .tools, .side) { height: auto; min-height: 0; }
  .dialog-modal { position: fixed; inset: 0; z-index: 10; display: grid; place-items: center; background: color-mix(in srgb, var(--ink) 30%, transparent); }
  /* Taille fixe : ni le nom du fichier, ni un avertissement ne déforme la fenêtre. */
  .dialog-modal > :global(*) { width: min(800px, 94vw); height: min(660px, 92vh); border: 1px solid var(--line); border-radius: var(--radius-card); overflow: hidden; }
  .web[data-form="phone"] .dialog-modal { grid-template-columns: minmax(0, 1fr); padding: var(--safe-top) var(--safe-right) calc(var(--safe-bottom) + var(--keyboard)) var(--safe-left); }
  .web[data-form="phone"] .dialog-modal :global(> *) { box-sizing: border-box; width: 100%; min-width: 0; height: calc(var(--page) - var(--safe-top) - var(--safe-bottom) - var(--keyboard)); border: 0; border-radius: 0; }
</style>
