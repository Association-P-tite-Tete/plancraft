// S25.6 : visite guidée (REQ-05 à REQ-10). Les étapes sont celles de `data/ui/tour.json` et
// les textes ceux de `locales/fr/tour.ftl`.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent } from "@testing-library/svelte";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import Tour from "../../../shared/ui/tour/Tour.svelte";
import { findTarget, nextVisible, shouldOffer, targetId } from "../../../shared/ui/tour/tour.js";
import { translator } from "./lib/i18n.js";

const root = resolve(process.cwd(), "../../..");
const steps = JSON.parse(readFileSync(resolve(root, "data/ui/tour.json"), "utf8")).steps;
const strings = Object.fromEntries(
  readFileSync(resolve(root, "crates/plancraft-i18n/locales/fr/tour.ftl"), "utf8")
    .split("\n")
    .filter((l) => /^[a-z][a-z0-9-]* = /.test(l))
    .map((l) => [l.slice(0, l.indexOf(" = ")), l.slice(l.indexOf(" = ") + 3)]),
);
const t = translator(strings);

/** Zones de l'interface visées par la visite ; `without` : zones absentes du mode courant. */
function areas(without = []) {
  document.body.innerHTML = steps
    .map((s) => targetId(s.target))
    .filter((id) => !without.includes(id))
    .map((id) => `<div data-tour="${id}">${id}</div>`)
    .join("");
}

function mount(props = {}) {
  const calls = [];
  const view = render(Tour, {
    steps,
    t,
    open: true,
    onState: (state, step) => calls.push([state, step]),
    ...props,
  });
  return { ...view, calls, current: () => document.querySelector("[data-tour-step]")?.dataset.tourStep };
}

beforeEach(() => areas());

describe("visite guidée (S25.6)", () => {
  it("compte 6 étapes dans l'ordre et se termine (REQ-06)", async () => {
    const v = mount();
    const seen = [];
    for (let i = 0; i < 6; i++) {
      seen.push(v.current());
      expect(document.querySelector("[data-tour-progress]").textContent).toBe(`Étape ${i + 1} sur 6`);
      await fireEvent.click(document.querySelector("[data-tour-next]"));
    }
    expect(seen).toEqual(["rail", "view", "command_bar", "inspector", "journal", "export"]);
    expect(v.current()).toBeUndefined();
    expect(v.calls).toEqual([["done", 6]]);
    expect(seen.map((id) => strings[`tour-${id.replace("_", "-")}-title`])).not.toContain(undefined);
  });

  it("Entrée passe à l'étape suivante, Précédent revient", async () => {
    const v = mount();
    await fireEvent.keyDown(window, { key: "Enter" });
    expect(v.current()).toBe("view");
    await fireEvent.click(document.querySelector("[data-tour-previous]"));
    expect(v.current()).toBe("rail");
    expect(document.querySelector("[data-tour-previous]").disabled).toBe(true);
  });

  it("Échap à l'étape 2 ferme la visite et enregistre « skipped » (REQ-07)", async () => {
    const v = mount();
    await fireEvent.click(document.querySelector("[data-tour-next]"));
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(v.current()).toBeUndefined();
    expect(v.calls).toEqual([["skipped", 2]]);
  });

  it("Passer ferme la visite (REQ-07)", async () => {
    const v = mount();
    await fireEvent.click(document.querySelector("[data-tour-skip]"));
    expect(v.calls).toEqual([["skipped", 1]]);
  });

  it("relancée, elle repart de la première étape (REQ-09)", async () => {
    const v = mount();
    await fireEvent.click(document.querySelector("[data-tour-next]"));
    await fireEvent.click(document.querySelector("[data-tour-skip]"));
    await v.rerender({ open: true });
    expect(v.current()).toBe("rail");
  });

  it("saute l'étape dont l'élément n'est pas affiché (REQ-10)", async () => {
    areas(["journal"]);
    const v = mount();
    const seen = [];
    while (v.current()) {
      seen.push(v.current());
      await fireEvent.click(document.querySelector("[data-tour-next]"));
    }
    expect(seen).toEqual(["rail", "view", "command_bar", "inspector", "export"]);
    expect(v.calls).toEqual([["done", 6]]);
    // Un élément masqué compte comme absent.
    document.body.innerHTML = `<div hidden><div data-tour="rail"></div></div>`;
    expect(findTarget(steps[0], document)).toBeNull();
    expect(nextVisible(steps, 0, 1, (s) => findTarget(s, document))).toBe(-1);
  });

  it("proposée seulement tant qu'elle n'est ni terminée ni passée (REQ-05, REQ-08)", () => {
    expect(shouldOffer({ state: "new" })).toBe(true);
    expect(shouldOffer({ state: "done" })).toBe(false);
    expect(shouldOffer({ state: "skipped", step: 2 })).toBe(false);
    expect(shouldOffer(undefined)).toBe(false);
  });
});
