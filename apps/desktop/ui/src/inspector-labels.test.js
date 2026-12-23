// Libellés de l'inspecteur : dans la langue de l'interface, jamais la description française du
// schéma, pour les objets montrés par le guide utilisateur.
import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { translator, valueLabel } from "./lib/i18n.js";

const root = resolve(process.cwd(), "../../..");
const read = (path) => readFileSync(resolve(root, path), "utf8");
const catalogue = (lang) =>
  Object.fromEntries(
    ["inspector", "opening", "elec", "plumb", "room"].flatMap((domain) =>
      [...read(`crates/plancraft-i18n/locales/${lang}/${domain}.ftl`).matchAll(/^([a-z][\w-]*) = (.*)$/gm)].map((m) => [m[1], m[2]]),
    ),
  );
const COMMANDS = ["wall.update", "opening.update", "elec.update", "plumb.fixture.update", "room.update"];

describe.each(["fr", "en"])("libellés de l'inspecteur (%s)", (lang) => {
  const strings = catalogue(lang);
  const t = translator(strings);

  it.each(COMMANDS)("%s : chaque champ et chaque valeur ont un libellé", (command) => {
    const { input } = JSON.parse(read(`docs/commands/${command}.schema.json`));
    const id = input.required.find((n) => n !== "doc");
    const fields = Object.keys(input.properties).filter((n) => n !== "doc" && n !== id);
    expect(fields.filter((n) => !strings[`inspector-field-${n}`])).toEqual([]);
    const values = fields.flatMap((n) => {
      const p = input.properties[n];
      const ref = (p.$ref ?? p.anyOf?.find((x) => x.$ref)?.$ref ?? "").split("/").pop();
      const def = input.$defs?.[ref] ?? p;
      return def.enum ?? (def.oneOf ?? []).map((o) => o.const).filter(Boolean);
    });
    expect(values.filter((v) => valueLabel(t, command, v, null) === null)).toEqual([]);
  });
});

it("même valeur, nom du domaine de la commande", () => {
  const fr = translator(catalogue("fr"));
  expect(valueLabel(fr, "room.update", "wc", null)).toBe(fr("room-usage-wc"));
  expect(valueLabel(fr, "plumb.fixture.update", "wc", null)).toBe(fr("plumb-fixture-kind-wc"));
  expect(fr("room-usage-wc")).not.toBe(fr("plumb-fixture-kind-wc"));
  expect(valueLabel(fr, "elec.update", "water_heater", null)).toBe(fr("elec-kind-water-heater"));
  expect(valueLabel(fr, "plumb.fixture.update", "water_heater", null)).toBe(fr("plumb-fixture-kind-water_heater"));
  expect(valueLabel(fr, "wall.update", "left", null)).toBe("Face gauche");
});

it("valeur sans libellé : texte de repli", () => {
  expect(valueLabel(translator({}), "window.place", "tilt_turn", "repli")).toBe("repli");
  expect(valueLabel(translator({ "opening-kind-tilt-turn": "Oscillo-battante" }), "window.place", "tilt_turn", "repli")).toBe("Oscillo-battante");
});
