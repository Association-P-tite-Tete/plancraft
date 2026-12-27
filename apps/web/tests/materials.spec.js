// S24.14/REQ-10 : panneau Matériaux dans le navigateur, mêmes appels `ui_call` que le bureau.
import { test, expect } from "@playwright/test";

test("S24.14 : choisir un matériau active le Pinceau, la Pipette s'active du panneau", async ({ page }) => {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  // L'application démarre sur l'écran d'accueil (S25.1).
  await page.locator("[data-file=new]").click();
  await page.locator("[data-panels-menu]").click();
  await page.locator("[data-panel-open=materials]").click();
  const panel = page.locator("[data-materials-panel]");
  await expect(panel.locator("[data-material=tile]")).toBeVisible();
  await panel.locator("[data-material-search]").fill("car");
  await expect(panel.locator("[data-material]").first()).toBeVisible();
  await panel.locator("[data-material=tile] button").click();
  const tool = () =>
    page.evaluate(() => {
      const p = window.plancraft;
      return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: "tool.get", input: {} })));
    });
  await expect.poll(async () => (await tool()).tool).toBe("brush");
  expect((await tool()).params.material_id).toBe("tile");
  await expect(panel.locator("[data-material=tile]")).toHaveAttribute("aria-current", "true");
  // Un clic dans la pièce pose le matériau sur son sol ; le Pinceau repris par la palette le garde.
  const { room, x, y } = await page.evaluate(() => {
    const { app, doc } = window.plancraft;
    const run = (name, input) => JSON.parse(app.call("web_execute", JSON.stringify({ name, input: { doc: doc(), ...input } })));
    const level_id = JSON.parse(app.call("ui_state", "{}")).levels.active;
    run("wall.create", { level_id, points: [[0, 0], [4000, 0], [4000, 3000], [0, 3000]], closed: true, thickness: 200 });
    const rooms = run("room.list", {}).rooms;
    app.call("ui_action", JSON.stringify({ name: "fit" }));
    const c = document.querySelector("canvas").getBoundingClientRect();
    return { room: rooms[0].room_id ?? rooms[0].id, x: c.x + c.width / 2, y: c.y + c.height / 2 };
  });
  const floor = () =>
    page.evaluate((object_id) => {
      const { app, doc } = window.plancraft;
      return JSON.parse(app.call("web_execute", JSON.stringify({ name: "material.pick", input: { doc: doc(), object_id, face: "floor" } }))).material_id;
    }, room);
  expect(await floor()).not.toBe("tile");
  await page.mouse.click(x, y);
  await expect.poll(floor).toBe("tile");
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await tool()).tool).toBe("select");
  await page.locator("[data-trade=rooms]").first().click();
  await page.locator("[data-tool=brush]").first().click();
  await page.mouse.click(x, y);
  await expect.poll(async () => (await tool()).params.material_id).toBe("tile");
  expect(await floor()).toBe("tile");
  await panel.locator("[data-material-eyedropper]").click();
  await expect.poll(async () => (await tool()).tool).toBe("eyedropper");
});
