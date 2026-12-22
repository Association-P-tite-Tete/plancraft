// S14.2 : navigateur sans WebGPU (REQ-05 : repli WebGL2) ou sans aucune interface graphique
// (REQ-09 : message clair). Chromium seulement : les options de lancement lui sont propres.
import { test, expect, chromium } from "@playwright/test";

test.skip(({ browserName }) => browserName !== "chromium", "options de lancement de Chromium");

async function open(args) {
  const browser = await chromium.launch({ args });
  const page = await browser.newPage({ locale: "fr-FR" });
  await page.goto("http://localhost:4173/");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  return { browser, page };
}

test("REQ-05 : WebGPU désactivé, rendu WebGL2", async () => {
  const { browser, page } = await open(["--disable-features=WebGPU"]);
  expect(await page.getAttribute("html", "data-gpu")).toBe("webgl2");
  await browser.close();
});

test("REQ-09 : ni WebGPU ni WebGL2, message clair", async () => {
  const { browser, page } = await open(["--disable-features=WebGPU", "--disable-webgl", "--disable-3d-apis"]);
  expect(await page.getAttribute("html", "data-gpu")).toBe("none");
  await expect(page.locator("[data-no-gpu]")).toContainText("ni WebGPU ni WebGL2");
  // Les panneaux restent utilisables.
  await page.locator("[data-file=new]").click();
  await expect(page.locator("[data-project]")).toHaveText("Nouveau projet");
  await browser.close();
});
