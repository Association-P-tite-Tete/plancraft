// #610, #603 : la cuisine et les outils à réglages, à la souris, dans le navigateur (Playwright).
import { test, expect } from "@playwright/test";
import { planFrame } from "./helpers/plan.js";

const ui = (page, command, args = {}) =>
  page.evaluate(([c, a]) => window.plancraft.backend.call("ui_call", { command: c, args: a }), [command, args]);

/** Pièce de 5 × 4 m cadrée, métier `trade` ouvert ; rend le clic à un point du projet (mm). */
async function room(page, trade) {
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.locator("[data-file=new]").click();
  await page.evaluate(async () => {
    const b = window.plancraft.backend;
    await b.call("ui_set_mode", { mode: "advanced" });
    const level_id = b.raw("ui_state").levels.active;
    const args = { level_id, points: [[0, 0], [5000, 0], [5000, 4000], [0, 4000]], thickness: 200, closed: true };
    await b.call("ui_call", { command: "wall.create", args });
    await b.call("ui_action", { name: "fit" });
  });
  await page.locator(`[data-trade=${trade}]`).click();
  return async (point, modifiers = []) => {
    const at = (await planFrame(page)).at(point);
    for (const k of modifiers) await page.keyboard.down(k);
    await page.mouse.click(...at);
    for (const k of modifiers) await page.keyboard.up(k);
  };
}
const field = (page, name) => page.locator(`.commandbar [data-field=${name}]`);

test("#610 : trois meubles, un plan continu, un évier, une plaque et un four à la souris", async ({ page }) => {
  const click = await room(page, "kitchen_bath");
  await page.locator(".palette [data-tool=cabinet]").click();
  // Largeur choisie avant la pose, dans l'unité du projet.
  await field(page, "width_mm").locator("input").fill("90 cm");
  await field(page, "width_mm").locator("input").press("Enter");
  for (const x of [1000, 1900, 2800]) await click([x, 400]);
  await expect.poll(async () => (await ui(page, "kitchen.list")).cabinets.map((c) => c.width)).toEqual([900, 900, 900]);

  await page.locator(".palette [data-tool=worktop]").click();
  await click([1000, 400]);
  await click([1900, 400], ["Shift"]);
  await click([2800, 400], ["Shift"]);
  await page.locator("[data-apply]").click();
  await expect.poll(async () => (await ui(page, "kitchen.list")).worktops.map((w) => w.cabinet_ids.length)).toEqual([3]);

  await page.locator(".palette [data-tool=kitchen]").click();
  for (const [kind, label, x] of [["hob", "Plaque de cuisson", 1000], ["sink", "Évier", 2800], ["oven", "Four", 1000]]) {
    await field(page, "kind").locator("select").selectOption({ label });
    await click([x, 400]);
    await expect.poll(async () => (await ui(page, "kitchen.list")).appliances.map((a) => a.kind)).toContain(kind);
  }
  const { appliances, worktops, cabinets } = await ui(page, "kitchen.list");
  expect(appliances.map((a) => Boolean(a.worktop_id))).toEqual([true, true, false]);
  expect(cabinets.map((c) => c.cabinet_id ?? c.id)).toContain(appliances[2].host_cabinet_id);
  expect(worktops[0].cutouts).toHaveLength(2);
});

test("#603 : Doublage, Feuille et Tableau de surfaces depuis la palette", async ({ page }) => {
  const click = await room(page, "structure");
  await page.locator(".palette [data-tool=lining]").click();
  await click([2500, 60]);
  await expect.poll(async () => (await ui(page, "lining.list")).linings.length).toBe(1);

  await page.locator("[data-trade=layout]").click();
  await page.locator(".palette [data-tool=sheet]").click();
  await page.locator("[data-apply]").click();
  await expect(page.locator(".commandbar [role=alert]")).toHaveText("Renseignez d'abord : Nom.");
  await page.locator("[data-error-close]").click();
  await field(page, "name").locator("input").fill("Rez-de-chaussée");
  await field(page, "name").locator("input").press("Enter");
  await page.locator("[data-apply]").click();
  await expect.poll(async () => (await ui(page, "sheet.list")).sheets.length).toBe(1);

  await page.locator("[data-trade=rooms]").click();
  await page.locator(".palette [data-tool=table]").click();
  await expect(field(page, "category").locator("select option:checked")).toHaveText("Pièces");
  const applied = () => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.history_applied);
  const before = await applied();
  await page.locator("[data-apply]").click();
  await expect.poll(applied).toBe(before + 1);
});
