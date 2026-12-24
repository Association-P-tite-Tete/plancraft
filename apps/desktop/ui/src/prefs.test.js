// S25.2 : fenêtre Préférences générée depuis prefs.schema (REQ-13), application immédiate.
import { describe, it, expect } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

const form = {
  schema: {
    type: "object",
    properties: {
      language: { type: "string", enum: ["en", "fr"], default: "fr", "x-plancraft-label": "prefs-language" },
      theme: { type: "string", enum: ["light", "dark", "system"], default: "system", "x-plancraft-label": "prefs-theme" },
      "grid.visible": { type: "boolean", default: true, "x-plancraft-label": "prefs-grid-visible" },
      "autosave.interval_s": { type: "integer", minimum: 30, maximum: 3600, default: 120, "x-plancraft-label": "prefs-autosave-interval-s" },
    },
  },
  groups: [
    { id: "general", label_key: "prefs-group-general", keys: ["language"] },
    { id: "appearance", label_key: "prefs-group-appearance", keys: ["theme"] },
    { id: "drawing", label_key: "prefs-group-drawing", keys: ["grid.visible"] },
    { id: "autosave", label_key: "prefs-group-autosave", keys: ["autosave.interval_s"] },
  ],
  values: { language: "fr", theme: "system", "grid.visible": true, "autosave.interval_s": 120 },
  defaults: [],
};

function backend() {
  const b = fakeBackend(appState());
  const call = b.call;
  b.call = async (cmd, args) => {
    if (cmd === "ui_prefs") {
      b.calls.push([cmd, args]);
      return form;
    }
    return call(cmd, args);
  };
  return b;
}

describe("fenêtre Préférences", () => {
  it("un groupe par `groups`, un champ par clé, selon le schéma (REQ-13)", async () => {
    setBackend(backend());
    const { container } = render(App, { panel: "prefs" });
    await waitFor(() => expect(container.querySelector("[data-prefs]")).toBeTruthy());
    const groups = [...container.querySelectorAll("[data-prefs-group]")].map((g) => g.dataset.prefsGroup);
    expect(groups).toEqual(["general", "appearance", "drawing", "autosave"]);
    expect(container.querySelector("[data-pref=theme] select")).toBeTruthy();
    expect(container.querySelector("[data-pref='grid.visible'] input[type=checkbox]")).toBeTruthy();
    const n = container.querySelector("[data-pref='autosave.interval_s'] input[type=number]");
    expect(n.min).toBe("30");
    expect(n.max).toBe("3600");
  });

  it("chaque champ s'applique tout de suite, « Rétablir » remet le groupe (REQ-03, REQ-06, REQ-11)", async () => {
    const b = backend();
    setBackend(b);
    const { container } = render(App, { panel: "prefs" });
    await waitFor(() => expect(container.querySelector("[data-prefs]")).toBeTruthy());
    const lang = container.querySelector("[data-pref=language] select");
    lang.value = "en";
    await fireEvent.change(lang);
    expect(b.calls).toContainEqual(["ui_set_pref", { key: "language", value: "en" }]);
    const n = container.querySelector("[data-pref='autosave.interval_s'] input");
    n.value = "300";
    await fireEvent.change(n);
    expect(b.calls).toContainEqual(["ui_set_pref", { key: "autosave.interval_s", value: 300 }]);
    await fireEvent.click(container.querySelector("[data-prefs-reset=appearance]"));
    expect(b.calls).toContainEqual(["ui_reset_prefs", { keys: ["theme"] }]);
  });

  it("le formulaire défile lui-même : la page du bureau ne défile pas (app.css)", async () => {
    setBackend(backend());
    const { container } = render(App, { panel: "prefs" });
    await waitFor(() => expect(container.querySelector("[data-prefs]")).toBeTruthy());
    const style = getComputedStyle(container.querySelector("[data-prefs]"));
    expect(style.overflowY).toBe("auto");
    expect(style.minHeight).toMatch(/^0/);
  });
});
