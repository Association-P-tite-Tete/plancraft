// S24.6 : panneau Niveaux et calques dans le navigateur (même composant que le bureau, INV-2).
import { test, expect } from "@playwright/test";

test("S24.6 : ajouter un niveau au-dessus, masquer un calque, annuler", async ({ page }) => {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  // L'application démarre sur l'écran d'accueil (S25.1).
  await page.locator("[data-file=new]").click();
  await page.locator("[data-panels-menu]").click();
  await page.locator("[data-panel-open=levels]").click();
  const panel = page.locator("[data-levels-panel]");
  await expect(panel.locator("[data-level]")).toHaveCount(1);
  await panel.locator("[data-level-add=above]").click();
  await panel.locator("[data-new-ok]").click();
  await expect(panel.locator("[data-level]")).toHaveCount(2);
  await panel.locator("[data-levels-tab=layers]").click();
  const first = panel.locator("[data-layer]").first();
  await first.locator("[data-layer-visible]").uncheck();
  await expect(first.locator("[data-layer-visible]")).not.toBeChecked();
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "undo" }));
  await expect(first.locator("[data-layer-visible]")).toBeChecked();
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "undo" }));
  await panel.locator("[data-levels-tab=levels]").click();
  await expect(panel.locator("[data-level]")).toHaveCount(1);
});

for (const [width, locale] of [[1280, "fr-FR"], [1280, "en-US"], [1024, "fr-FR"]]) {
  test.describe(`#743 : ${width} px, ${locale}`, () => {
    test.use({ viewport: { width, height: 800 }, locale });

    test("le tableau des niveaux et le cadre du niveau fantôme tiennent dans le panneau", async ({ page }) => {
      await page.goto("./");
      await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
      await page.locator("[data-file=new]").click();
      await page.locator("[data-panels-menu]").click();
      await page.locator("[data-panel-open=levels]").click();
      const panel = page.locator("[data-levels-panel]");
      await expect(panel.locator("[data-level]")).toHaveCount(1);
      const cut = () =>
        panel.evaluate((el) => {
          const { right } = el.getBoundingClientRect();
          return [...el.querySelectorAll("th, td, button, select, input, fieldset")]
            .filter((x) => x.getBoundingClientRect().right > right + 0.5 || (x.matches("th, td") && x.scrollWidth > x.clientWidth + 1))
            .map((x) => x.outerHTML.slice(0, 80));
        });
      expect(await cut()).toEqual([]);
      expect((await panel.boundingBox()).width).toBeLessThanOrEqual((await page.locator("[data-region=side]").boundingBox()).width);
      // Pendant la saisie d'une altitude aussi.
      await panel.locator("[data-field=elevation] button").dblclick();
      await expect(panel.locator("[data-edit=elevation]")).toBeFocused();
      expect(await cut()).toEqual([]);
    });
  });
}
