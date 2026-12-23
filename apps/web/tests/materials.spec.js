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
  await panel.locator("[data-material-eyedropper]").click();
  await expect.poll(async () => (await tool()).tool).toBe("eyedropper");
});
