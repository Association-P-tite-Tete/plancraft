// S24.16 : dialogue Exporter et imprimer dans le navigateur (Playwright).
import { test, expect } from "@playwright/test";
import { readFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

async function start(page) {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  // L'application démarre sur l'écran d'accueil (S25.1).
  await page.locator("[data-file=new]").click();
}

test("REQ-01, REQ-05 : exporter télécharge le fichier écrit par le cœur", async ({ page }) => {
  await start(page);
  await page.evaluate(() => {
    const p = window.plancraft;
    const levels = p.backend.raw("ui_state").levels;
    p.app.call("web_execute", JSON.stringify({
      name: "wall.create",
      input: { doc: p.doc(), level_id: levels.active, points: [[0, 0], [5000, 0]], thickness: 200 },
    }));
  });
  await page.locator("[data-file=export]").click();
  const dialog = page.locator("[data-export-dialog=export]");
  await expect(dialog).toBeVisible();
  // REQ-01 : seulement les formats dont la commande est dans le navigateur.
  const formats = await page.evaluate(() => window.plancraft.backend.raw("ui_export_dialog").formats.map((f) => f.id));
  const commands = await page.evaluate(() =>
    JSON.parse(window.plancraft.app.call("web_execute", JSON.stringify({ name: "command.list", input: {} }))).commands.map((c) => c.name),
  );
  expect(formats).toContain("gltf");
  // S14.22 : le navigateur a les mêmes exports 2D que le bureau.
  expect(commands).toContain("export.pdf");
  for (const f of ["pdf", "dxf", "svg", "png_view"]) expect(formats).toContain(f);
  expect(formats).not.toContain("dwg");
  // REQ-13 : le PDF des feuilles est dans la fenêtre Imprimer.
  await expect(dialog.locator("[data-family=image]")).toBeVisible();
  await expect(dialog.locator("[data-action=print]")).toHaveCount(0);
  await dialog.locator("[data-family=mesh]").click();
  const [download] = await Promise.all([page.waitForEvent("download"), dialog.locator("[data-action=export]").click()]);
  expect(download.suggestedFilename()).toBe("Nouveau projet.glb");
  const path = join(mkdtempSync(join(tmpdir(), "plancraft-export-")), "projet.glb");
  await download.saveAs(path);
  expect(readFileSync(path).subarray(0, 4).toString()).toBe("glTF");
  await expect(dialog.locator("[data-export-written]")).toBeVisible();
  await dialog.locator("[data-action=close]").click();
  await expect(dialog).toHaveCount(0);
});

test("S14.22 REQ-02 à REQ-04, REQ-09 : DXF, SVG et PNG téléchargés sans réseau", async ({ page }) => {
  await start(page);
  await page.evaluate(() => {
    const p = window.plancraft;
    const levels = p.backend.raw("ui_state").levels;
    p.app.call("web_execute", JSON.stringify({
      name: "wall.create",
      input: { doc: p.doc(), level_id: levels.active, points: [[0, 0], [5000, 0]], thickness: 200 },
    }));
  });
  await page.locator("[data-file=export]").click();
  const dialog = page.locator("[data-export-dialog=export]");
  await expect(dialog).toBeVisible();
  const requests = [];
  page.on("request", (r) => {
    // Les fichiers de l'application elle-même (police au premier usage) ne sont pas des envois.
    const own = new URL(r.url()).pathname.includes("/assets/");
    if (!/^(blob|data):/.test(r.url()) && !own) requests.push(r.url());
  });
  for (const [family, format, ext, head] of [["plan", null, "dxf", "SECTION"], ["image", "svg", "svg", "<svg"], ["image", "png_view", "png", "PNG"]]) {
    await dialog.locator(`[data-family=${family}]`).click();
    if (format) await dialog.locator(`[data-format=${format}]`).click();
    const [download] = await Promise.all([page.waitForEvent("download"), dialog.locator("[data-action=export]").click()]);
    expect(download.suggestedFilename()).toBe(`Nouveau projet.${ext}`);
    const path = join(mkdtempSync(join(tmpdir(), "plancraft-export-")), `plan.${ext}`);
    await download.saveAs(path);
    expect(readFileSync(path, "latin1")).toContain(head);
    // REQ-14 : l'écran de fin ramène au choix.
    await dialog.locator("[data-action=again]").click();
  }
  expect(requests).toEqual([]);
});

/** Garde le résultat de l'export tant que `window.holdExport` est vrai : les essais au clavier ne
 *  courent pas contre la fin du calcul. La progression, elle, arrive. */
async function holdExports(page) {
  await page.addInitScript(() => {
    window.holdExport = true;
    const Real = window.Worker;
    window.Worker = class extends Real {
      set onmessage(f) {
        super.onmessage = (e) => (window.holdExport && !("percent" in (e.data ?? {})) ? undefined : f(e));
      }
    };
  });
}

/** Export en cours : le clavier part sur « Annuler », Tab reste dans la fenêtre et y revient, Échap
 *  ne ferme rien. */
async function tabStays(page, dialog) {
  const cancel = dialog.locator("[data-action=cancel-export]");
  await expect(cancel).toBeFocused();
  // La touche qui a lancé l'export, encore enfoncée, ne l'annule pas.
  const held = { key: "Enter", repeat: true, bubbles: true, cancelable: true };
  expect(await cancel.evaluate((b, held) => b.dispatchEvent(new KeyboardEvent("keydown", held)), held)).toBe(false);
  for (const key of ["Tab", "Shift+Tab"]) {
    let back = false;
    for (let i = 0; i < 4 && !back; i++) {
      await page.keyboard.press(key);
      expect(await dialog.evaluate((d) => d.contains(document.activeElement))).toBe(true);
      back = await cancel.evaluate((b) => b === document.activeElement);
    }
    expect(back).toBe(true);
  }
  await page.keyboard.press("Escape");
  await expect(cancel).toBeFocused();
}

test("S14.22 REQ-11 : un export long montre sa progression et s'annule sans rien laisser", async ({ page }) => {
  await holdExports(page);
  await start(page);
  // Projet de référence (deux niveaux et une cave) mis sur des feuilles A0.
  const reference = readFileSync(new URL("../../../tests/corpus/reference/maison-r1-cave.plancraft", import.meta.url));
  await page.evaluate((bytes) => {
    const p = window.plancraft;
    const run = (name, input) => JSON.parse(p.app.call("web_execute", JSON.stringify({ name, input })));
    p.app.putFile("/maison.plancraft", new Uint8Array(bytes));
    p.app.call("web_open", JSON.stringify({ path: "/maison.plancraft" }));
    const doc = p.doc();
    const views = run("view.list", { doc }).views.map((v) => v.view_id);
    for (let i = 0; i < 24; i++) {
      const { sheet_id } = run("sheet.create", { doc, name: `Planche ${i + 1}`, format: "A0", orientation: "landscape" });
      run("viewport.add", { doc, sheet_id, view_id: views[i % views.length], rect_mm: [20, 20, 1140, 700], scale: 50 });
    }
    p.backend.changed();
  }, [...reference]);
  await page.locator("[data-file=print]").click();
  const dialog = page.locator("[data-export-dialog=print]");
  await dialog.locator("[data-print-target=pdf]").click();
  let downloads = 0;
  page.on("download", () => (downloads += 1));

  await dialog.locator("[data-action=export]").click();
  await expect(dialog.locator("[data-progress] progress")).toBeVisible();
  await tabStays(page, dialog);
  await page.keyboard.press("Enter");
  await expect(dialog.locator("[data-export-notice]")).toContainText("Export annulé");
  const status = await page.evaluate(() => window.plancraft.backend.raw("ui_export_status"));
  expect(status.state).toBe("cancelled");
  expect(status.error.code).toBe("cancelled");
  await expect(dialog.locator("[data-progress]")).toHaveCount(0);
  await expect(dialog.locator("h1")).toBeFocused();

  // Relancé jusqu'au bout : la page reste vivante pendant le calcul et le fichier est complet.
  await page.evaluate(() => (window.holdExport = false));
  const seen = page.evaluate(async () => {
    const { app, backend } = window.plancraft;
    // L'avancement se lit à l'arrivée de chaque message du worker, pas une fois par image : sur une
    // machine chargée, tous les messages peuvent arriver entre deux images.
    const percents = new Set();
    const call = app.call.bind(app);
    app.call = (name, args) => {
      const out = call(name, args);
      if (name === "web_export_progress") percents.add(JSON.parse(call("ui_export_status", "{}")).percent);
      return out;
    };
    let frames = 0;
    let state = "running";
    while (state !== "done" && state !== "failed") {
      await new Promise((r) => requestAnimationFrame(r));
      frames += 1;
      state = backend.raw("ui_export_status").state;
    }
    delete app.call;
    return { frames, state, percents: [...percents] };
  });
  const [download] = await Promise.all([
    page.waitForEvent("download", { timeout: 50_000 }),
    dialog.locator("[data-action=export]").click(),
  ]);
  const { state, percents, frames } = await seen;
  expect(state).toBe("done");
  expect(frames).toBeGreaterThan(5);
  expect(percents.some((p) => p > 0 && p < 100)).toBe(true);
  const path = join(mkdtempSync(join(tmpdir(), "plancraft-export-")), "maison.pdf");
  await download.saveAs(path);
  expect(readFileSync(path).subarray(0, 4).toString()).toBe("%PDF");
  expect(downloads).toBe(1);

  // « Partager pour revue » : mêmes feuilles, coupées pendant le travail.
  await page.evaluate(() => (window.holdExport = true));
  await dialog.locator("[data-action=close]").click();
  await page.locator("[data-file=export]").click();
  const review = page.locator("[data-export-dialog=export]");
  await review.locator("[data-family=review]").click();
  await review.locator("[data-action=export]").click();
  await tabStays(page, review);
  await page.keyboard.press("Enter");
  await expect(review.locator("[data-export-notice]")).toContainText("Export annulé");
  await expect(review.locator("h1")).toBeFocused();
});

test("Ctrl+P ouvre le dialogue Imprimer de PlanCraft", async ({ page }) => {
  await start(page);
  await page.locator("canvas").first().focus();
  await page.keyboard.press("Control+p");
  const dialog = page.locator("[data-export-dialog=print]");
  await expect(dialog).toBeVisible();
  const canPrint = await page.evaluate(() => window.plancraft.backend.raw("ui_export_dialog").can_print);
  expect(canPrint).toBe(true);
  // Projet sans feuille : la fenêtre dit d'en créer une, rien à imprimer.
  await expect(dialog.locator("[data-export-hint]")).toBeVisible();
  await expect(dialog.locator("[data-action=print]")).toBeDisabled();
  await dialog.locator("[data-action=close]").click();

  await page.evaluate(() => {
    const p = window.plancraft;
    const run = (name, input) => p.app.call("web_execute", JSON.stringify({ name, input }));
    const doc = p.doc();
    run("sheet.create", { doc, name: "Plan du rez-de-chaussée", format: "A3", orientation: "landscape" });
    run("sheet.create", { doc, name: "Façades", format: "A3", orientation: "landscape" });
    p.backend.changed();
  });
  await page.keyboard.press("Control+p");
  await expect(dialog.locator("[data-sheet-image]")).toHaveCount(2);
  await expect(dialog.locator("[data-print-scale]")).toBeVisible();
  await expect(dialog.locator("[data-action=print]")).toContainText("2");
  await dialog.locator("[data-sheet]").nth(1).uncheck();
  await expect(dialog.locator("[data-action=print]")).toContainText("1");
  // L'une mène à l'autre.
  await dialog.locator("[data-action=close]").click();
  await page.keyboard.press("Control+e");
  await page.locator("[data-export-dialog=export] [data-action=to-print]").click();
  await expect(dialog).toBeVisible();
  await expect(page.locator("[data-export-dialog=export]")).toHaveCount(0);
});

test("#604 : les tableaux et le dossier annoncés par un panneau sont téléchargés", async ({ page }) => {
  await start(page);
  await page.evaluate(async () => {
    const p = window.plancraft;
    const { active } = p.backend.raw("ui_state").levels;
    const call = (command, args) => p.backend.call("ui_call", { command, args });
    await call("wall.create", { level_id: active, points: [[0, 0], [5000, 0], [5000, 4000], [0, 4000]], thickness: 200, closed: true });
    await call("ui.layout.set", { slots: { left: [], right: ["takeoff", "dossier"], bottom: [] } });
  });
  const dir = mkdtempSync(join(tmpdir(), "plancraft-panel-"));
  const saved = async (button, name) => {
    const [download] = await Promise.all([page.waitForEvent("download"), button.click()]);
    expect(download.suggestedFilename()).toBe(name);
    await download.saveAs(join(dir, name));
    return readFileSync(join(dir, name)).subarray(0, 4).toString("latin1");
  };
  const tab = (id) => page.locator(`[data-panel-tab="${id}"] .pick`);
  await tab("takeoff").click();
  const takeoff = page.locator(".takeoff-panel");
  await takeoff.locator("[data-export-format]").selectOption("xlsx");
  expect(await saved(takeoff.locator("[data-export]"), "metres.xlsx")).toBe("PK\u0003\u0004");
  await tab("dossier").click();
  const dossier = page.locator("[data-dossier-panel]");
  // Le dossier donné n'existe pas dans le navigateur : seul le nom du fichier est gardé.
  await dossier.locator("[data-dossier-path]").fill("/ventes/dossier.pdf");
  expect(await saved(dossier.locator("[data-dossier-generate]"), "dossier.pdf")).toBe("%PDF");
});

test("un nom de fichier très long n'élargit pas le dialogue", async ({ page }) => {
  await start(page);
  await page.evaluate((name) => {
    const p = window.plancraft;
    const run = (command, input) => JSON.parse(p.app.call("web_execute", JSON.stringify({ name: command, input })));
    const { doc } = run("project.new", { name });
    run("project.save", { doc, path: "/long.plancraft" });
    p.app.call("web_open", JSON.stringify({ path: "/long.plancraft" }));
    p.backend.changed();
  }, "renovation".repeat(16));
  await page.locator("[data-file=export]").click();
  const dialog = page.locator("[data-export-dialog=export]");
  await dialog.locator("[data-family=mesh]").click();
  const box = async () => {
    const { width, height } = await dialog.boundingBox();
    return { width, height };
  };
  const before = await box();
  await Promise.all([page.waitForEvent("download"), dialog.locator("[data-action=export]").click()]);
  await expect(dialog.locator("[data-written-text]")).toContainText("renovationrenovation");
  // Le navigateur ne sait pas où va le fichier : pas de bouton pour le montrer.
  await expect(dialog.locator("[data-written-reveal]")).toHaveCount(0);
  expect(await box()).toEqual(before);
  const done = dialog.locator("[data-export-done]");
  expect(await done.evaluate((e) => e.scrollWidth - e.clientWidth)).toBe(0);
});

test("À propos : version à copier, ouvert depuis l'accueil, fermé par Échap", async ({ page }) => {
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.locator("[data-file=about]").click();
  const about = page.locator("[data-about-modal]");
  const { version } = await page.evaluate(() =>
    JSON.parse(window.plancraft.app.call("web_execute", JSON.stringify({ name: "app.about", input: {} }))),
  );
  await expect(about.locator("[data-about-version]")).toContainText(version);
  await expect(about.locator("[data-about-copy]")).toBeVisible();
  // Le clavier entre dans la fenêtre, y reste, et revient au bouton.
  await expect(about).toBeFocused();
  for (const key of ["Tab", "Tab", "Tab", "Tab", "Shift+Tab", "Shift+Tab", "Shift+Tab"]) {
    await page.keyboard.press(key);
    expect(await about.evaluate((e) => e !== document.activeElement && e.contains(document.activeElement))).toBe(true);
  }
  await page.keyboard.press("Escape");
  await expect(about).toHaveCount(0);
  await expect(page.locator("[data-file=about]")).toBeFocused();
});

test("barre des fichiers sur une seule ligne à 1024 px", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  const top = async (name) => (await page.locator(`[data-file=${name}]`).boundingBox()).y;
  expect(await top("about")).toBe(await top("new"));
});

test("À propos par-dessus les Préférences : Tab reste dans la fenêtre du dessus", async ({ page }) => {
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.keyboard.press("Control+,");
  await expect(page.locator("[data-prefs-modal]")).toBeVisible();
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "about" }));
  const about = page.locator("[data-about-modal]");
  await expect(about.locator("[data-about-version]")).toBeVisible();
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Tab");
    expect(await about.evaluate((e) => e.contains(document.activeElement))).toBe(true);
  }
  await page.keyboard.press("Escape");
  await expect(about).toHaveCount(0);
  expect(await page.locator("[data-prefs-modal]").evaluate((e) => e.contains(document.activeElement))).toBe(true);
});

test("Imprimer et Exporter au clavier : focus, Tab, Échap, double clic", async ({ page }) => {
  await start(page);
  await page.evaluate(() => {
    const p = window.plancraft;
    const run = (name, input) => p.app.call("web_execute", JSON.stringify({ name, input }));
    run("sheet.create", { doc: p.doc(), name: "Plan", format: "A3", orientation: "landscape" });
    p.backend.changed();
  });
  const opener = page.locator("[data-file=export]");
  const modal = page.getByRole("dialog");
  const inside = () => page.evaluate(() => Boolean(document.activeElement.closest('[role="dialog"]')));
  await opener.focus();
  await page.keyboard.press("Enter");
  await expect(modal).toHaveAccessibleName("Exporter");
  expect(await inside()).toBe(true);
  // Tab fait le tour sans sortir, dans les deux sens.
  await page.keyboard.press("Shift+Tab");
  expect(await inside()).toBe(true);
  for (let i = 0; i < 40; i++) {
    await page.keyboard.press("Tab");
    expect(await inside()).toBe(true);
  }
  // Une page à faire relire porte le nom du fichier téléchargé ; puis le clavier reprend au titre.
  await modal.locator("[data-family=review]").click();
  const [download] = await Promise.all([page.waitForEvent("download"), modal.locator("[data-action=export]").click()]);
  await expect(modal.locator("[data-export-written] h2")).toHaveText(download.suggestedFilename());
  expect(download.suggestedFilename()).toMatch(/\.html$/);
  await modal.locator("[data-action=again]").click();
  await expect(modal.locator("h1")).toBeFocused();
  // Exporter mène à Imprimer : le clavier suit, sous le nouveau nom.
  await modal.locator("[data-action=to-print]").click();
  await expect(modal).toHaveAccessibleName("Imprimer");
  await expect(modal.locator("h1")).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  expect(await inside()).toBe(true);
  await page.keyboard.press("Escape");
  await expect(modal).toHaveCount(0);
  await expect(opener).toBeFocused();
  // Second clic d'un double clic : « Fermer » vient de prendre la place du bouton, rien ne se ferme.
  await page.keyboard.press("Control+p");
  await modal.locator("[data-action=print]").dblclick();
  await expect(modal.locator("[data-export-notice]")).toBeVisible();
  await modal.locator("[data-action=close]").click();
  await expect(modal).toHaveCount(0);
});

test("Exporter au téléphone : réglages montrés, adresse du chantier toujours à l'écran", async ({ page }) => {
  await start(page);
  await page.setViewportSize({ width: 390, height: 780 });
  await page.evaluate(() => {
    const p = window.plancraft;
    const run = (name, input) => JSON.parse(p.app.call("web_execute", JSON.stringify({ name, input })));
    const doc = p.doc();
    run("project.set_info", { doc, site_address: { lines: ["1 rue de l'Exemple"], city: "Ville" } });
    const { titleblock_id } = run("titleblock.list", { doc }).titleblocks.find((b) => b.fields.includes("site_address"));
    const sheet_ids = [];
    for (let i = 0; i < 12; i++) sheet_ids.push(run("sheet.create", { doc, name: `Feuille ${i + 1}`, format: "A3", orientation: "landscape" }).sheet_id);
    run("titleblock.apply", { doc, sheet_ids, titleblock_id });
    p.backend.changed();
    p.backend.call("ui_action", { name: "export" });
  });
  const dialog = page.locator("[data-export-dialog=export]");
  await dialog.locator("[data-family=review]").click();
  await expect(dialog.locator("[data-export-side] h2")).toBeInViewport();
  await expect(dialog.locator("[data-export-address]")).toBeInViewport();
});
