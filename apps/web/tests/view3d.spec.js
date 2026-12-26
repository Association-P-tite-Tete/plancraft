// S24.24 : outils de la vue 3D et soleil. Le navigateur ne dessine pas encore la 3D : les outils
// s'y voient sans agir, le lieu manquant mène au panneau Terrain.
import { test, expect } from "@playwright/test";

test("REQ-01, REQ-08 : outils nommés sur l'onglet 3D, soleil sans lieu", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.locator("[data-file=new]").click();
  await expect(page.locator("[data-view3d-tools]")).toHaveCount(0);
  await expect(page.locator("[data-sun-bar]")).toHaveCount(0);

  await page.locator("[data-view-open-3d]").click();
  const names = page.locator("[data-view3d-tool] .name");
  await expect(names).toHaveText(["Tout", "Toit", "Niveaux", "Couper", "Visiter", "Matières", "Image HD"]);
  for (const name of await names.all()) await expect(name).toBeVisible();
  await expect(page.locator("[data-trade-filter]")).toHaveCount(0);
  await expect(page.locator("[data-view3d-tool=roof]")).toBeDisabled();

  await expect(page.locator("[data-sun-time]")).toHaveCount(0);
  await page.locator("[data-sun-locate]").click();
  await expect(page.locator('[data-panel-tab="site"] .pick')).toHaveAttribute("aria-selected", "true");
  await page.evaluate(() => window.plancraft.backend.call("ui_call", { command: "site.set_location", args: { lat: 47.32, lon: 5.04 } }));
  await expect(page.locator("[data-sun-time]")).toHaveAttribute("aria-valuetext", "12:00");
  await expect(page.locator("[data-sun-bar]")).toContainText("Ombres");
});
