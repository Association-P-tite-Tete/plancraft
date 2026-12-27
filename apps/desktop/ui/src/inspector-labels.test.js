// Libellés de l'inspecteur : dans la langue de l'interface, jamais la description française du
// schéma, pour les objets montrés par le guide utilisateur.
import { describe, it, expect } from "vitest";
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { translator, valueLabel } from "./lib/i18n.js";

const root = resolve(process.cwd(), "../../..");
const read = (path) => readFileSync(resolve(root, path), "utf8");
/** Seules ces clés arrivent dans l'interface : un texte hors de cette liste y resterait inconnu. */
const PREFIXES = [...read("crates/plancraft-desktop/src/lib.rs").match(/pub const UI_PREFIXES[^=]*= &\[([\s\S]*?)\n\];/)[1].matchAll(/^\s*"([^"]+)",/gm)].map((m) => m[1]);
const catalogue = (lang) =>
  Object.fromEntries(
    ["inspector", "opening", "elec", "plumb", "room", "kitchen", "lot", "defect", "roof", "dormer", "slab", "tool", "hvac"].flatMap((domain) =>
      [...read(`crates/plancraft-i18n/locales/${lang}/${domain}.ftl`).matchAll(/^([a-z][\w-]*) = (.*)$/gm)].map((m) => [m[1], m[2]]),
    ).filter(([key]) => PREFIXES.some((p) => key.startsWith(p))),
  );
/** Valeurs des listes fermées d'un champ `p` du schéma `input`. */
function choices(input, p) {
  const ref = (p.$ref ?? p.anyOf?.find((x) => x.$ref)?.$ref ?? "").split("/").pop();
  const def = input.$defs?.[ref] ?? p;
  return def.enum ?? (def.oneOf ?? []).map((o) => o.const).filter(Boolean);
}
/** Commandes des outils : leurs champs sont les réglages de la barre de commande. */
const TOOLS = [...new Set([...read("crates/plancraft-commands/src/tools.rs").matchAll(/"([a-z_]+(?:\.[a-z_]+)+)"/g)].map((m) => m[1]))]
  .filter((c) => existsSync(resolve(root, `docs/commands/${c}.schema.json`)));
const COMMANDS = ["hvac.update", "wall.update", "opening.update", "elec.update", "plumb.fixture.update", "room.update", "stair.update", "plumb.pipe.update", "dimension.update"];

describe.each(["fr", "en"])("libellés de l'inspecteur (%s)", (lang) => {
  const strings = catalogue(lang);
  const t = translator(strings);

  it.each(COMMANDS)("%s : chaque champ et chaque valeur ont un libellé", (command) => {
    const { input } = JSON.parse(read(`docs/commands/${command}.schema.json`));
    const id = input.required.find((n) => n !== "doc");
    const fields = Object.keys(input.properties).filter((n) => n !== "doc" && n !== id);
    expect(fields.filter((n) => !strings[`inspector-field-${n}`])).toEqual([]);
    const values = fields.flatMap((n) => choices(input, input.properties[n]));
    expect(values.filter((v) => valueLabel(t, command, v, null) === null)).toEqual([]);
  });

  it("chaque valeur d'une liste de la barre de commande a un libellé", () => {
    expect(TOOLS.length).toBeGreaterThan(30);
    const bare = TOOLS.flatMap((command) => {
      const { input } = JSON.parse(read(`docs/commands/${command}.schema.json`));
      const values = Object.values(input.properties).flatMap((p) => choices(input, p));
      return values.filter((v) => valueLabel(t, command, v, null) === null).map((v) => `${command} ${v}`);
    });
    expect(bare).toEqual([]);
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

it.each(["fr", "en"])("sous-objets et autres domaines (%s)", (lang) => {
  const t = translator(catalogue(lang));
  const name = (command, value) => valueLabel(t, command, value, null);
  const same = [
    ["kitchen.appliance.place", "fridge", "kitchen-appliance-kind-fridge"],
    ["kitchen.appliance.place", "hob", "kitchen-appliance-kind-hob"],
    ["kitchen.cutout.add", "sink", "kitchen-appliance-kind-sink"],
    ["kitchen.cutout.add", "other", "inspector-value-other"],
    ["kitchen.cabinet.place", "sink", "kitchen-cabinet-kind-sink"],
    ["kitchen.cabinet.place", "wall", "kitchen-cabinet-kind-wall"],
    ["lot.create", "cellar", "lot-kind-cellar"],
    ["lot.update", "common_part", "lot-kind-common-part"],
    ["defect.update", "other", "defect-kind-other"],
    ["elec.circuit.update", "worktop_sockets", "elec-circuit-usage-worktop_sockets"],
    ["elec.circuit.create", "other", "elec-circuit-usage-other"],
    ["sketch.update", "wc", "room-usage-wc"],
    // Commande sans domaine connu : la recherche passe par tous les domaines.
    ["level.update", "cellar", "room-usage-cellar"],
  ];
  for (const [command, value, key] of same) {
    expect(t(key), key).not.toBe(key);
    expect(name(command, value), `${command} ${value}`).toBe(t(key));
  }
});

it("valeur sans libellé : texte de repli", () => {
  expect(valueLabel(translator({}), "window.place", "tilt_turn", "repli")).toBe("repli");
  expect(valueLabel(translator({ "opening-kind-tilt-turn": "Oscillo-battante" }), "window.place", "tilt_turn", "repli")).toBe("Oscillo-battante");
});
