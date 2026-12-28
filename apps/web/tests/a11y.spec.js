// S14.14 : accessibilité de l'interface. L'analyse automatique (axe-core, règles WCAG 2.2 A et
// AA) parcourt chaque panneau dans les deux thèmes ; le parcours au clavier, le focus, le texte
// à 200 % et le mouvement réduit sont vérifiés à part, une analyse ne les voit pas.
import { test, expect } from "@playwright/test";
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";

const AXE = createRequire(import.meta.url).resolve("axe-core/axe.min.js");
const PANELS = JSON.parse(readFileSync(new URL("../../../data/ui/panels.json", import.meta.url), "utf8")).panels;
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];

async function open(page) {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
}

/** Page ouverte, puis nouveau projet : l'écran d'accueil laisse la place à la vue (S25.1). */
async function start(page) {
  await open(page);
  await page.locator("[data-file=new]").click();
  await expect(page.locator("[data-project]")).toHaveText("Nouveau projet");
}

/** Commande du registre par l'interface : les panneaux se rafraîchissent. */
const ui = (page, command, args = {}) =>
  page.evaluate(([c, a]) => window.plancraft.backend.call("ui_call", { command: c, args: a }), [command, args]);

/** Commande de lecture sur le document affiché. */
const read = (page, name, input = {}) =>
  page.evaluate(
    ([n, i]) => {
      const p = window.plancraft;
      return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: n, input: { doc: p.doc(), ...i } })));
    },
    [name, input],
  );

/** Petite pièce fermée, avec une porte : de quoi remplir les panneaux. */
async function room(page) {
  const level_id = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels.active);
  const out = await ui(page, "wall.create", {
    level_id,
    points: [[0, 0], [5000, 0], [5000, 4000], [0, 4000]],
    closed: true,
    thickness: 200,
  });
  await ui(page, "door.place", { wall_id: out.wall_ids[0], offset: 2000, width: 900, height: 2150, kind: "swing" });
}

/** Défauts trouvés par axe-core : une ligne par élément, avec la règle et le sélecteur. */
async function violations(page) {
  if (!(await page.evaluate(() => "axe" in window))) await page.addScriptTag({ path: AXE });
  return page.evaluate(async (tags) => {
    const out = await window.axe.run(document, { runOnly: { type: "tag", values: tags } });
    return out.violations.flatMap((v) => v.nodes.map((n) => `${v.id} : ${n.target.join(" ")} (${n.html.slice(0, 160)})`));
  }, TAGS);
}

/** Tabule jusqu'à l'élément `selector` ; échoue s'il n'est pas atteignable au clavier. */
async function tabTo(page, selector, key = "Tab") {
  for (let i = 0; i < 150; i += 1) {
    if (await page.evaluate((s) => !!document.activeElement?.matches(s), selector)) return;
    await page.keyboard.press(key);
  }
  throw new Error(`élément hors d'atteinte au clavier : ${selector}`);
}

/** Avance de zone en zone (F6) jusqu'à `region`. */
async function regionTo(page, region) {
  for (let i = 0; i < 8; i += 1) {
    await page.keyboard.press("F6");
    const at = await page.evaluate(() => document.activeElement?.closest("[data-region]")?.dataset.region);
    if (at === region) return;
  }
  throw new Error(`zone hors d'atteinte par F6 : ${region}`);
}

async function press(page, key, times) {
  for (let i = 0; i < times; i += 1) await page.keyboard.press(key);
}

for (const theme of ["light", "dark"]) {
  test(`REQ-03, REQ-05, REQ-09 : aucun défaut détectable, thème ${theme}`, async ({ page }) => {
    test.setTimeout(180_000);
    await start(page);
    await room(page);
    await ui(page, "mode.set", { mode: "advanced" });
    await ui(page, "theme.set", { theme });
    await expect(page.locator("html")).toHaveAttribute("data-theme", theme);
    // Un mur choisi : l'inspecteur montre ses champs.
    const walls = await read(page, "wall.list");
    await ui(page, "selection.set", { object_ids: [walls.walls[0].wall_id ?? walls.walls[0].id] });
    const found = [];
    for (const p of PANELS) {
      await ui(page, "ui.layout.set", { slots: { left: [], right: [p.id], bottom: [] } });
      await expect(page.locator(`[data-panel-id="${p.id}"] > *`).first()).toBeVisible();
      for (const v of await violations(page)) found.push(`${p.id} · ${v}`);
    }
    await page.keyboard.press("Control+,");
    await expect(page.locator("[data-prefs-modal] input, [data-prefs-modal] select").first()).toBeVisible();
    for (const v of await violations(page)) found.push(`preferences · ${v}`);
    await page.keyboard.press("Escape");
    await page.keyboard.press("Control+e");
    await expect(page.locator("[data-export-dialog]")).toBeVisible();
    for (const v of await violations(page)) found.push(`export · ${v}`);
    expect([...new Set(found)]).toEqual([]);
  });
}

// S24.13 : la petite pièce laisse le panneau Conformité presque vide ; un escalier trop court le
// remplit, et une règle dépliée montre son explication.
for (const theme of ["light", "dark"]) {
  test(`REQ-03, REQ-05 : panneau Conformité avec des points et une règle dépliée, thème ${theme}`, async ({ page }) => {
    await start(page);
    await room(page);
    await ui(page, "theme.set", { theme });
    const from_level_id = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels.active);
    const up = await ui(page, "level.create", { name: "R+1", kind: "storey", storey_height: 2700, floor_thickness: 220 });
    await ui(page, "stair.create", {
      from_level_id, to_level_id: up.level_id, shape: "straight", origin: [1000, 1500], direction_deg: 0, width: 900, going: 200,
    });
    await ui(page, "ui.layout.set", { slots: { left: [], right: ["checks"], bottom: [] } });
    await page.locator("[data-finding-explain]").first().click();
    await expect(page.locator("[data-rule-explain]").first()).toBeVisible();
    // Règles non évaluées dépliées (#570).
    for (const summary of await page.locator("[data-rules-list] summary").all()) await summary.click();
    await page.locator("[data-rules-list=not-evaluated] [data-rule-explain-toggle]").first().click();
    expect(await page.locator("[data-panel-id=checks]").innerText()).not.toMatch(RAW_KEY);
    expect(await violations(page)).toEqual([]);
  });
}

/** Deux logements : la petite pièce (séjour) et une pièce de moins de 9 m², chacun son lot. */
async function twoLots(page) {
  await room(page);
  const level_id = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels.active);
  await ui(page, "wall.create", { level_id, points: [[7000, 0], [9400, 0], [9400, 2800], [7000, 2800]], closed: true, thickness: 200 });
  const { rooms } = await read(page, "room.list");
  await ui(page, "room.update", { room_id: rooms[0].room_id, usage: "living" });
  for (const [i, r] of rooms.entries()) {
    const lot = await ui(page, "lot.create", { number: String(i + 1), kind: "dwelling" });
    await ui(page, "lot.assign_rooms", { lot_id: lot.lot_id, room_ids: [r.room_id] });
  }
}

/** Clés de traduction restées telles quelles dans un panneau. */
const RAW_KEY = /\b(panel|shares|lot|room|decency|checks|warning)-[a-z]+/;

// S05.8 : onglet Tantièmes rempli par le vrai cœur, coefficient changé au clavier.
for (const theme of ["light", "dark"]) {
  test(`S05.8 : onglet Tantièmes, thème ${theme}`, async ({ page }) => {
    await start(page);
    await twoLots(page);
    await ui(page, "mode.set", { mode: "advanced" });
    await ui(page, "theme.set", { theme });
    await ui(page, "ui.layout.set", { slots: { left: [], right: ["rooms"], bottom: [] } });
    await page.locator("[data-rooms-tab=shares]").click();
    await expect(page.locator("[data-shares-lot]")).toHaveCount(2);
    const shares = () => page.locator("[data-shares-value]").allTextContents();
    const before = (await shares()).map(Number);
    expect(before[0] + before[1]).toBe(1000);
    await page.locator("[data-shares-situation]").first().fill("2");
    await page.keyboard.press("Tab");
    await expect.poll(async () => Number((await shares())[0])).toBeGreaterThan(before[0]);
    const after = (await shares()).map(Number);
    expect(after[0] + after[1]).toBe(1000);
    expect(await page.locator("[data-panel-id=rooms]").innerText()).not.toMatch(RAW_KEY);
    expect(await violations(page)).toEqual([]);
  });
}

// Renommer une pièce depuis la liste : Échap et Entrée restent au champ, l'outil en cours garde
// sa place dans le plan (#812).
test("S24.7 : renommer une pièce ne quitte pas l'outil en cours", async ({ page }) => {
  await start(page);
  await room(page);
  await ui(page, "ui.layout.set", { slots: { left: [], right: ["rooms"], bottom: [] } });
  const tool = () => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.tool);
  await page.locator("[data-region=view], canvas").first().focus();
  await page.keyboard.press("p");
  await expect.poll(tool).toBe("door");
  const name = page.locator("[data-room-select]").first();
  const field = page.locator("[data-room-name-input]");
  await name.dblclick();
  await expect(field).toBeFocused();
  await page.keyboard.type("Autre");
  await page.keyboard.press("Escape");
  await expect(field).toHaveCount(0);
  await expect(name).toBeFocused();
  expect(await tool()).toBe("door");
  await name.dblclick();
  await expect(field).toBeFocused();
  await page.keyboard.type("Bureau");
  await page.keyboard.press("Enter");
  await expect(name).toHaveText("Bureau");
  await expect(field).toHaveCount(0);
  await expect(name).toBeFocused();
  expect(await tool()).toBe("door");
});

for (const theme of ["light", "dark"]) {
  test(`REQ-03, REQ-05 : écran d'accueil et assistant de nouveau projet, thème ${theme}`, async ({ page }) => {
    await open(page);
    await page.evaluate((v) => { document.documentElement.dataset.theme = v; }, theme);
    const found = [];
    await expect(page.locator("[data-home]")).toBeVisible();
    for (const v of await violations(page)) found.push(`accueil · ${v}`);
    await page.locator("[data-home-new]").click();
    await expect(page.locator("[data-newproject]")).toBeVisible();
    for (const v of await violations(page)) found.push(`assistant · ${v}`);
    expect(found).toEqual([]);
  });
}

// S05.4 : onglet Décence, un logement qui passe et un qui ne passe pas.
for (const theme of ["light", "dark"]) {
  test(`S05.4 : onglet Décence, thème ${theme}`, async ({ page }) => {
    await start(page);
    await twoLots(page);
    await ui(page, "mode.set", { mode: "advanced" });
    await ui(page, "theme.set", { theme });
    await ui(page, "ui.layout.set", { slots: { left: [], right: ["checks"], bottom: [] } });
    await page.locator("[data-checks-tab=decency]").click();
    await expect(page.locator("[data-decency-dwelling]")).toHaveCount(2);
    await expect(page.locator("[data-decency-ok=true]")).toHaveCount(1);
    await expect(page.locator("[data-decency-warning=rule_unverified]")).toHaveCount(0);
    await expect(page.locator("[data-decency-warning=local_rules_to_check]")).toBeVisible();
    await expect(page.locator("[data-decency-warning=individual_leases_not_covered]")).toBeVisible();
    expect(await page.locator("[data-panel-id=checks]").innerText()).not.toMatch(RAW_KEY);
    expect(await violations(page)).toEqual([]);
  });
}

test("REQ-09 : un bouton sans nom fait échouer le contrôle, qui le nomme", async ({ page }) => {
  await start(page);
  await page.evaluate(() => {
    const b = document.createElement("button");
    b.id = "bouton-sans-nom";
    document.querySelector("[data-region=files]").append(b);
  });
  const found = await violations(page);
  expect(found.some((v) => v.startsWith("button-name") && v.includes("#bouton-sans-nom"))).toBe(true);
});

test("REQ-01 : murs, porte, annulation et enregistrement au clavier seul", async ({ page }) => {
  await start(page);
  // Outil Mur dans la palette, puis la vue : départ, 4 m à droite, 3 m en bas, fin.
  await regionTo(page, "rail");
  await tabTo(page, "[data-tool=wall]");
  await page.keyboard.press("Enter");
  await regionTo(page, "view");
  await expect(page.locator("[data-view-hint]")).toBeVisible();
  const walls = async () => (await read(page, "wall.list")).walls;
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Space");
  const step = await page.evaluate(() => {
    const at = () => window.plancraft.backend.raw("ui_state").status.cursor;
    window.before = at();
    return at();
  });
  await page.keyboard.press("ArrowRight");
  const moved = await page.evaluate(() => window.plancraft.backend.raw("ui_state").status.cursor);
  const mm = moved[0] - step[0];
  expect(mm).toBeGreaterThan(0);
  await press(page, "ArrowRight", Math.round(4000 / mm) - 1);
  await page.keyboard.press("Space");
  await press(page, "ArrowDown", Math.round(3000 / mm));
  await page.keyboard.press("Space");
  await page.keyboard.press("Enter");
  expect(await walls()).toHaveLength(2);

  // Porte au milieu du deuxième mur.
  await regionTo(page, "rail");
  await tabTo(page, "[data-trade=openings]");
  await page.keyboard.press("Enter");
  await tabTo(page, "[data-tool=door]");
  await page.keyboard.press("Enter");
  await regionTo(page, "view");
  await press(page, "ArrowUp", Math.round(1500 / mm) + 1);
  await page.keyboard.press("Space");
  const doors = async () => (await read(page, "project.describe", { categories: ["door"] })).objects;
  expect(await doors()).toHaveLength(1);
  await page.keyboard.press("Control+z");
  expect(await doors()).toHaveLength(0);

  // Enregistrer sous, depuis la barre de fichiers.
  await page.evaluate(() => { window.showSaveFilePicker = undefined; });
  await regionTo(page, "files");
  await tabTo(page, "[data-file=save_as]");
  const [download] = await Promise.all([page.waitForEvent("download"), page.keyboard.press("Enter")]);
  expect(download.suggestedFilename()).toMatch(/\.plancraft$/);
});

test("REQ-02 : contour de focus d'au moins 2 px, contraste 3:1 avec le fond", async ({ page }) => {
  await start(page);
  await regionTo(page, "rail");
  const seen = [];
  for (let i = 0; i < 12; i += 1) {
    const f = await page.evaluate(() => {
      const el = document.activeElement;
      const lum = (c) => {
        const [r, g, b] = c.match(/[\d.]+/g).map(Number).map((v) => v / 255)
          .map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      let bg = el;
      while (bg && /rgba\(.*, 0\)|transparent/.test(getComputedStyle(bg).backgroundColor)) bg = bg.parentElement;
      const s = getComputedStyle(el);
      const [a, b] = [lum(s.outlineColor), lum(getComputedStyle(bg ?? document.body).backgroundColor)];
      return {
        name: el.dataset.tool ?? el.dataset.trade ?? el.tagName,
        style: s.outlineStyle,
        width: parseFloat(s.outlineWidth),
        contrast: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05),
      };
    });
    seen.push(f);
    await page.keyboard.press("Tab");
  }
  expect(seen.filter((f) => f.style !== "solid" || f.width < 2 || f.contrast < 3)).toEqual([]);
});

test("REQ-03, REQ-04 : outils nommés, état pressé, outil actif et erreur sans la couleur", async ({ page }) => {
  await start(page);
  await page.locator("[data-tool=wall]").click();
  const tools = await page.locator("[data-palette] button").evaluateAll((all) =>
    all.map((b) => ({ name: b.innerText.trim(), pressed: b.getAttribute("aria-pressed"), weight: getComputedStyle(b).fontWeight })),
  );
  expect(tools.length).toBeGreaterThan(0);
  expect(tools.filter((x) => !x.name || !["true", "false"].includes(x.pressed))).toEqual([]);
  // L'outil actif se distingue aussi par la graisse, donc en niveaux de gris.
  const [on, off] = [tools.filter((x) => x.pressed === "true"), tools.filter((x) => x.pressed === "false")];
  expect(on).toHaveLength(1);
  expect(off.some((x) => x.weight === on[0].weight)).toBe(false);
  const mark = await page.evaluate(() => {
    const p = document.createElement("p");
    p.className = "error";
    document.body.append(p);
    return getComputedStyle(p, "::before").content;
  });
  expect(mark).toContain("⚠");
});

test("REQ-06 : texte à 200 %, aucun libellé coupé, vue encore utilisable", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await start(page);
  await room(page);
  await page.locator("[data-tool=wall]").click();
  await page.addStyleTag({ content: ":root { font-size: 162.5% !important; }" });
  await page.evaluate(() => window.dispatchEvent(new Event("resize")));
  await page.waitForTimeout(300);
  const cut = await page.evaluate(() => {
    const out = [];
    const walker = document.createTreeWalker(document.querySelector(".web"), NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      if (!n.data.trim()) continue;
      const own = n.parentElement;
      if (getComputedStyle(own).visibility === "hidden" || own.closest("select, svg, [aria-hidden=true]")) continue;
      const range = document.createRange();
      range.selectNodeContents(n);
      const r = range.getBoundingClientRect();
      if (r.width === 0) continue;
      // Coupé : dépasse un ancêtre qui cache le débordement avant d'en trouver un qui défile.
      let [x, y] = [true, true];
      for (let p = own; p && (x || y); p = p.parentElement) {
        const s = getComputedStyle(p);
        const b = p.getBoundingClientRect();
        if (/auto|scroll/.test(s.overflowX)) x = false;
        if (/auto|scroll/.test(s.overflowY)) y = false;
        const hidden = (v) => /hidden|clip/.test(v);
        if ((x && hidden(s.overflowX) && (r.right > b.right + 2 || r.left < b.left - 2)) ||
            (y && hidden(s.overflowY) && (r.bottom > b.bottom + 2 || r.top < b.top - 2))) {
          out.push(`${n.data.trim().slice(0, 40)} · ${p.className || p.tagName}`);
          break;
        }
      }
    }
    return out;
  });
  expect(cut).toEqual([]);
  const view = await page.locator("canvas[tabindex]").boundingBox();
  expect(view.width).toBeGreaterThan(300);
  expect(view.height).toBeGreaterThan(200);
});

test("REQ-07 : mouvement réduit, transitions à zéro", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await start(page);
  const d = await page.evaluate(() => {
    const p = document.createElement("p");
    p.style.cssText = "transition: opacity 2s; animation: x 2s infinite";
    document.body.append(p);
    const s = getComputedStyle(p);
    return [s.transitionDuration, s.animationDuration];
  });
  expect(d.map(parseFloat)).toEqual([0, 0]);
});

test("REQ-08 : arbre des objets au clavier, choisi dans la vue et l'inspecteur", async ({ page }) => {
  await start(page);
  await room(page);
  await ui(page, "ui.layout.set", { slots: { left: [], right: ["outline", "inspector"], bottom: [] } });
  await expect(page.locator("[data-outline-tree]")).toBeVisible();
  await regionTo(page, "side");
  await tabTo(page, "[data-outline-tree]");
  // Murs et structure, Murs, premier mur : une flèche pour déplier, une pour descendre.
  for (let i = 0; i < 4; i++) await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  const chosen = page.locator("[data-outline-tree] [aria-selected=true]");
  await expect(chosen).toHaveCount(1);
  await expect(chosen).toContainText("Mur");
  await expect(chosen).toHaveAttribute("aria-level", "3");
  expect((await read(page, "selection.get")).object_ids).toEqual([await chosen.getAttribute("data-object")]);
  await page.locator("[data-panel-tab=inspector] .pick").click();
  await expect(page.locator(".inspector [data-field]").first()).toBeVisible();
  await page.locator("[data-panel-tab=outline] .pick").click();
  await page.locator("[data-outline-tree]").focus();
  // Maj+Entrée ajoute, la recherche réduit l'arbre.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Shift+Enter");
  await expect(chosen).toHaveCount(2);
  await page.locator("[data-outline-search]").fill("porte");
  await expect(page.locator("[data-outline-tree] [data-object]")).toHaveCount(1);
});

test("S14.9/REQ-04 : la lettre affichée par la palette choisit l'outil, sauf pendant une saisie", async ({ page }) => {
  await start(page);
  const active = page.locator("[data-tool].active");
  await page.locator("canvas").first().click({ position: { x: 200, y: 200 } });
  // Raccourcis lus dans la palette, sans liste dans l'essai.
  const shortcuts = await page.evaluate(() =>
    window.plancraft.backend.raw("ui_state").status.palette.flatMap((t) => t.tools).filter((t) => t.shortcut).map((t) => [t.id, t.shortcut]),
  );
  expect(shortcuts.length).toBeGreaterThan(3);
  const current = () => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.command_bar?.tool);
  for (const [id, key] of shortcuts) {
    await page.keyboard.press("Escape");
    await page.keyboard.press(key.toLowerCase());
    await expect.poll(current).toBe(id);
  }
  await expect(active).toHaveCount(1);

  // Une lettre tapée dans un champ, ou derrière une boîte modale, ne change pas d'outil.
  await page.keyboard.press("Escape");
  await page.keyboard.press("m");
  await expect.poll(current).toBe("wall");
  await page.evaluate(() => {
    const field = document.createElement("input");
    field.id = "champ";
    document.querySelector("[data-region=files]").append(field);
    field.focus();
  });
  await page.keyboard.press("p");
  await expect(page.locator("#champ")).toHaveValue("p");
  expect(await current()).toBe("wall");
  await page.locator("#champ").evaluate((e) => e.remove());
  await page.keyboard.press("Control+,");
  await expect(page.locator("[data-prefs-modal]")).toBeVisible();
  await page.keyboard.press("p");
  expect(await current()).toBe("wall");
});
