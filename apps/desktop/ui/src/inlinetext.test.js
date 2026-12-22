// S24.10 : champ de texte en place, montré par la barre de commande du bureau.
import { describe, it, expect } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

async function mount(inline_text) {
  const state = appState();
  state.status = { ...state.status, inline_text };
  const backend = fakeBackend(state);
  setBackend(backend);
  const { container } = render(App, { panel: "commandbar" });
  await waitFor(() => expect(container.querySelector("[data-inline-text]")).toBeTruthy());
  return { backend, input: container.querySelector("[data-inline-text]") };
}

describe("texte en place (S24.10)", () => {
  it("prend le clavier et envoie le texte à Entrée (REQ-09)", async () => {
    const { backend, input } = await mount({ at: [10, 20], text: "" });
    expect(document.activeElement).toBe(input);
    input.value = "Placard";
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(backend.calls).toContainEqual(["ui_annotation_text", { text: "Placard" }]);
  });

  it("ouvre le texte en cours ; Échap abandonne, Maj+Entrée va à la ligne (REQ-12)", async () => {
    const { backend, input } = await mount({ at: [10, 20], text: "2,40 env." });
    expect(input.value).toBe("2,40 env.");
    await fireEvent.keyDown(input, { key: "Enter", shiftKey: true });
    expect(backend.calls.some(([c]) => c === "ui_annotation_text")).toBe(false);
    await fireEvent.keyDown(input, { key: "Escape" });
    expect(backend.calls.some(([c]) => c === "ui_cancel_text")).toBe(true);
  });
});
