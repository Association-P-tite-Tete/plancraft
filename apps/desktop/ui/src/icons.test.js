// S14.8 : composant Icône (REQ-01, REQ-02, REQ-07) et noms accessibles par clé (REQ-09).
import { describe, it, expect, vi } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { render, waitFor } from "@testing-library/svelte";
import Icon from "../../../shared/ui/Icon.svelte";
import { markup, ids, nameKey, INK, FALLBACK } from "../../../shared/ui/icons.js";
import { toCss } from "../../../shared/tokens/tokens.js";
import { TOKENS_FILE } from "../../../shared/tokens/vite-plugin.js";
import { translator } from "./lib/i18n.js";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

// Les tests tournent depuis apps/desktop/ui.
const ROOT = resolve(process.cwd(), "../../..");
const read = (rel) => readFileSync(resolve(ROOT, rel), "utf8");

/** Catalogue Fluent réduit à `clé = texte`. */
function catalog(lang) {
  const out = {};
  for (const line of read(`crates/plancraft-i18n/locales/${lang}/icon.ftl`).split("\n")) {
    const m = line.match(/^([a-z0-9-]+) = (.*)$/);
    if (m) out[m[1]] = m[2];
  }
  return out;
}

describe("composant Icône", () => {
  it("affiche le dessin du manifeste par identifiant (REQ-01)", () => {
    const { container } = render(Icon, { id: "door" });
    const svg = container.querySelector("[data-icon=door] svg");
    expect(svg).toBeTruthy();
    const file = read("assets/icons/outils/door.svg");
    expect(svg.getAttribute("viewBox")).toBe("0 0 32 32");
    expect(svg.querySelectorAll("path,rect,circle,line,polyline,polygon").length).toBe(
      (file.match(/<(path|rect|circle|line|polyline|polygon)\b/g) || []).length,
    );
  });

  it("charge les 116 icônes du manifeste", () => {
    expect(ids()).toHaveLength(116);
    for (const id of ids()) expect(markup(id, () => {})).not.toBe(FALLBACK);
  });

  it("montre l'icône de repli et avertit pour un identifiant inconnu (REQ-02)", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const { container } = render(Icon, { id: "inconnu" });
    expect(container.querySelector("[data-icon=inconnu] svg[data-fallback]")).toBeTruthy();
    expect(warn).toHaveBeenCalledWith(expect.stringContaining("inconnu"));
    warn.mockRestore();
  });

  it("remplace l'encre par le jeton ink et garde l'accent (REQ-07)", () => {
    const raw = read("assets/icons/outils/wall.svg");
    expect(raw).toContain(INK);
    const out = markup("wall");
    expect(out).not.toMatch(new RegExp(INK, "i"));
    expect(out).toContain("currentColor");
    const door = markup("metier-door");
    expect(door).toContain("#8A5A1F");
    // La couleur courante de l'icône est le jeton `ink`, clair en thème sombre.
    const { container } = render(Icon, { id: "wall" });
    expect(container.querySelector(".icon")).toBeTruthy();
    expect(toCss(JSON.parse(readFileSync(TOKENS_FILE, "utf8")))).toMatch(
      /:root\[data-theme="dark"\] \{[^}]*--ink: #e6eaee;/,
    );
    expect(read("apps/shared/ui/Icon.svelte")).toContain("color: var(--ink)");
  });

  it("donne un nom accessible issu de la clé icon-<id>-name, en anglais (REQ-09)", () => {
    const t = translator(catalog("en"));
    const { container } = render(Icon, { id: "door", label: t(nameKey("door")) });
    const el = container.querySelector("[data-icon=door]");
    expect(el.getAttribute("role")).toBe("img");
    expect(el.getAttribute("aria-label")).toBe("Door");
    const fr = catalog("fr");
    const en = catalog("en");
    for (const id of ids()) {
      expect(fr[nameKey(id)], id).toBeTruthy();
      expect(en[nameKey(id)], id).toBeTruthy();
    }
  });

  it("nomme les boutons à icône de la barre d'outils par clé (REQ-09)", async () => {
    setBackend(fakeBackend(appState()));
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-action=undo]")).toBeTruthy());
    expect(container.querySelector("[data-action=undo] [role=img]").getAttribute("aria-label")).toBe(
      "icon-undo-name",
    );
    expect(container.querySelector("img")).toBeNull();
    const bar = render(App, { panel: "commandbar" });
    await waitFor(() => expect(bar.container.querySelector("[data-tool=select] [data-icon=select] svg")).toBeTruthy());
    expect(bar.container.querySelector("img")).toBeNull();
  });
});
