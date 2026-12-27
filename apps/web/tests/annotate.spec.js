// S24.10/REQ-06, REQ-09, REQ-12 : cote et texte posés à la souris, corrigés en place.
import { test, expect } from "@playwright/test";

test("REQ-09, REQ-12 : texte tapé au point cliqué, puis corrigé au double-clic", async ({ page }) => {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  // L'application démarre sur l'écran d'accueil (S25.1).
  await page.locator("[data-file=new]").click();
  const texts = () =>
    page.evaluate(() => {
      const p = window.plancraft;
      const input = { name: "annotation.list", input: { doc: p.doc() } };
      return JSON.parse(p.app.call("web_execute", JSON.stringify(input))).annotations.map((a) => a.text);
    });
  const status = () => page.evaluate(() => window.plancraft.backend.raw("ui_state").status);
  const tool = (name) => page.evaluate((n) => window.plancraft.backend.call("ui_set_tool", { name: n }), name);
  await page.evaluate(() => window.plancraft.backend.call("ui_set_mode", { mode: "advanced" }));

  const view = page.locator("canvas[tabindex]");
  const field = page.locator("[data-inline-text]");
  await tool("annotation-text");
  await view.click({ position: { x: 200, y: 200 } });
  await expect(field).toBeFocused();
  const [a, b] = [await view.boundingBox(), await field.boundingBox()];
  expect(Math.abs(b.x - a.x - 200)).toBeLessThan(3);
  await page.keyboard.type("Placard");
  await page.keyboard.press("Enter");
  await expect(field).toHaveCount(0);
  expect(await texts()).toEqual(["Placard"]);

  await tool("select");
  await view.dblclick({ position: { x: 204, y: 197 } });
  await expect(field).toHaveValue("Placard");
  await page.keyboard.type("Placard 60");
  await page.keyboard.press("Enter");
  expect(await texts()).toEqual(["Placard 60"]);

  // REQ-06 : Tab change l'orientation pendant la pose, la vue garde le clavier.
  await tool("dimension");
  await view.click({ position: { x: 150, y: 300 } });
  await page.keyboard.press("Tab");
  await expect(view).toBeFocused();
  const f = (await status()).command_bar.fields.find((x) => x.name === "orientation");
  expect(f.value).toBe("horizontal");
});
