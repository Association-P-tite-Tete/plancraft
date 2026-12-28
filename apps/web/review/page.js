// Page de revue autonome (S14.17), écrite par `review.export` : plans en lecture, filtres par
// métier, mesure et remarques. Aucune requête réseau, aucune commande du logiciel : la page ne
// contient que des dessins. Les remarques restent dans le navigateur du lecteur, qui les renvoie
// en BCF 3.0.
(() => {
  "use strict";
  const data = JSON.parse(document.getElementById("review-data").textContent);
  const $ = (id) => document.getElementById(id);
  const t = (key, params = {}) =>
    Object.entries(params).reduce((s, [k, v]) => s.replace(`{${k}}`, () => v), data.texts[key]);
  const make = (tag, props = {}, ...children) => {
    const e = Object.assign(document.createElement(tag), props);
    e.append(...children);
    return e;
  };

  const stage = $("stage");
  const overlay = $("overlay");
  /** Rayon d'accroche aux angles, et déplacement sous lequel un appui est un clic, en pixels. */
  const SNAP = 14;
  const CLICK = 6;

  // Niveaux du plus bas au plus haut ; la page s'ouvre sur le rez-de-chaussée.
  let level = data.levels.reduce((a, b) => (a && Math.abs(a.elevation) <= Math.abs(b.elevation) ? a : b), null);
  /** Centre montré en mm du projet et mm par pixel, par niveau. */
  const views = new Map();
  let tool = null;
  /** Mesure en cours : points en mm, `done` une fois le second posé. */
  let measure = null;
  /** Remarque en cours de saisie. */
  let draft = null;
  let current = null;

  // --- Remarques gardées dans le navigateur ------------------------------------------------------

  const KEY = `plancraft-review-${data.project_id}-${data.exported_at}`;
  const AUTHOR = "plancraft-review-author";
  const store = {
    get(key) {
      try {
        return localStorage.getItem(key);
      } catch {
        return null;
      }
    },
    set(key, value) {
      try {
        localStorage.setItem(key, value);
        return true;
      } catch {
        return false;
      }
    },
  };
  let remarks = [];
  try {
    remarks = JSON.parse(store.get(KEY)) ?? [];
  } catch {
    remarks = [];
  }
  const save = () => ($("unsaved").hidden = store.set(KEY, JSON.stringify(remarks)));

  /** Identifiant UUID v4 : `crypto.randomUUID` manque hors d'une adresse sûre. */
  function uuid() {
    const b = crypto.getRandomValues(new Uint8Array(16));
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    const h = [...b].map((x) => x.toString(16).padStart(2, "0")).join("");
    return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
  }

  // --- Vue ---------------------------------------------------------------------------------------

  const size = () => [Math.max(stage.clientWidth, 1), Math.max(stage.clientHeight, 1)];

  function fit() {
    const [w, h] = size();
    const [x0, y0, x1, y1] = level.extent;
    views.set(level.id, { x: (x0 + x1) / 2, y: (y0 + y1) / 2, k: Math.max((x1 - x0) / w, (y1 - y0) / h, 0.01) });
  }

  const toScreen = ([x, y]) => {
    const [w, h] = size();
    const v = views.get(level.id);
    return [w / 2 + (x - v.x) / v.k, h / 2 - (y - v.y) / v.k];
  };
  const toModel = ([px, py]) => {
    const [w, h] = size();
    const v = views.get(level.id);
    return [v.x + (px - w / 2) * v.k, v.y - (py - h / 2) * v.k];
  };

  /** Zoom de `factor` autour d'un point de l'écran. */
  function zoom(factor, at = size().map((s) => s / 2)) {
    const v = views.get(level.id);
    const before = toModel(at);
    v.k = Math.min(Math.max(v.k / factor, 0.2), 2000);
    const after = toModel(at);
    v.x += before[0] - after[0];
    v.y += before[1] - after[1];
    draw();
  }

  function pan(dx, dy) {
    const v = views.get(level.id);
    v.x -= dx * v.k;
    v.y += dy * v.k;
    draw();
  }

  /** Longueur dans l'unité du projet, comme dans l'application. */
  function length(mm) {
    const fix = (v, digits) => {
      const s = v.toFixed(digits);
      return data.language.startsWith("en") ? s : s.replace(".", ",");
    };
    if (data.unit === "millimeter") return `${fix(mm, 0)} mm`;
    if (data.unit === "centimeter") return `${fix(mm / 10, 1)} cm`;
    if (data.unit === "foot_inch") {
      const inches = mm / 25.4;
      const feet = Math.floor(inches / 12);
      return `${feet}′ ${fix(inches - feet * 12, 1)}″`;
    }
    return `${fix(mm / 1000, 2)} m`;
  }

  /** Métiers cochés ; un objet se voit tant qu'un de ses métiers l'est. */
  const checked = () => new Set([...$("trades").querySelectorAll("input:checked")].map((i) => i.value));
  const seen = (trades, on) => trades.split(" ").some((x) => on.has(x));

  /** Angle visible le plus proche du pointeur, sinon le point lui-même. */
  function snap(at) {
    let best = null;
    const on = checked();
    const points = Object.entries(level.points).flatMap(([trades, list]) => (seen(trades, on) ? list : []));
    for (const p of points) {
      const s = toScreen(p);
      const d = Math.hypot(s[0] - at[0], s[1] - at[1]);
      if (d <= SNAP && (!best || d < best.d)) best = { d, p };
    }
    return best ? best.p : toModel(at);
  }

  function draw() {
    if (!level) return;
    const [w, h] = size();
    const v = views.get(level.id);
    const [x0, , , y1] = level.extent;
    for (const s of stage.querySelectorAll("svg[data-level]")) {
      const shown = s.dataset.level === level.id;
      s.toggleAttribute("hidden", !shown);
      if (shown) {
        s.setAttribute("viewBox", `${v.x - x0 - (w / 2) * v.k} ${y1 - v.y - (h / 2) * v.k} ${w * v.k} ${h * v.k}`);
      }
    }
    const shape = (name, attributes) => {
      const e = document.createElementNS("http://www.w3.org/2000/svg", name);
      for (const [k, x] of Object.entries(attributes)) e.setAttribute(k, x);
      return e;
    };
    overlay.setAttribute("viewBox", `0 0 ${w} ${h}`);
    const cross = shape("path", { id: "cross", d: `M${w / 2 - 10} ${h / 2}h20M${w / 2} ${h / 2 - 10}v20` });
    overlay.replaceChildren(cross);
    const label = $("distance");
    label.hidden = !measure?.b;
    if (measure) {
      const a = toScreen(measure.a);
      overlay.append(shape("circle", { cx: a[0], cy: a[1], r: 4 }));
      if (measure.b) {
        const b = toScreen(measure.b);
        overlay.append(shape("line", { x1: a[0], y1: a[1], x2: b[0], y2: b[1] }), shape("circle", { cx: b[0], cy: b[1], r: 4 }));
        label.textContent = length(Math.hypot(measure.b[0] - measure.a[0], measure.b[1] - measure.a[1]));
        label.style.left = `${(a[0] + b[0]) / 2}px`;
        label.style.top = `${(a[1] + b[1]) / 2}px`;
      }
    }
    for (const pin of $("pins").children) {
      const s = toScreen([Number(pin.dataset.x), Number(pin.dataset.y)]);
      pin.style.left = `${s[0]}px`;
      pin.style.top = `${s[1]}px`;
    }
  }

  function show(id) {
    level = data.levels.find((l) => l.id === id) ?? level;
    measure = null;
    if (!views.has(level.id)) fit();
    for (const b of $("levels").children) b.setAttribute("aria-pressed", String(b.dataset.level === level.id));
    pins();
    draw();
  }

  // --- Filtres par métier ------------------------------------------------------------------------

  function filter() {
    const on = checked();
    for (const g of stage.querySelectorAll("g[data-t]")) {
      g.toggleAttribute("hidden", !seen(g.dataset.t, on));
    }
  }

  // --- Outils ------------------------------------------------------------------------------------

  function use(name) {
    tool = tool === name ? null : name;
    if (tool !== "measure") measure = null;
    if (tool !== "remark") draft = null;
    if (tool) stage.dataset.tool = tool;
    else delete stage.dataset.tool;
    for (const b of document.querySelectorAll("button[data-tool]")) b.setAttribute("aria-pressed", String(b.dataset.tool === tool));
    $("hint").textContent = tool ? t(`review-hint-${tool}`) : "";
    $("form").hidden = !draft;
    pins();
    draw();
  }

  /** Objet dessiné sous le point : son GlobalId IFC, le lien avec le projet. */
  function objectAt(at) {
    const r = stage.getBoundingClientRect();
    for (const e of document.elementsFromPoint(r.left + at[0], r.top + at[1])) {
      const g = e.closest?.("g[data-o]");
      if (g) return g.dataset.o;
    }
    return null;
  }

  function act(at) {
    if (tool === "measure") {
      const p = snap(at);
      if (measure && !measure.done) measure = { a: measure.a, b: p, done: true };
      else measure = { a: p, b: null, done: false };
      draw();
      $("hint").textContent = measure.done ? t("review-measured", { length: $("distance").textContent }) : t("review-hint-measure-end");
    } else if (tool === "remark") {
      const [x, y] = toModel(at);
      draft = { level: level.id, x, y, object: objectAt(at) };
      $("form").hidden = false;
      $("text").focus();
      pins();
      draw();
    }
  }

  // --- Fil des remarques -------------------------------------------------------------------------

  const levelName = (id) => data.levels.find((l) => l.id === id)?.name ?? "";
  const when = (iso) => new Date(iso).toLocaleString(data.language, { dateStyle: "medium", timeStyle: "short" });

  function pins() {
    const list = remarks.map((r, i) => ({ r, n: i + 1 })).filter(({ r }) => r.level === level?.id);
    const nodes = list.map(({ r, n }) => {
      const b = make("button", { type: "button", className: r.id === current ? "pin current" : "pin", textContent: n, title: r.text });
      b.setAttribute("aria-label", t("review-pin", { n }));
      Object.assign(b.dataset, { pin: r.id, x: r.x, y: r.y });
      b.onclick = () => select(r.id);
      return b;
    });
    if (draft && draft.level === level?.id) {
      const b = make("span", { className: "pin current" });
      Object.assign(b.dataset, { x: draft.x, y: draft.y });
      nodes.push(b);
    }
    $("pins").replaceChildren(...nodes);
  }

  function select(id) {
    current = id;
    const r = remarks.find((x) => x.id === id);
    if (r && r.level !== level.id) show(r.level);
    list();
    document.querySelector(`li[data-remark="${id}"]`)?.scrollIntoView({ block: "nearest" });
  }

  function list() {
    $("remarks").replaceChildren(
      ...remarks.map((r, i) => {
        const see = make("button", { type: "button", textContent: t("review-see") });
        see.onclick = () => {
          select(r.id);
          Object.assign(views.get(level.id), { x: r.x, y: r.y });
          draw();
        };
        const remove = make("button", { type: "button", textContent: t("review-delete") });
        remove.setAttribute("aria-label", t("review-delete-label", { n: i + 1 }));
        remove.onclick = () => {
          remarks = remarks.filter((x) => x !== r);
          save();
          list();
        };
        const li = make(
          "li",
          { className: r.id === current ? "current" : "" },
          make("strong", { textContent: `${i + 1}. ${r.author}` }),
          make("span", { className: "muted", textContent: `${levelName(r.level)} · ${when(r.date)}` }),
          make("p", { className: "text", textContent: r.text }),
          make("div", { className: "group" }, see, remove),
        );
        li.dataset.remark = r.id;
        return li;
      }),
    );
    $("empty").hidden = remarks.length > 0;
    $("send").disabled = remarks.length === 0;
    pins();
    draw();
  }

  $("form").addEventListener("submit", (e) => {
    e.preventDefault();
    const text = $("text").value.trim();
    const author = $("author").value.trim();
    if (!draft || !text || !author) return;
    store.set(AUTHOR, author);
    const r = { ...draft, id: uuid(), viewpoint: uuid(), comment: uuid(), author, text, date: new Date().toISOString() };
    remarks.push(r);
    save();
    $("text").value = "";
    current = r.id;
    use("remark");
    list();
    // Le formulaire disparaît : le clavier reprend sur le plan.
    stage.focus();
  });

  // --- Fichiers rendus au lecteur ----------------------------------------------------------------

  function download(name, type, bytes) {
    const url = URL.createObjectURL(new Blob([bytes], { type }));
    const a = make("a", { href: url, download: name });
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 10_000);
  }

  const xml = (s) =>
    String(s)
      // Caractères de contrôle interdits en XML.
      .replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\ufffe\uffff]/g, "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  const HEAD = '<?xml version="1.0" encoding="UTF-8"?>\n';

  /** Sujet BCF d'une remarque, et son point de vue : à sa place, vu d'en haut sous le plafond. */
  function topic(r) {
    const l = data.levels.find((x) => x.id === r.level);
    const title = r.text.split("\n")[0];
    const markup =
      `${HEAD}<Markup><Topic Guid="${r.id}" TopicType="Issue" TopicStatus="Open">` +
      `<Title>${xml(title.length > 80 ? `${title.slice(0, 79)}…` : title)}</Title>` +
      `<CreationDate>${r.date}</CreationDate><CreationAuthor>${xml(r.author)}</CreationAuthor>` +
      `<Description>${xml(l.name)}</Description>` +
      `<Comments><Comment Guid="${r.comment}"><Date>${r.date}</Date><Author>${xml(r.author)}</Author>` +
      `<Comment>${xml(r.text)}</Comment><Viewpoint Guid="${r.viewpoint}"/></Comment></Comments>` +
      `<Viewpoints><ViewPoint Guid="${r.viewpoint}"><Viewpoint>viewpoint-${r.viewpoint}.bcfv</Viewpoint></ViewPoint></Viewpoints>` +
      "</Topic></Markup>\n";
    const xyz = (name, v) => `<${name}><X>${v[0]}</X><Y>${v[1]}</Y><Z>${v[2]}</Z></${name}>`;
    const eye = [r.x, r.y, l.elevation + l.height - 100].map((mm) => mm / 1000);
    // Sans objet visé, le niveau lui-même : deux niveaux peuvent se partager une altitude.
    const selection = `<Selection><Component IfcGuid="${xml(r.object ?? l.guid)}"/></Selection>`;
    const view =
      `${HEAD}<VisualizationInfo Guid="${r.viewpoint}"><Components>${selection}<Visibility DefaultVisibility="true"/></Components>` +
      `<PerspectiveCamera>${xyz("CameraViewPoint", eye)}${xyz("CameraDirection", [0, 0, -1])}${xyz("CameraUpVector", [0, 1, 0])}` +
      "<FieldOfView>90</FieldOfView><AspectRatio>1.5</AspectRatio></PerspectiveCamera></VisualizationInfo>\n";
    return [
      [`${r.id}/markup.bcf`, markup],
      [`${r.id}/viewpoint-${r.viewpoint}.bcfv`, view],
    ];
  }

  function crc32(bytes) {
    let c = ~0;
    for (const b of bytes) {
      c ^= b;
      for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (c & 1 ? 0xedb88320 : 0);
    }
    return ~c >>> 0;
  }

  /** Archive ZIP sans compression. */
  function zip(files) {
    const encoder = new TextEncoder();
    const parts = [];
    const index = [];
    let at = 0;
    for (const [name, text] of files) {
      const path = encoder.encode(name);
      const body = encoder.encode(text);
      // Version 2.0, noms en UTF-8, stocké, 1er janvier 1980.
      const common = new DataView(new ArrayBuffer(26));
      [20, 0x0800, 0, 0, 0x21].forEach((v, i) => common.setUint16(i * 2, v, true));
      [crc32(body), body.length, body.length].forEach((v, i) => common.setUint32(10 + i * 4, v, true));
      common.setUint16(22, path.length, true);
      const head = new Uint8Array(common.buffer);
      parts.push(new Uint8Array([0x50, 0x4b, 3, 4]), head, path, body);
      const tail = new DataView(new ArrayBuffer(14));
      tail.setUint32(10, at, true);
      index.push(new Uint8Array([0x50, 0x4b, 1, 2, 20, 0]), head, new Uint8Array(tail.buffer), path);
      at += 30 + path.length + body.length;
    }
    const length = index.reduce((n, p) => n + p.length, 0);
    const end = new DataView(new ArrayBuffer(22));
    end.setUint32(0, 0x06054b50, true);
    end.setUint16(8, files.length, true);
    end.setUint16(10, files.length, true);
    end.setUint32(12, length, true);
    end.setUint32(16, at, true);
    return new Blob([...parts, ...index, end.buffer]);
  }

  $("send").onclick = () => {
    const files = [
      ["bcf.version", `${HEAD}<Version VersionId="3.0"/>\n`],
      ["project.bcfp", `${HEAD}<ProjectInfo><Project ProjectId="${data.project_id}"><Name>${xml(data.project)}</Name></Project></ProjectInfo>\n`],
      ["extensions.xml", `${HEAD}<Extensions><TopicTypes><TopicType>Issue</TopicType></TopicTypes><TopicStatuses><TopicStatus>Open</TopicStatus></TopicStatuses></Extensions>\n`],
      ...remarks.flatMap(topic),
    ];
    download(`${data.file_stem} - ${t("review-remarks")}.bcf`, "application/octet-stream", zip(files));
    $("sent").hidden = false;
  };

  if (data.pdf) {
    $("pdf").hidden = false;
    $("pdf").onclick = () => {
      const bytes = Uint8Array.from(atob($("review-pdf").textContent.trim()), (c) => c.charCodeAt(0));
      download(`${data.file_stem}.pdf`, "application/pdf", bytes);
    };
  }

  // --- Pointeur et clavier -----------------------------------------------------------------------

  const pointers = new Map();
  let travelled = 0;
  const local = (e) => {
    const r = stage.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  stage.addEventListener("pointerdown", (e) => {
    if (e.target.closest(".pin")) return;
    stage.setPointerCapture(e.pointerId);
    if (pointers.size === 0) travelled = 0;
    pointers.set(e.pointerId, local(e));
  });
  stage.addEventListener("pointermove", (e) => {
    const p = local(e);
    const before = pointers.get(e.pointerId);
    if (!before) {
      if (measure && !measure.done) {
        measure.b = snap(p);
        draw();
      }
      return;
    }
    const move = [p[0] - before[0], p[1] - before[1]];
    travelled += Math.hypot(...move);
    if (pointers.size === 2) {
      const other = [...pointers].find(([id]) => id !== e.pointerId)[1];
      const gap = (a) => Math.max(Math.hypot(a[0] - other[0], a[1] - other[1]), 1);
      travelled = Infinity;
      zoom(gap(p) / gap(before), [(p[0] + other[0]) / 2, (p[1] + other[1]) / 2]);
      pan(move[0] / 2, move[1] / 2);
    } else if (travelled > CLICK) {
      pan(...move);
    }
    pointers.set(e.pointerId, p);
  });
  const release = (e) => {
    const was = pointers.delete(e.pointerId);
    if (was && e.type === "pointerup" && pointers.size === 0 && travelled <= CLICK) act(local(e));
  };
  stage.addEventListener("pointerup", release);
  stage.addEventListener("pointercancel", release);
  stage.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      zoom(Math.exp(-e.deltaY * (e.deltaMode === 1 ? 0.05 : 0.0015)), local(e));
    },
    { passive: false },
  );
  stage.addEventListener("keydown", (e) => {
    if (e.target !== stage) return;
    const step = { ArrowLeft: [40, 0], ArrowRight: [-40, 0], ArrowUp: [0, 40], ArrowDown: [0, -40] }[e.key];
    if (step) pan(...step);
    else if (e.key === "+" || e.key === "=") zoom(1.25);
    else if (e.key === "-") zoom(0.8);
    else if (e.key === "Enter" && tool) act(size().map((s) => s / 2));
    else return;
    e.preventDefault();
  });
  /** Range l'outil ; une saisie abandonnée rend le clavier au plan. */
  function quit() {
    const typing = !!draft;
    if (tool) use(tool);
    if (typing) stage.focus();
  }
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") quit();
  });

  for (const b of document.querySelectorAll("button[data-tool]")) b.onclick = () => use(b.dataset.tool);
  $("cancel").onclick = quit;
  $("zoom-in").onclick = () => zoom(1.25);
  $("zoom-out").onclick = () => zoom(0.8);
  $("fit").onclick = () => {
    fit();
    draw();
  };
  $("trades").addEventListener("change", filter);
  for (const l of data.levels) {
    const b = make("button", { type: "button", textContent: l.name, onclick: () => show(l.id) });
    b.dataset.level = l.id;
    $("levels").append(b);
  }
  $("author").value = store.get(AUTHOR) ?? "";
  if (level) show(level.id);
  list();
  // La taille du cadre change le cadrage : le centre et l'échelle restent.
  new ResizeObserver(draw).observe(stage);
  document.documentElement.dataset.ready = "true";
})();
