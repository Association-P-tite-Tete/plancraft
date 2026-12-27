// Aides de pointeur pour les essais de bout en bout (S26.3) : positions données en mm du projet,
// converties en pixels de la page à partir de `view.get`, lu une seule fois.
import { expect } from "@playwright/test";

/** Numéro de la dernière image présentée par l'application (`html[data-frame]`). */
export async function frame(page) {
  return Number((await page.locator("html").getAttribute("data-frame")) ?? 0);
}

/** Attend qu'une nouvelle image soit présentée après `action` (jamais de délai fixe). */
export async function drawn(page, action) {
  const before = await frame(page);
  await action();
  await expect.poll(() => frame(page)).toBeGreaterThan(before);
}

/**
 * Repère de la vue plan : seule lecture d'état permise avant la fin du dessin (décision du
 * 2026-12-19). Rend `at([x, y])`, le pixel de la page sous un point du projet en mm.
 */
export async function planFrame(page) {
  const view = await page.evaluate(() => {
    const p = window.plancraft;
    const input = { doc: p.doc(), view_id: "plan" };
    return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: "view.get", input })));
  });
  const canvas = page.locator("canvas").first();
  const box = await canvas.boundingBox();
  const [xmin, ymin, xmax, ymax] = view.visible;
  // `visible` couvre la zone de dessin en pixels de l'appareil ; la boîte est en pixels CSS.
  const kx = box.width / (xmax - xmin);
  const ky = box.height / (ymax - ymin);
  return {
    at: ([x, y]) => [box.x + (x - xmin) * kx, box.y + (ymax - y) * ky],
  };
}

/** Pointeur au-dessus d'un point du projet, en quelques pas comme une vraie souris. */
export async function hover(page, plan, p) {
  const [x, y] = plan.at(p);
  await page.mouse.move(x, y, { steps: 4 });
}

/** Clic gauche sur un point du projet. */
export async function click(page, plan, p) {
  await hover(page, plan, p);
  await drawn(page, () => page.mouse.click(...plan.at(p)));
}

/** Longueur tapée au clavier puis Entrée, pointeur déjà dans la direction voulue. */
export async function type(page, text) {
  await page.keyboard.type(text);
  await drawn(page, () => page.keyboard.press("Enter"));
}
