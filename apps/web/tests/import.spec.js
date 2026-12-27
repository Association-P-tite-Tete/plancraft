// #606, #607 : fond de plan mis à l'échelle à la souris et objet 3D déposé avec sa licence, dans
// le navigateur (Playwright).
import { readFileSync } from "node:fs";
import { test, expect } from "@playwright/test";
import { planFrame } from "./helpers/plan.js";

const ui = (page, command, args = {}) =>
  page.evaluate(([c, a]) => window.plancraft.backend.call("ui_call", { command: c, args: a }), [command, args]);

async function start(page) {
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.locator("[data-file=new]").click();
}

async function drop(page, name, bytes) {
  const data = await page.evaluateHandle(([n, b]) => {
    const dt = new DataTransfer();
    dt.items.add(new File([new Uint8Array(b)], n));
    return dt;
  }, [name, [...bytes]]);
  for (const e of ["dragenter", "dragover", "drop"]) await page.dispatchEvent(".web", e, { dataTransfer: data });
}

test("#606 : une image déposée, deux clics et une longueur la mettent à l'échelle", async ({ page }) => {
  await start(page);
  await drop(page, "plan.png", readFileSync(new URL("../../../tests/corpus/pdf_underlay/imagemagick-plan.png", import.meta.url)));
  const bar = page.locator("section.commandbar");
  await expect(bar).toHaveAttribute("data-tool", "underlay-scale");
  await expect(bar).toContainText("Cliquer un bout");
  const { at } = await planFrame(page);
  await page.mouse.click(...at([500, 500]));
  await expect(bar).toContainText("Cliquer l'autre bout");
  await page.mouse.click(...at([1500, 500]));
  await expect(bar).toContainText("Taper la longueur réelle");
  await page.keyboard.type("8,40 m");
  await page.keyboard.press("Enter");
  const last = async () => (await ui(page, "history.list")).ops.at(-1)?.command;
  await expect.poll(last).toBe("underlay.scale");
  await expect(bar).toHaveAttribute("data-tool", "select");
});

test("#607 : un objet 3D déposé demande sa licence, puis se pose", async ({ page }) => {
  await start(page);
  await drop(page, "tabouret.obj", new TextEncoder().encode("v 0 0 0\nv 0.4 0 0\nv 0 0.8 0\nv 0 0 0.4\nf 1 2 3\nf 1 2 4\n"));
  const form = page.locator("[data-model-form]");
  await expect(form).toBeVisible();
  await expect(form.locator("[data-model-name]")).toHaveValue("tabouret");
  await form.locator("[data-model-name]").fill("Tabouret");
  await form.locator("[data-model-license]").selectOption({ label: "Citer l'auteur (CC BY)" });
  await form.locator("[data-model-author]").fill("Une artiste");
  await form.locator("[data-model-import]").click();
  await expect(form).toHaveCount(0);
  const { at } = await planFrame(page);
  await page.mouse.click(...at([1000, 1000]));
  await expect.poll(async () => (await ui(page, "history.list")).ops.map((o) => o.command)).toContain("library.place");
});

test("#607 : un objet 3D déposé sur l'accueil ouvre sa fiche, puis un projet", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 700 });
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await drop(page, "banc.obj", new TextEncoder().encode("v 0 0 0\nv 0.4 0 0\nv 0 0.8 0\nv 0 0 0.4\nf 1 2 3\nf 1 2 4\n"));
  const form = page.locator("[data-model-form]");
  await form.locator("[data-model-author]").fill("Une artiste");
  await form.locator("[data-model-import]").click();
  await expect(form).toHaveCount(0);
  await expect(page.locator("[data-home]")).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.tool)).toBe("place");
});
