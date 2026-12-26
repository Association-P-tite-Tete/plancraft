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
  await expect(page.locator("[data-sun-time]")).toHaveAttribute("aria-valuetext", "Soleil pas encore réglé");
  await expect(page.locator("[data-sun-clock]")).toHaveText("--:--");
  await expect(page.locator("[data-sun-bar]")).toContainText("Ombres");
});

test("bande du soleil : date, heure et ombres entières dans une petite fenêtre", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.locator("[data-file=new]").click();
  await page.locator("[data-view-open-3d]").click();
  const fits = async (...parts) => {
    const band = await page.locator("[data-sun-bar]").boundingBox();
    for (const part of parts) {
      const box = await page.locator(part).boundingBox();
      expect(box.x, part).toBeGreaterThanOrEqual(band.x);
      expect(box.x + box.width, part).toBeLessThanOrEqual(band.x + band.width + 0.5);
      expect(box.y, part).toBeGreaterThanOrEqual(band.y);
      expect(box.y + box.height, part).toBeLessThanOrEqual(band.y + band.height + 0.5);
    }
  };
  const sizes = [1280, 1000, 800, 720];
  for (const width of sizes) {
    await page.setViewportSize({ width, height: 800 });
    await fits("[data-sun-locate]", "[data-sun-shadows]");
  }
  await page.evaluate(() => window.plancraft.backend.call("ui_call", { command: "site.set_location", args: { lat: 47.32, lon: 5.04 } }));
  await expect(page.locator("[data-sun-time]")).toBeVisible();
  for (const width of sizes) {
    await page.setViewportSize({ width, height: 800 });
    await fits("[data-sun-date]", "[data-sun-time]", "[data-sun-clock]", "[data-sun-shadows]");
    const date = await page.locator("[data-sun-date]").boundingBox();
    expect(date.width, `date à ${width}`).toBeGreaterThan(64);
  }
});
