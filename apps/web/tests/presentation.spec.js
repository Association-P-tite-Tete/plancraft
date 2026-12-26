// S24.25 : nouvelle présentation. Barre du haut, rail, palette, onglets et barre de commande,
// mesurés sur la maison d'exemple.
import { readFileSync } from "node:fs";
import { test, expect } from "@playwright/test";

const SAMPLE = new URL("../../../assets/samples/maison-de-ville.plancraft", import.meta.url);

/** Ouvre la maison d'exemple dans un nouveau document. */
async function openSample(page) {
  await page.evaluate((bytes) => {
    const p = window.plancraft;
    p.app.putFile("/maison.plancraft", new Uint8Array(bytes));
    p.app.call("web_open", JSON.stringify({ path: "/maison.plancraft" }));
    p.backend.changed();
  }, [...readFileSync(SAMPLE)]);
}

async function start(page) {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await openSample(page);
  await expect(page.locator("[data-project-name]")).toBeVisible({ timeout: 20_000 });
}

const call = (page, name, args) => page.evaluate(([n, a]) => window.plancraft.backend.call(n, a), [name, args]);
const over = (page, selector) => page.locator(selector).evaluate((el) => el.scrollWidth - el.clientWidth);
/** Textes coupés ou sortis de `area` parmi `selector`. */
const cut = (page, area, selector) =>
  page.locator(area).evaluate((box, s) => {
    const b = box.getBoundingClientRect();
    return [...box.querySelectorAll(s)]
      .filter((el) => {
        const range = document.createRange();
        range.selectNodeContents(el);
        const r = range.getBoundingClientRect();
        return el.scrollWidth > el.clientWidth + 1 || r.left < b.left || r.right > b.left + box.clientWidth + 1;
      })
      .map((el) => el.textContent.trim());
  }, selector);

for (const [lang, locale] of [["fr", "fr-FR"], ["en", "en-US"]]) {
  test.describe(lang, () => {
    test.use({ locale, viewport: { width: 1440, height: 900 } });

    test(`REQ-01, REQ-02, REQ-04 à REQ-07 : tout tient et se lit (${lang})`, async ({ page }) => {
      await start(page);
      await call(page, "ui_set_mode", { mode: "advanced" });
      // REQ-01 : de gauche à droite.
      const parts = ["[data-project-name]", "[data-levels]", "[data-active-phase]", "[data-mode]", "[data-action=undo]", "[data-action=redo]", "[data-action=export]"];
      const xs = [];
      for (const p of parts) xs.push((await page.locator(`[data-region=toolbar] ${p}`).boundingBox()).x);
      expect(xs).toEqual([...xs].sort((a, b) => a - b));
      // REQ-02 : aucune barre à faire défiler.
      for (const width of [1280, 1366, 1440, 1521, 1920]) {
        await page.setViewportSize({ width, height: 900 });
        await expect.poll(() => over(page, "[data-region=toolbar] .panel"), { message: `${width} px` }).toBeLessThanOrEqual(0);
      }

      // REQ-04, REQ-05 : noms entiers, même en fenêtre basse aux barres de défilement visibles.
      await page.setViewportSize({ width: 1280, height: 700 });
      await page.addStyleTag({ content: ".trades::-webkit-scrollbar { width: 15px }" });
      expect(await cut(page, ".trades", ".name")).toEqual([]);
      const names = page.locator(".trades .name");
      await names.last().scrollIntoViewIfNeeded();
      await expect(names.last()).toBeInViewport({ ratio: 1 });

      // REQ-06 : icône, nom et raccourci, pour chaque métier.
      for (const trade of await page.locator("[data-trade]").all()) {
        await trade.click();
        const rows = page.locator("[data-palette] [data-tool]");
        expect(await rows.count()).toBeGreaterThan(0);
        expect(await cut(page, "[data-palette]", ".label")).toEqual([]);
        for (const row of await rows.all()) await expect(row.locator("[data-icon] svg")).toHaveCount(1);
      }
      await page.locator("[data-trade=electricity]").click();
      await expect(page.locator("[data-palette=electricity] kbd").first()).toBeVisible();

      // REQ-07 : 400 px, quatre onglets sur une ligne, quel que soit l'onglet ouvert.
      expect((await page.locator("[data-region=side]").boundingBox()).width).toBeCloseTo(400, 0);
      const tabs = page.locator("[data-panel-tab]");
      await expect(tabs).toHaveCount(4);
      for (const tab of await tabs.all()) {
        await tab.locator(".pick").click();
        const tops = await tabs.evaluateAll((all) => all.map((x) => x.getBoundingClientRect().top));
        expect(new Set(tops).size).toBe(1);
      }
    });
  });
}

test("REQ-03 : trop de niveaux pour la barre, un menu montre le niveau actif", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await start(page);
  await expect(page.locator("[data-levels]")).toBeVisible();
  await expect(page.locator("[data-level]:is(select)")).toHaveCount(0);
  await page.evaluate(() => {
    const p = window.plancraft;
    for (let i = 0; i < 6; i += 1) {
      const input = { doc: p.doc(), name: `Étage supplémentaire ${i + 1}`, kind: "storey", storey_height: 2700, floor_thickness: 300 };
      p.app.call("web_execute", JSON.stringify({ name: "level.create", input }));
    }
    p.backend.changed();
  });
  const menu = page.locator("select[data-level]");
  await expect(menu).toBeVisible();
  await expect.poll(() => over(page, "[data-region=toolbar] .panel")).toBeLessThanOrEqual(0);
  const levels = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels);
  await expect(menu).toHaveValue(levels.active);
  await menu.selectOption({ label: "Étage supplémentaire 3" });
  await expect(menu.locator("option:checked")).toHaveText("Étage supplémentaire 3");
});

test("REQ-12 : texte à 200 %, chaque commande des barres reste atteignable", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await start(page);
  await page.addStyleTag({ content: ":root { font-size: 162.5% !important; }" });
  await page.locator("[data-tool=wall]").first().click();
  for (const region of ["toolbar", "commandbar"]) {
    const items = page.locator(`[data-region=${region}] :is(button, select, input):visible`);
    expect(await items.count()).toBeGreaterThan(5);
    for (const item of await items.all()) {
      await item.focus();
      await item.scrollIntoViewIfNeeded();
      await expect(item).toBeInViewport({ ratio: 0.9 });
    }
  }
});

test("barre de commande : régler l'outil actif depuis le navigateur", async ({ page }) => {
  await start(page);
  await page.locator("[data-tool=wall]").first().click();
  const bar = page.locator("[data-region=commandbar]");
  await expect(bar.locator("[data-active-tool=wall]")).toBeVisible();
  const field = bar.locator("[data-field=thickness] input");
  await field.fill("25 cm");
  await field.press("Enter");
  await expect(field).toHaveValue(/25/);
  await expect(bar.locator("[role=alert]")).toHaveCount(0);
  // Chercher un outil le propose dans la barre.
  await bar.locator("input[type=search]").fill("port");
  await bar.locator("[data-found]").first().click();
  await expect(bar.locator("[data-active-tool=wall]")).toHaveCount(0);
  const select = bar.locator("button[data-tool=select]");
  await select.click();
  await expect(select).toHaveAttribute("aria-pressed", "true");
});

test("barre de commande : « Demander » reste entier en fenêtre moyenne, outil en main ou non", async ({ page }) => {
  await start(page);
  await openSample(page);
  await page.setViewportSize({ width: 1280, height: 800 });
  const region = page.locator("section.commandbar");
  const spare = () => region.evaluate((x) => x.scrollWidth - x.clientWidth);
  await expect.poll(spare).toBeLessThanOrEqual(0);
  // Pas de vide à droite du dernier bouton.
  const [end, bar] = await region.evaluate((x) => {
    const box = (s) => x.querySelector(s).getBoundingClientRect().right;
    return [box("[data-ask-button]"), box(".bar")];
  });
  expect(bar - end).toBeLessThan(12);
  await page.keyboard.press("m");
  await expect(page.locator("[data-active-tool]")).toHaveCount(1);
  await expect.poll(spare).toBeLessThanOrEqual(0);
});

test("barre de commande à 1 280 px : épaisseur et hauteur en vue, la suite et l'erreur aussi", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await start(page);
  await page.locator("[data-tool=wall]").first().click();
  const bar = page.locator("section.commandbar");
  const thickness = bar.locator("[data-field=thickness] input");
  await expect(thickness).toBeInViewport({ ratio: 1 });
  await expect(bar.locator("[data-field=height] input")).toBeInViewport({ ratio: 1 });
  await expect(thickness).toHaveAttribute("placeholder", /^\d+([,.]\d+)? (mm|cm|m)$/);
  // Une flèche signale la suite, puis le début.
  const more = bar.locator("[data-more=right]");
  await expect(bar.locator("[data-more=left]")).toHaveCount(0);
  await more.click();
  await expect(bar.locator("[data-more=left]")).toBeVisible();
  await bar.locator("[data-more=left]").click();
  await expect(bar.locator("[data-more=left]")).toHaveCount(0);
  // Saisie refusée : le message se lit sans faire défiler, et part avec un autre outil.
  await thickness.fill("abc");
  await thickness.press("Enter");
  await expect(bar.locator("[role=alert]")).toBeInViewport({ ratio: 1 });
  expect(await over(page, "section.commandbar")).toBeLessThanOrEqual(0);
  await page.locator("[data-tool=slab]").first().click();
  await expect(bar.locator("[role=alert]")).toHaveCount(0);
});

test("barre de commande à 800 px : chercher, dicter et demander restent en vue", async ({ page }) => {
  await page.setViewportSize({ width: 800, height: 700 });
  await start(page);
  const bar = page.locator("section.commandbar");
  for (const tool of [null, "wall"]) {
    if (tool) await page.locator(`[data-tool=${tool}]`).first().click();
    for (const item of ["input[type=search]", "[data-dictate-button]", "[data-ask-button]"]) {
      await expect(bar.locator(item)).toBeInViewport({ ratio: 1 });
    }
    expect(await over(page, "section.commandbar")).toBeLessThanOrEqual(0);
  }
});

test("la recherche de commande repart à zéro avec un autre document", async ({ page }) => {
  await start(page);
  const field = page.locator(".commandbar input[type=search]");
  await field.fill("prise");
  await expect(page.locator("[data-found]").first()).toBeVisible();
  await openSample(page);
  await expect(field).toHaveValue("");
  await expect(page.locator("[data-found]")).toHaveCount(0);
});
