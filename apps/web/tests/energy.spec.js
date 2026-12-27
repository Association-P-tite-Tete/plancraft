// S24.20 : chauffage, ventilation et thermique à la souris dans le navigateur : poses, inspecteur
// et panneau Énergie (Playwright).
import { test, expect } from "@playwright/test";

const execute = (page, name, input = {}) =>
  page.evaluate(
    ([n, i]) => {
      const p = window.plancraft;
      return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: n, input: { doc: p.doc(), ...i } })));
    },
    [name, input],
  );

/** Fenêtre neuve à volet, Uw et Sw trop forts : une ligne à deux écarts. */
async function twoGaps(page, wall_id) {
  await execute(page, "project.set_info", { site_address: { postal_code: "21000", city: "Ville" } });
  const { opening_id } = await execute(page, "window.place", {
    wall_id, offset: 500, width: 1000, height: 1200, kind: "double", sill: 900,
    shutter: { kind: "roller", box: "outside", box_height: 200 },
  });
  await execute(page, "opening.set_thermal", { opening_ids: [opening_id], uw: 2.6, sw: 0.65 });
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "fit" }));
  await page.locator("[data-energy-tab=thermal]").click();
  const state = page.locator(`[data-energy-row="${opening_id}"] [data-energy-state]`);
  await expect(state).toHaveAttribute("data-energy-state", "gap");
  await expect(state.locator("[data-energy-says]")).toContainText(/Uw .*Sw /);
}

/** Aucun texte d'une ligne ne sort de sa ligne ni de sa colonne, de 320 à 1 200 px. */
async function notCut(page) {
  for (const px of [320, 480, 639, 640, 700, 800, 900, 1200]) {
    await page.locator("section.energy").evaluate((e, w) => (e.style.width = `${w}px`), px);
    await expect
      .poll(() =>
        page.locator("section.energy").evaluate((e) =>
          [...e.querySelectorAll("[data-energy-row]")].flatMap((b) => {
            const line = b.closest(".row").getBoundingClientRect();
            const texts = [...b.querySelectorAll(":scope > span")];
            const over = texts.filter((s) => {
              const r = s.getBoundingClientRect();
              return r.top < line.top - 1 || r.bottom > line.bottom + 1 || s.scrollWidth > s.clientWidth + 1;
            });
            return over.map((s) => s.textContent.trim());
          }),
        ),
        { message: `texte coupé à ${px} px` },
      )
      .toEqual([]);
  }
  await page.locator("section.energy").evaluate((e) => (e.style.width = ""));
}

/** À 320 px, une ligne courte ne garde pas la hauteur de la plus longue : blanc sous le texte. */
async function noBlank(page) {
  await page.locator("section.energy").evaluate((e) => (e.style.width = "320px"));
  const blanks = () =>
    page.locator("section.energy").evaluate((e) =>
      [...e.querySelectorAll("[data-energy-row]")].map((b) => {
        const line = b.closest(".row").getBoundingClientRect();
        const texts = [...b.querySelectorAll(":scope > span")].map((s) => s.getBoundingClientRect());
        return Math.round(line.height - (Math.max(...texts.map((r) => r.bottom)) - Math.min(...texts.map((r) => r.top))));
      }),
    );
  await expect.poll(async () => Math.max(...(await blanks())), { message: "blanc dans une ligne à 320 px" }).toBeLessThanOrEqual(48);
  await page.locator("section.energy").evaluate((e) => (e.style.width = ""));
}

/** Élargir ou rétrécir le panneau garde la même ligne en haut de la liste (#742). */
async function sameRow(page) {
  const section = page.locator("section.energy");
  const list = section.locator(".viewport");
  const first = () =>
    list.evaluate((v) => {
      const top = v.getBoundingClientRect().top;
      const rows = [...v.querySelectorAll(".row")];
      return Number(rows.find((r) => r.getBoundingClientRect().bottom > top + 0.5)?.dataset.index);
    });
  const heights = () => list.evaluate((v) => v.querySelector(".spacer").clientHeight);
  const wide = (px) => section.evaluate((e, w) => (e.style.width = `${w}px`), px);
  await list.evaluate((v) => (v.style.maxHeight = "60px"));
  await wide(1200);
  await expect.poll(first).toBe(0);
  const low = await heights();
  await wide(320);
  // Les lignes grandissent après la mesure des textes : la hauteur se lit une fois stable.
  let tall = low;
  await expect
    .poll(async () => {
      const before = tall;
      tall = await heights();
      return tall > low && tall === before;
    })
    .toBe(true);
  await list.evaluate((v) => {
    const row = v.querySelector('.row[data-index="3"]');
    v.scrollTop = row.offsetTop + 10;
  });
  await expect.poll(first).toBe(3);
  await wide(1200);
  await expect.poll(heights).toBeLessThan(tall);
  await expect.poll(first, { message: "première ligne après élargissement" }).toBe(3);
  await wide(320);
  await expect.poll(heights).toBe(tall);
  await expect.poll(first, { message: "première ligne après rétrécissement" }).toBe(3);
  await wide(1200);
  await list.evaluate((v) => (v.style.maxHeight = ""));
  await section.evaluate((e) => (e.style.width = ""));
}

test("S24.20 : radiateur, bouche, Uw d'une fenêtre et panneau Énergie", async ({ page }) => {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.locator("[data-file=new]").click();
  const levels = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels);
  const { wall_ids } = await execute(page, "wall.create", {
    level_id: levels.active, thickness: 200, closed: true, points: [[0, 0], [5000, 0], [5000, 4000], [0, 4000]],
  });
  const { opening_id } = await execute(page, "window.place", {
    wall_id: wall_ids[0], offset: 3000, width: 1200, height: 1350, kind: "double", sill: 900,
  });
  const [room] = (await execute(page, "room.list")).rooms;
  await execute(page, "room.update", { room_id: room.room_id, name: "Cuisine", usage: "kitchen" });
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "fit" }));

  const view = page.locator("canvas[tabindex]");
  const at = async (x, y) => {
    const v = await execute(page, "view.get", { view_id: "plan" });
    const box = await view.boundingBox();
    const [a, b, c, d] = v.visible;
    return { x: ((x - a) / (c - a)) * box.width, y: ((d - y) / (d - b)) * box.height };
  };

  // REQ-01 à REQ-03 : outils du rail, pose sur un mur et au plafond, refus hors d'un mur.
  await page.locator("[data-trade=hvac]").click();
  await expect(page.locator("button[data-tool^=hvac-]")).toHaveCount(9);
  await page.locator("button[data-tool=hvac-radiator]").click();
  await view.click({ position: await at(2500, 2000) });
  expect((await execute(page, "hvac.list")).equipment).toEqual([]);
  await view.click({ position: await at(1200, 0) });
  await page.locator("button[data-tool=hvac-extract-vent]").click();
  await view.click({ position: await at(2500, 2000) });
  const { equipment } = await execute(page, "hvac.list");
  expect(equipment.map((e) => [e.type, e.mount])).toEqual([["radiator", "wall"], ["extract_vent", "ceiling"]]);
  expect(equipment[0].wall_id).toBe(wall_ids[0]);

  // REQ-06 : Uw de la fenêtre choisie, depuis l'inspecteur.
  await page.evaluate(() => window.plancraft.backend.call("ui_set_tool", { name: "select" }));
  await page.evaluate(
    (id) => window.plancraft.backend.call("ui_call", { command: "selection.set", args: { object_ids: [id] } }),
    opening_id,
  );
  await page.locator("[data-panel-tab=inspector] .pick").click();
  const uw = page.locator('[data-field="opening.set_thermal/uw"] input');
  await uw.fill("1.3");
  await uw.press("Enter");
  await uw.blur();

  // REQ-09, REQ-10, REQ-12 : les deux tableaux se remplissent.
  await page.locator("[data-panels-menu]").first().click();
  await page.locator("[data-panel-open=energy]").click();
  const row = (id) => page.locator(`[data-energy-row="${id}"]`);
  await expect(row(opening_id).locator("[data-energy-u]")).toHaveText("1,30");
  await page.locator("[data-energy-tab=ventilation]").click();
  const kitchen = row(room.room_id);
  await expect(kitchen.locator("[data-energy-state]")).toHaveAttribute("data-energy-state", "gap");
  // Panneau étroit, à droite : la règle et son statut restent dans le cadre, sous l'écart.
  for (const part of ["rule", "badge"]) await expect(kitchen.locator(`[data-energy-${part}]`)).toBeInViewport({ ratio: 0.95 });
  // Sans lot, l'avertissement n'en nomme aucun.
  await expect(page.locator("[data-energy-note=ventilation_no_main_room]")).toHaveText(/^Aucune pièce principale/);

  // Rien n'est coupé, quelle que soit la largeur du panneau, avec deux écarts sur une ligne.
  await twoGaps(page, wall_ids[0]);
  await notCut(page);
  await noBlank(page);

  // REQ-11 : un clic choisit la pièce.
  await page.locator("[data-energy-tab=thermal]").click();
  await page.screenshot({ path: "test-results/energy-thermal.png" });
  await page.locator("[data-energy-tab=ventilation]").click();
  await page.screenshot({ path: process.env.SHOT ?? "test-results/energy.png" });
  await kitchen.click();
  await expect
    .poll(async () => (await execute(page, "selection.get")).object_ids ?? (await execute(page, "selection.get")).selection.map((s) => s.id))
    .toEqual([room.room_id]);
  expect(errors).toEqual([]);
});

test("S24.20 : en anglais, « 1,3 » reste 1,3 et rien n'est coupé", async ({ browser, baseURL }) => {
  const context = await browser.newContext({ locale: "en-US", baseURL });
  const page = await context.newPage();
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.evaluate(() => window.plancraft.backend.call("ui_create_project", { answers: { name: "House", country: "GB" } }));
  await execute(page, "project.set_locale", { jurisdiction: "FR", doc_language: "en", locale: "en" });
  const levels = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels);
  const { wall_ids } = await execute(page, "wall.create", {
    level_id: levels.active, thickness: 200, closed: true, points: [[0, 0], [5000, 0], [5000, 4000], [0, 4000]],
  });
  const { opening_id } = await execute(page, "window.place", {
    wall_id: wall_ids[0], offset: 3000, width: 1200, height: 1350, kind: "double", sill: 900,
  });
  await page.evaluate(
    (id) => window.plancraft.backend.call("ui_call", { command: "selection.set", args: { object_ids: [id] } }),
    opening_id,
  );
  await page.locator("[data-panel-tab=inspector] .pick").click();
  const uw = page.locator('[data-field="opening.set_thermal/uw"] input');
  await uw.click();
  await page.keyboard.type("1,3");
  await uw.press("Enter");
  await expect(uw).toHaveValue("1.3");
  await page.locator("[data-panels-menu]").first().click();
  await page.locator("[data-panel-open=energy]").click();
  await expect(page.locator(`[data-energy-row="${opening_id}"] [data-energy-u]`)).toHaveText("1.30");
  await twoGaps(page, wall_ids[0]);
  await notCut(page);
  await noBlank(page);
  await sameRow(page);
  await context.close();
});
