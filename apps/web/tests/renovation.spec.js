// S24.19 : rénovation à la souris dans le navigateur : phase active, démolition d'un clic,
// désordre avec photo, rapport de visite (Playwright).
import { test, expect } from "@playwright/test";
import { readFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { deflateSync } from "node:zlib";

/** Outils de la palette en mode avancé, par métier. */
const PALETTE = JSON.parse(
  readFileSync(new URL("../../desktop/ui/src/palette.generated.json", import.meta.url), "utf8"),
).advanced;

/** Image PNG grise de 8 × 8 pixels. */
function png() {
  const crc = (b) => {
    let c = ~0;
    for (const x of b) {
      c ^= x;
      for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0xedb88320 : c >>> 1;
    }
    return ~c >>> 0;
  };
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const [len, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    len.writeUInt32BE(data.length);
    sum.writeUInt32BE(crc(body));
    return Buffer.concat([len, body, sum]);
  };
  const head = Buffer.from([0, 0, 0, 8, 0, 0, 0, 8, 8, 0, 0, 0, 0]);
  const rows = Buffer.concat(Array.from({ length: 8 }, () => Buffer.from([0, ...Array(8).fill(128)])));
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", head),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const execute = (page, name, input = {}) =>
  page.evaluate(
    ([n, i]) => {
      const p = window.plancraft;
      return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: n, input: { doc: p.doc(), ...i } })));
    },
    [name, input],
  );

/** Dépose un fichier sur l'élément `selector`, comme depuis le gestionnaire de fichiers. */
async function dropFile(page, selector, name, type, bytes) {
  const data = await page.evaluateHandle(
    ([n, t, b]) => {
      const dt = new DataTransfer();
      dt.items.add(new File([new Uint8Array(b)], n, { type: t }));
      return dt;
    },
    [name, type, [...bytes]],
  );
  for (const e of ["dragenter", "dragover", "drop"]) await page.dispatchEvent(selector, e, { dataTransfer: data });
}

test("S24.19 : état des lieux, démolition, désordre avec photo et rapport de visite", async ({ page }) => {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.locator("[data-file=new]").click();
  await page.evaluate(() => window.plancraft.backend.call("ui_set_mode", { mode: "advanced" }));

  // REQ-04, REQ-05 : phase Existant, bandeau affiché.
  await page.locator("[data-pick-phase=existing]").click();
  await expect(page.locator("[data-active-phase=existing]")).toBeVisible();
  await expect(page.locator("[data-phase-banner]")).toBeVisible();
  const levels = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels);
  const { wall_ids } = await execute(page, "wall.create", {
    level_id: levels.active, thickness: 200, closed: true, points: [[0, 0], [5000, 0], [5000, 4000], [0, 4000]],
  });
  await page.locator("[data-pick-phase=new]").click();
  await expect(page.locator("[data-phase-banner]")).toHaveCount(0);
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "fit" }));

  // Pixel de la page où tombe un point du plan.
  const at = async (x, y) => {
    const v = await execute(page, "view.get", { view_id: "plan" });
    const box = await page.locator("canvas[tabindex]").boundingBox();
    const [a, b, c, d] = v.visible;
    return { x: ((x - a) / (c - a)) * box.width, y: ((d - y) / (d - b)) * box.height };
  };
  const view = page.locator("canvas[tabindex]");
  const tool = (name) => page.evaluate((n) => window.plancraft.backend.call("ui_set_tool", { name: n }), name);

  // REQ-01 : démolir le mur du haut d'un clic.
  await tool("renovation-demolish");
  await view.click({ position: await at(2500, 4000) });
  const states = (await execute(page, "phase.list")).objects.filter((o) => o.demolished).map((o) => o.object_id);
  expect(states).toEqual([wall_ids[2]]);

  // REQ-07 : désordre au point cliqué, dans sa pièce.
  await tool("defect-add");
  await view.click({ position: await at(1000, 1000) });
  const [found] = (await execute(page, "defect.list")).defects;
  expect(Math.hypot(found.position[0] - 1000, found.position[1] - 1000)).toBeLessThan(30);
  expect(found.room_name).toBeTruthy();

  // REQ-08, REQ-12 : le panneau prend une image, refuse le reste, et la page n'importe rien.
  await page.locator("[data-panels-menu]").first().click();
  await page.locator("[data-panel-open=defects]").click();
  const row = `[data-defect-row="${found.defect_id}"]`;
  await expect(page.locator(row)).toBeVisible();
  await dropFile(page, row, "notes.txt", "text/plain", Buffer.from("bonjour"));
  await expect(page.locator("[data-defect-error]")).toBeVisible();
  expect((await execute(page, "defect.list")).defects[0].photos).toEqual([]);
  await dropFile(page, row, "fissure.png", "image/png", png());
  await expect(page.locator(`${row} [data-defect-photos]`)).toContainText("1");
  expect((await execute(page, "defect.list")).defects[0].photos[0].name).toBe("Désordre 1, photo 1.png");
  // Vignette de la photo, lue dans le projet.
  const thumb = page.locator(`${row} img[data-defect-thumb]`);
  await expect(thumb).toBeVisible();
  await expect.poll(() => thumb.evaluate((i) => i.naturalWidth)).toBe(8);
  await expect(page.locator("[data-dropzone]")).toHaveCount(0);
  await expect(page.locator("[data-drop-error]")).toHaveCount(0);

  // Rattaché au mur cliqué, un désordre le suit.
  await tool("defect-add");
  await view.click({ position: await at(2500, 0) });
  const onWall = async () => (await execute(page, "defect.list")).defects[1];
  const noted = await onWall();
  expect(noted.wall_id).toBe(wall_ids[0]);
  await execute(page, "edit.move", { ids: [wall_ids[0]], vector: [0, -400] });
  expect((await onWall()).position[1]).toBeCloseTo(noted.position[1] - 400, 1);

  // REQ-10 : le clic cadre le repère.
  await page.locator(`${row} [data-defect-go]`).click();
  await expect(page.locator(`${row} [data-defect-go]`)).toHaveAttribute("aria-pressed", "true");

  // REQ-11 : rapport téléchargé.
  const [download] = await Promise.all([page.waitForEvent("download"), page.locator("[data-defect-report]").click()]);
  expect(download.suggestedFilename()).toBe("Nouveau projet - Rapport de visite.pdf");
  const path = join(mkdtempSync(join(tmpdir(), "plancraft-visite-")), "visite.pdf");
  await download.saveAs(path);
  expect(readFileSync(path).subarray(0, 4).toString()).toBe("%PDF");
  await expect(page.locator("[data-defect-report-state=done]")).toBeVisible();
});

// Phase active, légende et outil actif tiennent à côté du mode : aucun bouton de la barre d'outils
// n'est coupé, quel que soit l'outil, même avec un nom de niveau long et en phase Existant.
for (const [lang, locale] of [["fr", "fr-FR"], ["en", "en-US"]]) {
  test.describe(`barre d'outils ${lang}`, () => {
    test.use({ locale, viewport: { width: 1280, height: 800 } });

    test(`S24.19 : la barre d'outils tient de 1280 à 1600 px (${lang})`, async ({ page }) => {
      await page.goto("./");
      await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
      await page.locator("[data-file=new]").click();
      await page.evaluate(() => window.plancraft.backend.call("ui_set_mode", { mode: "advanced" }));
      const levels = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels);
      await execute(page, "wall.create", { level_id: levels.active, points: [[0, 0], [5000, 0]] });
      await page.evaluate(() => window.plancraft.backend.call("ui_set_tool", { name: "wall" }));
      if (await page.locator("[data-phase-show]").count()) await page.locator("[data-phase-show]").click();
      await expect(page.locator("[data-phase-legend=open]")).toBeVisible();
      const tools = PALETTE.flatMap((trade) => trade.tools.map((x) => x.id));
      await execute(page, "level.update", { level_id: levels.active, name: "Rez-de-chaussée" });
      const fits = async (width) => {
        for (const [region, last] of [["toolbar", "[data-action=export]"], ["status", "[data-tool-state]"]]) {
          const over = await page.locator(`[data-region=${region}] .panel`).evaluate((bar) => bar.scrollWidth - bar.clientWidth);
          const box = await page.locator(`[data-region=${region}] ${last}`).boundingBox();
          if (over > 0 || !box || box.x + box.width > width) return false;
        }
        return true;
      };
      const cut = [];
      let tried = 0;
      for (const phase of ["new", "existing"]) {
        await page.locator(`[data-pick-phase=${phase}]`).click();
        await expect(page.locator(`[data-active-phase=${phase}]`)).toBeVisible();
        for (const tool of ["wall", "elec-ev-charger"]) {
          await page.evaluate((n) => window.plancraft.backend.call("ui_set_tool", { name: n }), tool);
          await expect(page.locator(`[data-active-tool="${tool}"]`)).toBeVisible();
          for (const width of [1280, 1400, 1401, 1520, 1521, 1600]) {
            await page.setViewportSize({ width, height: 800 });
            if (!(await fits(width))) cut.push(`${phase} ${tool} ${width}`);
          }
        }
      }
      await page.setViewportSize({ width: 1280, height: 800 });
      // Rien ne se perd quand la place manque : outil, aide du geste, état de l'objet créé.
      await page.evaluate(() => window.plancraft.backend.call("ui_set_tool", { name: "wall" }));
      const words = { fr: [/^Outil : Mur\. .*Entrée ou Échap/, /^Objet créé : Existant/], en: [/^Tool: Wall\. .*Enter or Esc/, /Existing/] }[lang];
      for (const [selector, text] of [["[data-active-tool=wall]", words[0]], ["[data-tool-state]", words[1]]]) {
        await expect(page.locator(selector)).toHaveAttribute("aria-label", text);
        await expect(page.locator(selector)).toHaveAttribute("title", /./);
      }
      await expect(page.locator(`[data-level-pick="${levels.active}"]`)).toHaveAttribute("aria-pressed", "true");
      for (const name of tools) {
        // Un outil peut agir tout de suite (détecter les pièces) ou attendre un objet choisi : la
        // barre ne montre alors pas son nom.
        await page.evaluate((n) => window.plancraft.backend.call("ui_set_tool", { name: n }).catch(() => {}), name);
        const tool = await page.evaluate(() => window.plancraft.backend.raw("ui_state").status.tool);
        if (tool !== name) continue;
        await expect(page.locator(`[data-active-tool="${name}"]`)).toBeVisible();
        tried++;
        if (!(await fits(1280))) cut.push(name);
      }
      expect(cut).toEqual([]);
      expect(tried).toBeGreaterThan(20);
    });
  });
}
