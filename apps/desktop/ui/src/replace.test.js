// S14.6 : « Remplacer partout » dans le panneau latéral, piloté avec un moteur factice.
import { describe, it, expect } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

const replace = {
  source: { model_id: "opening:swing:830x2040", name: "Battante 830 × 2040" },
  category: "door",
  count: 6,
  targets: [
    { model_id: "opening:swing:930x2040", name: "Battante 930 × 2040" },
    { model_id: "opening:pocket:830x2040", name: "Galandage 830 × 2040" },
  ],
};

function backendWith(state) {
  const b = fakeBackend(state);
  const call = b.call;
  b.call = async (cmd, args) => {
    if (cmd === "ui_replace_all") {
      b.calls.push([cmd, args]);
      return { replaced: 5, skipped: [{ object_id: "x", reason: "does_not_fit" }] };
    }
    return call(cmd, args);
  };
  return b;
}

describe("remplacer partout", () => {
  it("propose les modèles de la même catégorie et appelle object.replace_all avec la portée", async () => {
    const b = backendWith(appState({ replace }));
    setBackend(b);
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-replace-all]")).toBeTruthy());
    expect(container.querySelector(".source").textContent).toBe("Modèle : Battante 830 × 2040 (6 dans le projet)");
    const target = container.querySelector("[data-replace-target]");
    expect([...target.options].map((o) => o.textContent)).toEqual(["Battante 930 × 2040", "Galandage 830 × 2040"]);
    await fireEvent.change(target, { target: { value: "opening:pocket:830x2040" } });
    await fireEvent.change(container.querySelector("[data-replace-scope]"), { target: { value: "level" } });
    await fireEvent.click(container.querySelector("[data-replace-apply]"));
    expect(b.calls).toContainEqual(["ui_replace_all", { target: "opening:pocket:830x2040", scope: "level" }]);
    await waitFor(() => expect(container.querySelector("[data-replace-result]")).toBeTruthy());
    expect(container.querySelector("[data-replace-result]").textContent.trim()).toBe(
      "5 remplacé(s), 1 laissé(s) : le modèle ne tient pas.",
    );
  });

  it("n'apparaît pas sans objet ni ouverture sélectionné", async () => {
    setBackend(backendWith(appState({ replace: null })));
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("form")).toBeTruthy());
    expect(container.querySelector("[data-replace-all]")).toBeNull();
  });

  it("signale l'absence de modèle cible", async () => {
    setBackend(backendWith(appState({ replace: { ...replace, targets: [] } })));
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-replace-all]")).toBeTruthy());
    expect(container.textContent).toContain("Aucun autre modèle de cette catégorie.");
    expect(container.querySelector("[data-replace-apply]")).toBeNull();
  });
});
