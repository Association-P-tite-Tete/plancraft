// Tablette (S14.15) : éventail d'outils, stylet et doigts dans la page, cibles de 44 px. Les
// contacts sont des évènements de pointeur fabriqués : seul moyen commun aux trois navigateurs de
// donner le type (stylet, doigt) et la largeur du contact.
import { expect, test } from "@playwright/test";
import { readFileSync } from "node:fs";
import { drawn } from "./helpers/plan.js";

const HOUSE = readFileSync(new URL("../../../assets/samples/maison-de-ville.plancraft", import.meta.url));

test.use({ viewport: { width: 1180, height: 820 } });

const call = (page, name, args = {}) =>
  page.evaluate(([n, a]) => JSON.parse(window.plancraft.app.call(n, JSON.stringify(a))), [name, args]);
const execute = (page, name, input = {}) => call(page, "web_execute", { name, input });
const doc = (page) => page.evaluate(() => window.plancraft.doc());
const walls = async (page) => (await execute(page, "wall.list", { doc: await doc(page) })).walls;

async function open(page) {
  await page.addInitScript(() => {
    // Écran tactile : pointeur principal grossier, ce que les navigateurs d'essai n'annoncent pas.
    const real = window.matchMedia.bind(window);
    window.matchMedia = (q) =>
      q === "(pointer: coarse)" ? { matches: true, addEventListener() {}, removeEventListener() {} } : real(q);
    // Un pointeur fabriqué ne se capture pas.
    Element.prototype.setPointerCapture = () => {};
  });
  await page.goto("/");
  await page.locator('[data-file="new"]').click();
  await expect(page.locator('[data-form="tablet"]')).toBeVisible();
}

/** Évènement de pointeur `type` au point `at`, en pixels CSS de la vue. */
function touch(page, type, at, { pointerType = "touch", id = 1, width = 30, button = 0, buttons = 1, primary = id === 1 } = {}) {
  return page.evaluate(
    ([type, at, pointerType, id, width, button, buttons, primary]) => {
      const c = document.querySelector("main canvas");
      const r = c.getBoundingClientRect();
      c.dispatchEvent(
        new PointerEvent(type, {
          bubbles: true,
          pointerId: id,
          pointerType,
          isPrimary: primary,
          clientX: r.x + at[0],
          clientY: r.y + at[1],
          width,
          height: width,
          button: type === "pointermove" ? -1 : button,
          buttons: type === "pointerup" ? 0 : buttons,
        }),
      );
    },
    [type, at, pointerType, id, width, button, buttons, primary],
  );
}

async function tap(page, at, options) {
  await touch(page, "pointerdown", at, options);
  await touch(page, "pointerup", at, options);
}

async function stroke(page, a, b, options) {
  await touch(page, "pointerdown", a, options);
  for (const t of [0.2, 0.6, 1]) {
    await touch(page, "pointermove", [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], options);
  }
  await touch(page, "pointerup", b, options);
}

/** La zone de dessin ne change plus de taille : un trait ne doit pas commencer pendant qu'elle bouge. */
async function settled(page) {
  const size = () =>
    page.evaluate(async () => {
      const out = [];
      for (let i = 0; i < 10; i += 1) {
        const r = document.querySelector("canvas").getBoundingClientRect();
        out.push([r.x, r.y, r.width, r.height].join());
        await new Promise(requestAnimationFrame);
      }
      return new Set(out).size;
    });
  await expect.poll(size).toBe(1);
}

/** Centre, en pixels CSS, de la pastille `kind` (`hub`, `trade`, `tool`, `corner`), `id` au besoin. */
async function pill(page, kind, id) {
  const fan = await call(page, "web_fan");
  const dpr = await page.evaluate(() => window.devicePixelRatio);
  const found = fan.find((i) => i.target.kind === kind && (id === undefined || i.target.id === id));
  expect(found, `${kind} ${id ?? ""} dans ${JSON.stringify(fan.map((i) => i.target))}`).toBeTruthy();
  return found.at.map((v) => v / dpr);
}

test("S14.15 : éventail, trait au stylet, vue déplacée d'un doigt", async ({ page }) => {
  await open(page);
  await tap(page, await pill(page, "hub"));
  const trades = (await call(page, "web_fan")).filter((i) => i.target.kind === "trade");
  expect(trades.length).toBeGreaterThanOrEqual(8);
  await tap(page, await pill(page, "trade", "structure"));
  await drawn(page, async () => tap(page, await pill(page, "tool", "partition")));
  expect((await call(page, "ui_state")).status.command_bar?.tool).toBe("partition");
  const pen = { pointerType: "pen", width: 1 };
  await drawn(page, () => stroke(page, [200, 200], [500, 200], pen));
  expect(await walls(page)).toHaveLength(1);
  // Stylet vu : le doigt déplace la vue, la paume est ignorée pendant le trait suivant.
  const view = async () => (await execute(page, "view.get", { doc: await doc(page), view_id: "plan" })).visible;
  const before = await view();
  await drawn(page, () => stroke(page, [300, 400], [400, 430]));
  const after = await view();
  expect(after[0]).toBeLessThan(before[0]);
  expect(after[1]).toBeGreaterThan(before[1]);
  await touch(page, "pointerdown", [200, 420], pen);
  await touch(page, "pointermove", [300, 420], pen);
  await touch(page, "pointerdown", [450, 520], { id: 9, width: 113 });
  await touch(page, "pointermove", [500, 420], pen);
  await touch(page, "pointerup", [500, 420], pen);
  await touch(page, "pointerup", [450, 520], { id: 9, width: 113 });
  expect(await walls(page)).toHaveLength(2);
});

test("S14.15/REQ-08 : sans stylet, un doigt dessine et deux doigts zooment", async ({ page }) => {
  await open(page);
  await call(page, "ui_set_tool", { name: "partition" });
  await stroke(page, [200, 200], [500, 200]);
  expect(await walls(page)).toHaveLength(1);
  const width = async () => {
    const [x0, , x1] = (await execute(page, "view.get", { doc: await doc(page), view_id: "plan" })).visible;
    return x1 - x0;
  };
  const before = await width();
  await touch(page, "pointerdown", [300, 300]);
  await touch(page, "pointerdown", [400, 300], { id: 2 });
  await touch(page, "pointermove", [250, 300]);
  await drawn(page, () => touch(page, "pointermove", [450, 300], { id: 2 }));
  await touch(page, "pointerup", [250, 300]);
  await touch(page, "pointerup", [450, 300], { id: 2 });
  expect(before / (await width())).toBeCloseTo(2, 1);
  expect(await walls(page)).toHaveLength(1);
});

test("S14.15/REQ-02 : appui long sur la pastille, coin gardé après rechargement", async ({ page }) => {
  await open(page);
  const hub = await pill(page, "hub");
  await touch(page, "pointerdown", hub);
  await expect.poll(async () => (await call(page, "web_fan")).length).toBe(4);
  await touch(page, "pointerup", hub);
  await tap(page, await pill(page, "corner", "bottom_right"));
  expect((await pill(page, "hub"))[0]).toBeGreaterThan(hub[0] + 200);
  await page.reload();
  await expect(page.locator('[data-form="tablet"]')).toBeVisible();
  expect(await execute(page, "ui.layout.get")).toMatchObject({ fan_corner: "bottom_right", form: "tablet" });
});

test("S14.15 : la barre garde sa hauteur d'un outil à l'autre, la vue ne bouge pas", async ({ page }) => {
  await open(page);
  for (const [width, height] of [[1180, 820], [820, 1180], [600, 880]]) {
    await page.setViewportSize({ width, height });
    const heights = [];
    for (const name of ["select", "partition", "slab", "sketch", "door", "select"]) {
      await call(page, "ui_set_tool", { name });
      await page.evaluate(() => window.plancraft.backend.changed());
      await expect(page.locator("section.commandbar [data-active-tool]")).toHaveCount(name === "select" ? 0 : 1);
      heights.push((await page.locator("main").boundingBox()).height);
    }
    expect(new Set(heights).size, `${width} × ${height} : ${heights}`).toBe(1);
  }
});

test("S14.15 : appui long dans la vue, menu contextuel de l'objet choisi", async ({ page }) => {
  await open(page);
  await call(page, "ui_set_tool", { name: "partition" });
  await stroke(page, [200, 200], [500, 200]);
  await call(page, "ui_set_tool", { name: "select" });
  await tap(page, [350, 200]);
  await touch(page, "pointerdown", [350, 200]);
  await expect(page.locator("[data-context-away]")).toBeVisible();
  await touch(page, "pointerup", [350, 200]);
  await expect(page.locator("[data-context-away]")).toBeVisible();
});

test("S14.15/REQ-06 : la paume posée longtemps n'ouvre aucun menu", async ({ page }) => {
  await open(page);
  const pen = { pointerType: "pen", width: 1, id: 5, primary: true };
  await call(page, "ui_set_tool", { name: "partition" });
  await stroke(page, [200, 200], [500, 200], pen);
  await call(page, "ui_set_tool", { name: "select" });
  await tap(page, [350, 200], pen);
  await touch(page, "pointerdown", [600, 450], { width: 120 });
  await touch(page, "pointerdown", [350, 200], pen);
  // Le stylet ouvre son menu après 600 ms, la paume posée avant lui n'a rien ouvert.
  await expect(page.locator("[data-context-away]")).toBeVisible();
  await touch(page, "pointerup", [350, 200], pen);
  await touch(page, "pointerup", [600, 450], { width: 120 });
  await page.keyboard.press("Escape");
  await expect(page.locator("[data-context-away]")).toHaveCount(0);
  await touch(page, "pointerdown", [600, 450], { width: 120 });
  await page.waitForTimeout(900);
  await expect(page.locator("[data-context-away]")).toHaveCount(0);
});

test("S14.15 : points posés au doigt, bouton Terminer", async ({ page }) => {
  await open(page);
  await call(page, "ui_set_tool", { name: "partition" });
  await page.evaluate(() => window.plancraft.backend.changed());
  await expect(page.locator("[data-finish]")).toHaveCount(0);
  for (const at of [[200, 200], [500, 200], [500, 400]]) await tap(page, at);
  await page.locator("[data-finish]").click();
  await expect.poll(async () => (await walls(page)).length).toBe(2);
  await expect(page.locator("[data-finish]")).toHaveCount(0);
});

/** Le milieu de l'élément est à l'écran et rien ne le recouvre : `click()` défile, un doigt non. */
const reachable = (page, selector) =>
  page.evaluate((q) => {
    const element = document.querySelector(q);
    if (!element) return false;
    const r = element.getBoundingClientRect();
    return element.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
  }, selector);

/** L'élément entier est dans la bande qui défile. */
const whole = (page, selector) =>
  page.evaluate((q) => {
    const element = document.querySelector(q);
    const [r, band] = [element, element.closest(".flow")].map((e) => e.getBoundingClientRect());
    return r.left >= band.left - 1 && r.right <= band.right + 1;
  }, selector);

test("S14.15 : Terminer reste sous le doigt sans défiler", async ({ page }) => {
  await open(page);
  for (const [width, height] of [[1440, 900], [1280, 800], [1180, 820], [1024, 768], [820, 1180], [600, 880]]) {
    await page.setViewportSize({ width, height });
    for (const name of ["wall", "partition", "slab"]) {
      await call(page, "ui_set_tool", { name });
      for (const at of [[80, 200], [200, 200]]) await tap(page, at);
      await page.evaluate(() => window.plancraft.backend.changed());
      const size = `${name}, ${width} × ${height}`;
      await expect.poll(() => reachable(page, "[data-finish]"), size).toBe(true);
      // Vue étroite : la palette tient lieu de « Quitter l'outil ».
      if (width > 600) expect(await reachable(page, ".leave"), size).toBe(true);
      await call(page, "ui_set_tool", { name: "select" });
    }
  }
});

test("S14.15 : le bouton et la gomme du stylet ne dessinent pas", async ({ page }) => {
  await open(page);
  await call(page, "ui_set_tool", { name: "partition" });
  for (const [button, buttons] of [[2, 2], [5, 32]]) {
    await stroke(page, [200, 200], [500, 200], { pointerType: "pen", width: 1, button, buttons });
  }
  expect(await walls(page)).toHaveLength(0);
  // Fin de contact perdue : le survol qui suit abandonne le trait.
  const pen = { pointerType: "pen", width: 1 };
  await touch(page, "pointerdown", [200, 300], pen);
  await touch(page, "pointermove", [400, 300], pen);
  await touch(page, "pointermove", [420, 300], { ...pen, buttons: 0 });
  expect(await walls(page)).toHaveLength(0);
  await stroke(page, [200, 300], [500, 300], pen);
  expect(await walls(page)).toHaveLength(1);
});

test("S14.15 : clavier à l'écran, la tablette reste une tablette", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    for (const [side, v] of [["innerWidth", 1180], ["innerHeight", 420]]) Object.defineProperty(window, side, { value: v });
    window.dispatchEvent(new Event("resize"));
  });
  await page.waitForTimeout(200);
  await expect(page.locator('[data-form="tablet"]')).toBeVisible();
});

test("S14.15/REQ-07 : aucune cible sous 44 px, rail en liste au clavier", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page);
  await page.evaluate((bytes) => {
    const p = window.plancraft;
    p.app.putFile("/maison.plancraft", new Uint8Array(bytes));
    p.app.call("web_open", JSON.stringify({ path: "/maison.plancraft" }));
    p.backend.changed();
  }, [...HOUSE]);
  const small = () =>
    page.evaluate(() =>
      [...document.querySelectorAll('a[href], button, select, summary, input, textarea, [role="button"], [role="treeitem"]')]
        .map((e) => (["checkbox", "radio"].includes(e.type) ? (e.closest("label") ?? e) : e))
        .filter((e) => e.checkVisibility({ visibilityProperty: true }) && !e.closest(".rail:not(:focus-within)"))
        .map((e) => [e.outerHTML.slice(0, 160), e.getBoundingClientRect()])
        .filter(([, r]) => r.width > 1 && (r.width < 43.9 || r.height < 43.9))
        .map(([html, r]) => `${Math.round(r.width)} × ${Math.round(r.height)} ${html}`),
    );
  const check = async (name) => expect.soft([...new Set(await small())], name).toEqual([]);
  const tabs = page.locator('[data-region="side"] .pick[role="tab"]');
  await expect(tabs.nth(1)).toBeVisible();
  for (let i = 0; i < (await tabs.count()); i += 1) {
    await tabs.nth(i).click();
    await check(await tabs.nth(i).textContent());
  }
  // Barre de commande : réglages des outils, puis d'un objet choisi.
  for (const tool of ["wall", "door", "outlet", "stairs"]) {
    await call(page, "ui_set_tool", { name: tool });
    await page.evaluate(() => window.plancraft.backend.changed());
    await expect(page.locator('[data-region="commandbar"] button').first()).toBeVisible();
    await check(tool);
  }
  await page.keyboard.press("Control+,");
  await expect(page.locator("[data-prefs-modal]")).toBeVisible();
  await check("préférences");
  await page.locator("[data-prefs-modal] .close").click();
  const rail = page.locator('[data-region="rail"]');
  expect((await rail.boundingBox()).width).toBeLessThan(2);
  await rail.locator("button").first().focus();
  expect((await rail.boundingBox()).width).toBeGreaterThan(200);
  await check("rail");
});

test("S14.16 : croquis au stylet, proposition, longueur corrigée, Valider et Refaire", async ({ page }) => {
  await open(page);
  await call(page, "ui_set_tool", { name: "sketch" });
  const pen = { pointerType: "pen", width: 1 };
  await drawn(page, () => stroke(page, [200, 200], [500, 206], pen));
  const length = page.locator("[data-length] input");
  await expect(length).toBeVisible();
  await expect(page.locator("[data-gesture-hint]")).toHaveText(/validez/i);
  expect(await walls(page)).toHaveLength(0);
  await page.locator("[data-redo]").click();
  await expect(length).toHaveCount(0);
  expect(await walls(page)).toHaveLength(0);
  await drawn(page, () => stroke(page, [200, 200], [500, 206], pen));
  await length.fill("257 cm");
  await page.locator("[data-accept]").click();
  await expect(length).toHaveCount(0);
  const [wall] = await walls(page);
  expect(wall.end[0] - wall.start[0]).toBeCloseTo(2570, 3);
  expect(wall.end[1]).toBeCloseTo(wall.start[1], 6);
});

test("S14.16 : Valider, Refaire et l'aimant restent sous le doigt", async ({ page }) => {
  await open(page);
  await call(page, "ui_set_tool", { name: "sketch" });
  const magnet = page.locator("[data-angles]");
  for (const [width, height] of [[1440, 900], [1280, 800], [1180, 820], [1024, 768], [820, 1180], [768, 1024], [960, 600], [600, 880]]) {
    // Vue redessinée à sa taille avant le trait.
    await drawn(page, () => page.setViewportSize({ width, height }));
    await settled(page);
    const size = `${width} × ${height}`;
    await expect.poll(() => reachable(page, "[data-angles]"), size).toBe(true);
    await drawn(page, () => stroke(page, [80, 150], [260, 152]));
    for (const button of ["[data-accept]", "[data-redo]", "[data-angles]", "[data-length] input"]) {
      await expect.poll(() => reachable(page, button), `${button}, ${size}`).toBe(true);
    }
    expect(await whole(page, "[data-length] input"), `longueur entière, ${size}`).toBe(true);
    await page.locator("[data-redo]").click();
  }
  // Coupé, le trait garde son angle ; F10 rend le même réglage.
  await expect(magnet).toHaveAttribute("aria-pressed", "true");
  await magnet.click();
  await expect(magnet).toHaveAttribute("aria-pressed", "false");
  await drawn(page, () => stroke(page, [80, 200], [260, 232]));
  await page.locator("[data-accept]").click();
  const [wall] = await walls(page);
  const angle = (Math.atan2(wall.end[1] - wall.start[1], wall.end[0] - wall.start[0]) * 180) / Math.PI;
  expect(Math.abs(angle)).toBeCloseTo(10.1, 0);
});
