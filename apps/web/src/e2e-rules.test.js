// @vitest-environment node
// Règle de l'essai de bout en bout (S26.3/REQ-01) : jusqu'au contrôle du modèle (REQ-06), le
// scénario passe par la souris et le clavier ; la seule lecture permise est `view.get` (aides de
// pointeur, décision du 2026-12-19).
import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";

const read = (name) => readFileSync(new URL(`../tests/${name}`, import.meta.url), "utf8");

describe("scénario de bout en bout", () => {
  it("REQ-01 : aucun appel au cœur avant le contrôle du modèle", () => {
    const spec = read("e2e-maison.spec.js");
    const check = spec.indexOf("// REQ-06");
    expect(check).toBeGreaterThan(0);
    const drawing = spec.slice(0, check);
    expect(drawing).not.toMatch(/app\.call|backend\.(raw|call)|web_execute/);
  });

  it("REQ-01 : les aides n'appellent que view.get", () => {
    const helpers = read("helpers/plan.js");
    const commands = [...helpers.matchAll(/name: "([a-z_.]+)"/g)].map((m) => m[1]);
    expect(commands).toEqual(["view.get"]);
    expect(helpers.match(/app\.call/g)).toHaveLength(1);
  });
});
