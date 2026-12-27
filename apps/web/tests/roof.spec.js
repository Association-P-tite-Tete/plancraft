// S15.10 : lucarnes et fenêtres de toit choisies par petits dessins et posées au clic.
import { test, expect } from "@playwright/test";
import { click, drawn, hover, planFrame } from "./helpers/plan.js";

const roof = (page) =>
  page.evaluate(() => {
    const p = window.plancraft;
    return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: "roof.list", input: { doc: p.doc() } }))).roofs[0].roof;
  });

/** Maison 10 × 8 m, toit à deux pans, plan cadré. */
async function start(page) {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.locator("[data-file=new]").click();
  await page.evaluate(() => {
    const p = window.plancraft;
    const run = (name, input) => JSON.parse(p.app.call("web_execute", JSON.stringify({ name, input: { doc: p.doc(), ...input } })));
    const level_id = p.backend.raw("ui_state").levels.active;
    run("wall.create", { level_id, points: [[100, 100], [9900, 100], [9900, 7900], [100, 7900]], closed: true, thickness: 200, height: 2500 });
    run("roof.generate", { level_id, shape: "gable", pitch_deg: 40, ridge_direction_deg: 0 });
  });
  await drawn(page, () => page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "fit" })));
}

test("REQ-02, REQ-05, REQ-10, REQ-11 : dessin choisi au clavier, lucarne posée au clic", async ({ page }) => {
  await start(page);
  await page.evaluate(() => window.plancraft.backend.call("ui_set_tool", { name: "dormer" }));
  const shapes = page.locator("[data-type-group=kind] [role=radio]");
  const kinds = await page.evaluate(() => {
    const p = window.plancraft;
    return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: "roof_opening.types", input: {} }))).dormers.length;
  });
  expect(kinds).toBe(10);
  await expect(shapes).toHaveCount(kinds);
  await expect(page.getByRole("radio", { name: "Jacobine" })).toHaveAttribute("aria-checked", "true");
  await page.getByRole("radio", { name: "Jacobine" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("radio", { name: "Capucine" })).toBeFocused();
  await expect(page.getByRole("radio", { name: "Capucine" })).toHaveAttribute("aria-checked", "false");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("radio", { name: "Capucine" })).toHaveAttribute("aria-checked", "true");
  await page.getByRole("radio", { name: "Pendante" }).click();
  await expect(page.getByRole("radio", { name: "Pendante" })).toHaveAttribute("aria-checked", "true");
  const plan = await planFrame(page);
  await hover(page, plan, [5000, 1000]);
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  await click(page, plan, [5000, 1000]);
  await expect.poll(async () => (await roof(page)).dormers?.length ?? 0).toBe(1);
  expect((await roof(page)).dormers[0]).toMatchObject({ kind: "hip", placement: "hanging" });
});

test("S15.13 : terrasse visée au bord du toit, creusée à l'intérieur du mur", async ({ page }) => {
  await start(page);
  await page.evaluate(() => window.plancraft.backend.call("ui_set_tool", { name: "dormer" }));
  await page.getByRole("radio", { name: "Rentrante" }).click();
  await expect(page.getByRole("radio", { name: "Rentrante" })).toHaveAttribute("aria-checked", "true");
  const plan = await planFrame(page);
  await hover(page, plan, [5000, 50]);
  await click(page, plan, [5000, 50]);
  await expect.poll(async () => (await roof(page)).dormers?.length ?? 0).toBe(1);
  const [d] = (await roof(page)).dormers;
  expect(d.placement).toBe("recessed");
  expect(d.position[1]).toBeCloseTo(200, 0);
});
