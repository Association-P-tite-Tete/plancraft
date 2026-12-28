// S25.8 : bandeau de mise à jour de la barre d'état.
import { afterEach, expect, it } from "vitest";
import { cleanup, fireEvent, render, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

const strings = {
  "update-band": "Mise à jour",
  "update-up-to-date": "PlanCraft est à jour.",
  "update-available": "La version { $version } est disponible.",
  "update-restart": "La version { $version } est installée.",
  "update-action-install": "Installer",
  "update-action-notes": "Notes",
  "update-action-later": "Plus tard",
  "update-action-close": "Fermer",
  "update-action-restart": "Redémarrer",
};
const found = {
  state: "available", version: "0.2.0", notes_url: "https://example.org", can_install: true, error: null,
};
afterEach(cleanup);

async function mount(update, panel = "status") {
  const state = appState();
  state.strings = { ...state.strings, ...strings };
  state.update = update;
  const backend = fakeBackend(state);
  setBackend(backend);
  const view = render(App, { props: { panel } });
  await waitFor(() => expect(view.container.querySelector(".panel")).not.toBeNull());
  const names = () => [...view.container.querySelectorAll("[data-update] button")].map((b) => b.textContent);
  const said = () => view.container.querySelector("[role=status][data-update-announce]")?.textContent;
  return { ...view, backend, names, said, band: () => view.container.querySelector("[data-update]") };
}

it("REQ-04 annonce la version, avec Installer, Notes et Plus tard", async () => {
  const { said, names, backend, getByText } = await mount(found);
  expect(said()).toBe("La version 0.2.0 est disponible.");
  expect(names()).toEqual(["Installer", "Notes", "Plus tard"]);
  // REQ-06 : rien ne part sans un clic.
  const sent = () => backend.calls.filter((c) => JSON.stringify(c).includes("update_"));
  expect(sent()).toEqual([]);
  for (const [label, action] of [["Notes", "update_notes"], ["Installer", "update_install"], ["Plus tard", "update_later"]]) {
    await fireEvent.click(getByText(label));
    await waitFor(() => expect(JSON.stringify(sent().at(-1))).toContain(action));
  }
});

it("une copie qui ne s'installe pas elle-même n'a pas de bouton Installer", async () => {
  expect((await mount({ ...found, can_install: false })).names()).toEqual(["Notes", "Plus tard"]);
});

it("montre l'erreur et propose encore l'installation", async () => {
  const { said, names } = await mount({ ...found, error: "La signature n'est pas valable." });
  expect(said()).toBe("La signature n'est pas valable.");
  expect(names()).toContain("Installer");
});

it("réponses du menu et redémarrage", async () => {
  expect((await mount({ state: "up_to_date" })).names()).toEqual(["Fermer"]);
  cleanup();
  expect((await mount({ ...found, state: "restart" })).names()).toEqual(["Redémarrer", "Plus tard"]);
});

it("pas de bandeau sans mise à jour, ni ailleurs que dans la barre d'état", async () => {
  const { band, said } = await mount(null);
  expect(band()).toBeNull();
  // La zone lue par les lecteurs d'écran est déjà là, vide.
  expect(said()).toBe("");
  cleanup();
  expect((await mount(found, "toolbar")).band()).toBeNull();
});
