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

test("S24.20 : radiateur, bouche, Uw d'une fenêtre et panneau Énergie", async ({ page }) => {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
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

  // REQ-11 : un clic choisit la pièce.
  await page.screenshot({ path: process.env.SHOT ?? "test-results/energy.png" });
  await kitchen.click();
  await expect
    .poll(async () => (await execute(page, "selection.get")).object_ids ?? (await execute(page, "selection.get")).selection.map((s) => s.id))
    .toEqual([room.room_id]);
});
