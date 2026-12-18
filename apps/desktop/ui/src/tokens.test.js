// S14.7 : variables de style générées depuis design/tokens.json (REQ-02), polices embarquées
// (REQ-05), thème appliqué sans rechargement (REQ-06).
import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { render, waitFor } from "@testing-library/svelte";
import { toCss, colors, varName } from "../../../shared/tokens/tokens.js";
import { css, TOKENS_FILE } from "../../../shared/tokens/vite-plugin.js";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

const tokens = JSON.parse(readFileSync(TOKENS_FILE, "utf8"));

describe("jetons de design", () => {
  it("génère une variable par jeton, en clair et en sombre (REQ-02)", () => {
    const out = toCss(tokens);
    expect(out).toContain("--trade-electricity: #c2410c;");
    expect(out).toContain("--trade-kitchen-bath: #0f766e;");
    expect(out).toContain('--font-mono: "JetBrains Mono"');
    expect(out).toMatch(/:root\[data-theme="dark"\] \{[^}]*--ink: #e6eaee;/);
    expect(out).toMatch(/@media \(prefers-color-scheme: dark\) \{\s*:root\[data-theme="system"\]/);
    expect(Object.keys(colors(tokens))).toContain("surface.paper");
    expect(varName("phase.demolished_outline")).toBe("--phase-demolished-outline");
  });

  it("suit le fichier de jetons sans copie manuelle (REQ-02)", () => {
    const changed = structuredClone(tokens);
    changed.trade.water.light = "#0A6ACA";
    expect(toCss(changed)).toContain("--trade-water: #0a6aca;");
  });

  it("embarque les polices sans adresse réseau (REQ-05)", () => {
    const out = css();
    for (const family of ["Space Grotesk", "Inter", "JetBrains Mono"]) {
      expect(out).toContain(`font-family: "${family}"`);
    }
    expect(out).not.toMatch(/url\(["']?(https?:)?\/\//);
    expect(out).toMatch(/assets\/fonts\/inter\/Inter-Variable\.ttf/);
  });

  it("pose le thème choisi sur la racine (REQ-06)", async () => {
    const s = appState();
    s.status.theme = "dark";
    setBackend(fakeBackend(s));
    render(App, { panel: "status" });
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe("dark"));
  });
});
