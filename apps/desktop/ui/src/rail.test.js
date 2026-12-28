// S14.9 : rail des métiers et palettes, générés depuis les outils du registre (REQ-03 à REQ-06,
// REQ-08). Les palettes viennent de `palette.generated.json`, tenu à jour par un test Rust.
import { describe, it, expect, beforeEach, vi } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, declaredPanels, fakeBackend, palettes } from "./fixtures.js";
import before from "./before-s2425.json";
import { currentTrade, tradeKey } from "../../../shared/ui/rail/rail.js";

const root = resolve(process.cwd(), "../../..");
let backend;

function mount(over = {}) {
  backend = fakeBackend(appState(over));
  setBackend(backend);
  return render(App, { panel: "rail" });
}

const ids = (nodes, attr) => [...nodes].map((n) => n.getAttribute(attr));

beforeEach(() => mount());

describe("rail des métiers (S14.9)", () => {
  it("affiche une pastille par métier, dans l'ordre des jetons (REQ-03)", async () => {
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-trade]")).toBeTruthy());
    expect(ids(container.querySelectorAll("[data-trade]"), "data-trade")).toEqual([
      "structure", "openings", "rooms", "electricity", "water", "hvac", "kitchen_bath", "roof", "dimensions", "layout", "site",
    ]);
    expect(container.querySelector("[data-trade=structure] [data-icon=metier-structure] svg")).toBeTruthy();
  });

  it("montre les outils du métier choisi, triés par rang, avec nom et raccourci (REQ-04)", async () => {
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-trade=electricity]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-trade=electricity]"));
    expect(container.querySelector("[data-palette]").dataset.palette).toBe("electricity");
    const elec = ids(container.querySelectorAll("[data-palette] [data-tool]"), "data-tool");
    expect(elec.slice(0, 6)).toEqual(["outlet", "switch", "light", "panel", "elec-link", "circuit"]);
    // S24.8/REQ-01 : puis un outil par type d'appareil.
    expect(elec.slice(6).every((id) => id.startsWith("elec-"))).toBe(true);
    expect(container.querySelector("[data-tool=outlet] [data-icon=outlet] svg")).toBeTruthy();
    await fireEvent.click(container.querySelector("[data-trade=structure]"));
    expect(container.querySelector("[data-tool=wall] kbd").textContent).toBe("M");
  });

  it("garde tous les outils et les panneaux d'avant la nouvelle présentation (S24.25/REQ-11)", async () => {
    for (const mode of ["advanced", "simple"]) {
      const { container, unmount } = mount({ status: { ...appState().status, mode, palette: palettes[mode] } });
      await waitFor(() => expect(container.querySelector("[data-trade]")).toBeTruthy());
      for (const [trade, tools] of Object.entries(before.tools[mode])) {
        await fireEvent.click(container.querySelector(`[data-trade=${trade}]`));
        const shown = ids(container.querySelectorAll("[data-palette] [data-tool]"), "data-tool");
        expect(tools.filter((id) => !shown.includes(id)), `${mode}, ${trade}`).toEqual([]);
      }
      unmount();
    }
    const panels = declaredPanels().map((p) => p.id);
    expect(before.panels.filter((id) => !panels.includes(id))).toEqual([]);
  });

  it("ouvre la palette Toiture quand le plan de toiture est choisi (S24.23/REQ-06)", async () => {
    const { container } = mount({ levels: { levels: [], active: null, roof: { available: true, shown: true } } });
    await waitFor(() => expect(container.querySelector("[data-palette]")?.dataset.palette).toBe("roof"));
    expect(ids(container.querySelectorAll("[data-palette] [data-tool]"), "data-tool")).toEqual(["roof", "roof-annex", "roof-window", "dormer"]);
  });

  it("masque les outils avancés en mode simple sans déplacer les autres (REQ-05)", async () => {
    const adv = mount();
    await waitFor(() => expect(adv.container.querySelector("[data-tool=wall]")).toBeTruthy());
    const before = ids(adv.container.querySelectorAll("[data-palette] [data-tool]"), "data-tool");
    adv.unmount();
    const { container } = mount({ status: { ...appState().status, mode: "simple", palette: palettes.simple } });
    await waitFor(() => expect(container.querySelector("[data-tool=wall]")).toBeTruthy());
    const after = ids(container.querySelectorAll("[data-palette] [data-tool]"), "data-tool");
    expect(after).not.toContain("lining");
    expect(after.indexOf("wall")).toBe(before.indexOf("wall"));
    expect(after.indexOf("partition")).toBe(before.indexOf("partition"));
    // Chaque outil restant garde l'ordre relatif du mode avancé.
    expect(before.filter((id) => after.includes(id))).toEqual(after);
  });

  it("met l'outil choisi en pastille et le signale à la barre (REQ-06)", async () => {
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-tool=partition]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-tool=partition]"));
    expect(backend.calls).toContainEqual(["ui_set_tool", { name: "partition" }]);

    const s = { status: { ...appState().status, tool: "partition" } };
    const rail = mount(s);
    await waitFor(() => expect(rail.container.querySelector("[data-tool=partition].active")).toBeTruthy());
    expect(rail.container.querySelector("[data-tool=partition]").getAttribute("aria-pressed")).toBe("true");
    rail.unmount();
    setBackend(fakeBackend(appState(s)));
    const bar = render(App, { panel: "commandbar" });
    await waitFor(() => expect(bar.container.querySelector("[data-active-tool=partition]")).toBeTruthy());
  });

  it("ouvre le métier de l'outil actif, puis celui choisi", () => {
    const trades = palettes.advanced;
    expect(currentTrade(trades, undefined, "outlet")).toBe("electricity");
    expect(currentTrade(trades, "water", "outlet")).toBe("water");
    expect(currentTrade(trades, "inconnu", "select")).toBe("structure");
  });

  it("rend actif tout outil déclaré, conduit par son geste (S24.1)", async () => {
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-tool=lining]")).toBeTruthy());
    expect(container.querySelector("[data-tool=lining]").disabled).toBe(false);
    expect(container.querySelector("[data-tool=wall]").disabled).toBe(false);
  });
});

describe("cohérence interface et registre (S14.9/REQ-08)", () => {
  const ftl = (lang) =>
    Object.fromEntries(
      ["tool", "icon", "trade"].flatMap((f) =>
        readFileSync(resolve(root, `crates/plancraft-i18n/locales/${lang}/${f}.ftl`), "utf8")
          .split("\n")
          .map((l) => l.match(/^([a-z][a-z0-9-]*) = (.*)$/))
          .filter(Boolean)
          .map((m) => [m[1], m[2]]),
      ),
    );

  it("chaque bouton d'outil pointe une commande du registre et porte un nom traduit", async () => {
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-trade]")).toBeTruthy());
    const fr = ftl("fr");
    const en = ftl("en");
    let seen = 0;
    for (const trade of container.querySelectorAll("[data-trade]")) {
      await fireEvent.click(trade);
      expect(fr[tradeKey(trade.dataset.trade)], trade.dataset.trade).toBeTruthy();
      expect(en[tradeKey(trade.dataset.trade)], trade.dataset.trade).toBeTruthy();
      for (const button of container.querySelectorAll("[data-palette] [data-tool]")) {
        const command = button.dataset.command;
        expect(existsSync(resolve(root, `docs/commands/${command}.schema.json`)), command).toBe(true);
        expect(fr[`tool-${button.dataset.tool}`], button.dataset.tool).toBeTruthy();
        expect(en[`tool-${button.dataset.tool}`], button.dataset.tool).toBeTruthy();
        seen += 1;
      }
    }
    expect(seen).toBe(palettes.advanced.flatMap((t) => t.tools).length);
  });
});

describe("infobulle des outils (S25.4/REQ-09)", () => {
  it("montre nom, raccourci et première phrase de l'aide après 800 ms de survol", async () => {
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-tool=wall]")).toBeTruthy());
    vi.useFakeTimers();
    try {
      const wall = container.querySelector("[data-tool=wall]");
      await fireEvent.pointerEnter(wall);
      await vi.advanceTimersByTimeAsync(700);
      expect(container.querySelector("[data-hint=wall]")).toBeNull();
      await vi.advanceTimersByTimeAsync(150);
      const hint = container.querySelector("[data-hint=wall]");
      expect(hint).toBeTruthy();
      expect(hint.getAttribute("role")).toBe("tooltip");
      expect(hint.querySelector("kbd").textContent).toBe("M");
      const tool = palettes.advanced.flatMap((x) => x.tools).find((x) => x.id === "wall");
      expect(tool.help).toBeTruthy();
      expect(hint.querySelector("p").textContent).toBe(tool.help);
      await fireEvent.pointerLeave(wall);
      expect(container.querySelector("[data-hint=wall]")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });
});
