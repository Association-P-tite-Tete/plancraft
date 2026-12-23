// S25.5 : captures du guide utilisateur (REQ-03, REQ-04), une par page et par langue, produites
// par l'application navigateur et jamais à la main. Projet Playwright `captures` :
// `npx playwright test --project=captures` écrit site/public/guide/captures/<langue>/<page>.png.
import { test, expect } from "@playwright/test";
import { readFileSync, mkdirSync } from "node:fs";

const OUT = new URL("../../../site/public/guide/captures/", import.meta.url);
const PAGES = readFileSync(new URL("../../../docs/user/sommaire.yaml", import.meta.url), "utf8")
  .split("\n")
  .map((l) => /^\s*-\s*([a-z0-9_-]+)\s*$/.exec(l)?.[1])
  .filter(Boolean);
const LANGS = { fr: "fr-FR", en: "en-US" };
// Libellé de l'outil Mur dans chaque langue, et celui de l'autre langue qui ne doit pas paraître.
const WALL = { fr: ["Mur", "Wall"], en: ["Wall", "Mur"] };

/** Exécute une commande du registre sur le document affiché. */
const exec = (page, name, input = {}) =>
  page.evaluate(
    ([n, i]) => {
      const p = window.plancraft;
      return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: n, input: { doc: p.doc(), ...i } })));
    },
    [name, input],
  );

/** Maison d'exemple : quatre murs et une cloison, une porte et une fenêtre. */
async function house(page) {
  const levels = await exec(page, "level.list");
  const level = levels.levels[0].level_id;
  const walls = await exec(page, "wall.create", {
    level_id: level,
    points: [[0, 0], [9000, 0], [9000, 7000], [0, 7000]],
    closed: true,
    thickness: 200,
  });
  await exec(page, "wall.create", { level_id: level, points: [[5000, 0], [5000, 7000]], thickness: 100 });
  const ids = walls.wall_ids ?? [];
  if (ids[0]) await exec(page, "window.place", { wall_id: ids[0], offset: 2000, width: 1200, height: 1350 }).catch(() => {});
  if (ids[2]) await exec(page, "door.place", { wall_id: ids[2], offset: 3000, width: 900, height: 2150 }).catch(() => {});
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "fit" }));
}

for (const [lang, locale] of Object.entries(LANGS)) {
  test.describe(`captures ${lang}`, () => {
    test.use({ locale });

    test(`une capture par page du guide (${lang})`, async ({ page }) => {
      await page.goto("./");
      await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
      // L'application démarre sur l'écran d'accueil (S25.1) : projet neuf avant la maison.
      await page.locator("[data-file=new]").click();
      await page.mouse.move(0, 0);
      await house(page).catch((e) => console.log("maison d'exemple :", String(e)));
      // REQ-04 : interface dans la langue de la page.
      const [mine, other] = WALL[lang];
      await expect(page.locator("[data-tool=wall]")).toHaveAttribute("title", mine);
      const text = await page.locator("body").innerText();
      expect(text).not.toMatch(new RegExp(`\\b${other}\\b`));
      mkdirSync(new URL(`${lang}/`, OUT), { recursive: true });
      // Images aussi stables que possible : sans focus ni animation. Le bruit de rendu restant
      // (quelques pixels d'une unité) est ignoré par la CI (scripts/ci/same_png.py).
      await page.evaluate(() => document.activeElement?.blur?.());
      for (const name of PAGES) {
        // Page Terrain (S24.15) : son panneau, avec une parcelle.
        if (name === "terrain") {
          await exec(page, "site.parcel.set", { points: [[-4000, -6000], [16000, -6000], [15000, 13000], [-4000, 12000]] });
          await page.evaluate(() =>
            window.plancraft.backend.call("ui_call", { command: "ui.layout.set", args: { slots: { left: [], right: ["site"], bottom: [] } } }),
          );
          await expect(page.locator("[data-site-parcel]")).toBeVisible();
          await page.evaluate(() => document.activeElement?.blur?.());
        }
        await page.screenshot({ path: new URL(`${lang}/${name}.png`, OUT).pathname, animations: "disabled", caret: "hide" });
      }
    });
  });
}
