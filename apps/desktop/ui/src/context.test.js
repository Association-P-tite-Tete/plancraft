// S24.17 : menu contextuel de la sélection (REQ-11).
import { describe, it, expect, vi } from "vitest";
import { render, fireEvent } from "@testing-library/svelte";
import ContextMenu from "../../../shared/ui/context/ContextMenu.svelte";

const entries = [
  { id: "duplicate", label: "Dupliquer", shortcut: "Ctrl+D", enabled: true },
  { id: "mirror", label: "Symétrie", enabled: true },
  { id: "array", label: "Réseau", enabled: true, children: [{ id: "array:3", label: "3 exemplaires", enabled: true }] },
  { id: "delete", label: "Supprimer", shortcut: "Suppr", enabled: false },
  { id: "properties", label: "Propriétés", enabled: true },
];

function menu() {
  const onaction = vi.fn();
  const onclose = vi.fn();
  const { container } = render(ContextMenu, { entries, x: 10, y: 20, label: "Sélection", onaction, onclose });
  const entry = (id) => container.querySelector(`[data-entry="${id}"]`);
  return { container, onaction, onclose, entry };
}

describe("menu contextuel", () => {
  it("montre les cinq entrées et leurs raccourcis (REQ-11)", () => {
    const { container, entry } = menu();
    expect([...container.querySelectorAll("[data-entry] > span:first-child")].map((s) => s.textContent)).toEqual([
      "Dupliquer", "Symétrie", "Réseau", "Supprimer", "Propriétés",
    ]);
    expect(entry("duplicate").querySelector("kbd").textContent).toBe("Ctrl+D");
    expect(entry("delete").disabled).toBe(true);
    expect(document.activeElement).toBe(entry("duplicate"));
  });

  it("rend l'action choisie et se ferme", async () => {
    const { onaction, onclose, entry } = menu();
    await fireEvent.click(entry("duplicate"));
    expect(onaction).toHaveBeenCalledWith("duplicate");
    expect(onclose).toHaveBeenCalledOnce();
  });

  it("ouvre le sous-menu du réseau", async () => {
    const { onaction, onclose, entry } = menu();
    expect(entry("array:3")).toBeNull();
    await fireEvent.click(entry("array"));
    expect(onclose).not.toHaveBeenCalled();
    await fireEvent.click(entry("array:3"));
    expect(onaction).toHaveBeenCalledWith("array:3");
  });

  it("se parcourt au clavier et se ferme par Échap ou un clic ailleurs", async () => {
    const { container, onaction, onclose, entry } = menu();
    await fireEvent.keyDown(entry("duplicate"), { key: "ArrowDown" });
    expect(document.activeElement).toBe(entry("mirror"));
    await fireEvent.keyDown(entry("mirror"), { key: "Escape" });
    expect(onclose).toHaveBeenCalledOnce();
    await fireEvent.pointerDown(container.querySelector("[data-context-away]"));
    expect(onclose).toHaveBeenCalledTimes(2);
    expect(onaction).not.toHaveBeenCalled();
  });
});
