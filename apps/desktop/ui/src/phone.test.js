// S14.18 : volets, destinations et bouton Demander du téléphone.
import { describe, it, expect, vi } from "vitest";
import { render, fireEvent } from "@testing-library/svelte";
import PhoneBar from "../../../shared/ui/layout/phone/PhoneBar.svelte";
import PhoneTools from "../../../shared/ui/layout/phone/PhoneTools.svelte";
import { layoutOf, placeOf, surveyTools, titleKey } from "../../../shared/ui/layout/phone/phone.js";
import { palettes } from "./fixtures.js";

const t = (key) => key;

describe("forme téléphone (S14.18)", () => {
  it("prend la même disposition dans une fenêtre trop étroite", () => {
    expect(layoutOf("phone", 844)).toBe("phone");
    expect(layoutOf("desktop", 375)).toBe("phone");
    expect(layoutOf("desktop", 800)).toBe("desktop");
    expect(layoutOf("tablet", 600)).toBe("tablet");
  });

  it("allume la destination du volet ouvert (REQ-02)", async () => {
    expect([null, "tools", "sheets", "journal"].map(placeOf)).toEqual(["plan", "plan", "sheets", "journal"]);
    expect([titleKey("tools"), titleKey("survey")]).toEqual(["nav-tools", "nav-survey"]);
    const open = vi.fn();
    const { container } = render(PhoneBar, { t, open, ask() {}, undo() {} });
    expect([...container.querySelectorAll("[data-nav]")].map((b) => b.dataset.nav)).toEqual(["plan", "survey", "sheets", "journal"]);
    expect(container.querySelector("[aria-current=page]").dataset.nav).toBe("plan");
    await fireEvent.click(container.querySelector("[data-nav=sheets]"));
    expect(open).toHaveBeenCalledWith("sheets");
  });

  it("montre les métiers, puis les outils du métier touché (REQ-04)", async () => {
    const pick = vi.fn();
    const { container } = render(PhoneTools, { trades: palettes.simple, t, pick });
    const trades = [...container.querySelectorAll("[data-trade]")].map((b) => b.dataset.trade);
    expect(trades).toEqual(palettes.simple.map((x) => x.id));
    await fireEvent.click(container.querySelector("[data-trade=structure]"));
    await fireEvent.click(container.querySelector("[data-tool=partition]"));
    expect(pick).toHaveBeenCalledWith("partition");
    await fireEvent.click(container.querySelector("[data-trades-back]"));
    expect(container.querySelectorAll("[data-trade]").length).toBe(trades.length);
  });

  it("ne garde au relevé que les outils offerts", () => {
    const ids = surveyTools(palettes.simple).map((x) => x.id);
    expect(ids).toContain("wall");
    expect(surveyTools([])).toEqual([]);
  });

  it("un appui demande, un appui long dicte, une seule fois (REQ-05)", async () => {
    vi.useFakeTimers();
    const ask = vi.fn();
    const { container } = render(PhoneBar, { t, open() {}, ask, undo() {} });
    const button = container.querySelector("[data-phone=ask]");
    await fireEvent.pointerDown(button);
    await fireEvent.pointerUp(button);
    await fireEvent.click(button);
    expect(ask.mock.calls).toEqual([[false]]);
    await fireEvent.pointerDown(button);
    vi.advanceTimersByTime(600);
    await fireEvent.pointerUp(button);
    await fireEvent.click(button);
    expect(ask.mock.calls).toEqual([[false], [true]]);
    // Le glissement hors du bouton abandonne.
    await fireEvent.pointerDown(button);
    await fireEvent.pointerLeave(button);
    vi.advanceTimersByTime(600);
    expect(ask).toHaveBeenCalledTimes(2);
    vi.useRealTimers();
  });
});
