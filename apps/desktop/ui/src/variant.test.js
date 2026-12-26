// S13.3/REQ-05 : sélecteur de variante dans la barre d'outils et fenêtre de comparaison
// côte à côte (2 à 4 variantes avec leurs indicateurs).
import { describe, it, expect } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, variantsFixture } from "./fixtures.js";
import { amount, defaultPick, squareMetres, toggle } from "../../../shared/ui/variant/format.js";

function mount(panel, over = { variants: variantsFixture }) {
  const backend = fakeBackend(appState(over));
  setBackend(backend);
  return { backend, ...render(App, { panel }) };
}

const cards = (c) => [...c.querySelectorAll("[data-variant-card]")].map((n) => n.dataset.variantCard);

describe("sélecteur de variante (S13.3/REQ-05)", () => {
  it("montre la courante et bascule par variant.switch", async () => {
    const { container, backend } = mount("toolbar");
    await waitFor(() => expect(container.querySelector("[data-variant]")).toBeTruthy());
    const select = container.querySelector("[data-variant]");
    expect(select.value).toBe("VA");
    expect([...select.options].map((o) => o.textContent)).toEqual(["Principale", "Option A", "Option B"]);
    await fireEvent.change(select, { target: { value: "VB" } });
    expect(backend.calls).toContainEqual(["ui_switch_variant", { variantId: "VB" }]);
    await fireEvent.click(container.querySelector("[data-action=compare_variants]"));
    expect(backend.calls).toContainEqual(["ui_action", { name: "compare_variants" }]);
  });

  it("reste caché sans autre variante que la principale", async () => {
    const one = { variants: [variantsFixture.variants[0]] };
    const { container } = mount("toolbar", { variants: one });
    await waitFor(() => expect(container.querySelector("[data-levels]")).toBeTruthy());
    expect(container.querySelector("[data-variant]")).toBeNull();
  });
});

describe("comparaison côte à côte (S13.3/REQ-05)", () => {
  it("affiche trois variantes côte à côte avec leurs indicateurs", async () => {
    const { container, backend } = mount("compare");
    await waitFor(() => expect(container.querySelectorAll("[data-variant-card]").length).toBe(3));
    expect(cards(container)).toEqual(["VA", "P0", "VB"]);
    expect(backend.calls).toContainEqual(["ui_compare_variants", { variantIds: ["VA", "P0", "VB"], width: 480, height: 360 }]);
    const p0 = container.querySelector("[data-variant-card=P0]");
    expect(p0.querySelector("[data-figure=habitable]").textContent).toBe("85,4 m²");
    expect(p0.querySelector("[data-figure=floor]").textContent).toBe("92,0 m²");
    expect(p0.querySelector("[data-figure=rooms]").textContent).toBe("5");
    expect(p0.querySelector("[data-figure=cost]").textContent.replace(/\s/g, " ")).toBe("12 345,50 € HT");
    expect(p0.querySelector("img").getAttribute("src")).toMatch(/^data:image\/png;base64,/);
    const vb = container.querySelector("[data-variant-card=VB]");
    expect(vb.querySelector("[data-figure=habitable]").textContent).toBe("non calculé");
    expect(vb.querySelector("img")).toBeNull();
    // La courante est signalée ; les autres s'affichent d'un clic.
    expect(container.querySelector("[data-variant-card=VA] [data-show]")).toBeNull();
    await fireEvent.click(container.querySelector("[data-show=VB]"));
    expect(backend.calls).toContainEqual(["ui_switch_variant", { variantId: "VB" }]);
  });

  it("demande au moins deux variantes", async () => {
    const { container } = mount("compare");
    await waitFor(() => expect(container.querySelectorAll("[data-variant-card]").length).toBe(3));
    await fireEvent.click(container.querySelector("[data-pick=P0]"));
    await waitFor(() => expect(cards(container)).toEqual(["VA", "VB"]));
    await fireEvent.click(container.querySelector("[data-pick=VB]"));
    await waitFor(() => expect(container.querySelector("[data-count]")).toBeTruthy());
    expect(container.querySelector("[data-count]").textContent).toContain("1 choisie");
    expect(container.querySelectorAll("[data-variant-card]").length).toBe(0);
  });

  it("la comparaison défile elle-même : la page du bureau ne défile pas (app.css)", async () => {
    const { container } = mount("compare");
    await waitFor(() => expect(container.querySelector("[data-compare]")).toBeTruthy());
    const style = getComputedStyle(container.querySelector("[data-compare]"));
    expect(style.overflowY).toBe("auto");
    expect(style.minHeight).toMatch(/^0/);
  });

  it("choisit d'office la courante puis les autres, quatre au plus", () => {
    const many = ["A", "B", "C", "D", "E"].map((id) => ({ variant_id: id, active: id === "C" }));
    expect(defaultPick(many)).toEqual(["C", "A", "B", "D"]);
    expect(toggle(many, ["A", "B", "C", "D"], "E")).toEqual(["A", "B", "C", "D"]);
    expect(toggle(many, ["C", "A"], "B")).toEqual(["A", "B", "C"]);
    expect(squareMetres(12_345_678, "fr")).toBe("12,3");
    expect(amount(150, "en")).toBe("1.50");
  });
});
