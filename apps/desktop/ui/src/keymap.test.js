// S25.3 : onglet Raccourcis des Préférences, écriture et affichage d'un raccourci.
import { describe, it, expect, vi } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import Keymap from "../../../shared/ui/prefs/Keymap.svelte";
import Preferences from "../../../shared/ui/prefs/Preferences.svelte";
import { isCombo, shortcutLabel, shortcutOf, shortcutText } from "../../../shared/ui/a11y/keys.js";
import TOOL_SHORTCUTS from "../../../../crates/plancraft-commands/tests/fixtures/tool_shortcuts.json";
import { pageAction } from "../../../web/src/shortcuts.js";

const key = (k, mods = {}) => ({ key: k, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...mods });

function host() {
  const actions = [
    { id: "tool:wall", context: "plan", label_key: "Mur", group_key: "Structure", default: "M", effective: "M" },
    { id: "tool:door", context: "plan", label_key: "Porte", group_key: "Ouvertures", default: "P", effective: "K" },
    { id: "menu:close", context: "global", label_key: "Fermer", group_key: "Fichier" },
  ];
  return {
    get: vi.fn(async () => ({ actions: structuredClone(actions) })),
    set: vi.fn(async (id, shortcut) => {
      if (shortcut === "CmdOrCtrl+S") throw { code: "shortcut_conflict", message: "CmdOrCtrl+S : Enregistrer" };
      const a = actions.find((x) => x.id === id);
      if (shortcut) a.effective = shortcut;
      else delete a.effective;
    }),
    reset: vi.fn(async (ids) => ids.forEach((id) => (actions.find((x) => x.id === id).effective = actions.find((x) => x.id === id).default))),
    cheatsheet: vi.fn(),
  };
}
const show = async (keymap) => {
  const { container } = render(Keymap, { t: (k) => k, keymap });
  await waitFor(() => expect(container.querySelectorAll("[data-action]")).toHaveLength(3));
  const row = (id) => container.querySelector(`[data-action="${id}"]`);
  return { container, row, button: (id) => row(id).querySelector("[data-keymap-key]") };
};

describe("écriture d'un raccourci", () => {
  it("lettre, Maj, Ctrl ou Cmd, touches de fonction", () => {
    expect(shortcutOf(key("m"))).toBe("M");
    expect(shortcutOf(key("M", { shiftKey: true }))).toBe("M");
    expect(shortcutOf(key("s", { ctrlKey: true }))).toBe("CmdOrCtrl+S");
    expect(shortcutOf(key("S", { metaKey: true, shiftKey: true }))).toBe("CmdOrCtrl+Shift+S");
    // Clavier français : le chiffre se tape avec Maj.
    expect(shortcutOf(key("0", { ctrlKey: true, shiftKey: true }))).toBe("CmdOrCtrl+0");
    expect(shortcutOf(key("F2", { shiftKey: true }))).toBe("Shift+F2");
    expect(shortcutOf(key("Control", { ctrlKey: true }))).toBeNull();
    expect(shortcutOf(key("€", { ctrlKey: true, altKey: true }))).toBeNull();
  });

  it("seules les touches libres vont aux outils", () => {
    expect(isCombo("CmdOrCtrl+K")).toBe(true);
    expect(isCombo("F2")).toBe(true);
    for (const s of ["K", "F1", "F9", "CmdOrCtrl+0", null]) expect(isCombo(s)).toBe(false);
  });

  it("tout raccourci qu'un outil peut prendre est transmis (REQ-07)", () => {
    expect(TOOL_SHORTCUTS.length).toBeGreaterThan(70);
    for (const s of TOOL_SHORTCUTS) {
      const k = s.split("+").at(-1);
      const typed = shortcutOf(key(k, { ctrlKey: s.includes("CmdOrCtrl+"), shiftKey: s.includes("Shift+") }));
      expect(typed).toBe(s);
      expect(isCombo(typed)).toBe(true);
    }
  });

  it("Cmd sur Mac, Ctrl ailleurs (REQ-09)", () => {
    const t = (k) => (k === "keymap-key-shift" ? "Maj" : k);
    expect(shortcutLabel("CmdOrCtrl+Shift+S", t, true)).toBe("Cmd+Maj+S");
    expect(shortcutLabel("CmdOrCtrl+Shift+S", t, false)).toBe("Ctrl+Maj+S");
    expect(shortcutText("Le raccourci CmdOrCtrl+Shift+S sert déjà", t, true)).toBe("Le raccourci Cmd+Maj+S sert déjà");
  });

  it("la page laisse au navigateur ses raccourcis, sauf choix de l'utilisateur", () => {
    const list = (changed) => [
      { action: "new", shortcut: "CmdOrCtrl+N", changed },
      { action: "undo", shortcut: "CmdOrCtrl+Z", changed: false },
      { action: "quit", shortcut: "CmdOrCtrl+K", changed: true },
    ];
    expect(pageAction("CmdOrCtrl+N", list(false))).toBeNull();
    expect(pageAction("CmdOrCtrl+N", list(true))).toBe("new");
    expect(pageAction("CmdOrCtrl+Z", list(false))).toBe("undo");
    expect(pageAction("CmdOrCtrl+K", list(false))).toBeNull();
    expect(pageAction("CmdOrCtrl+Z", undefined)).toBeNull();
  });
});

describe("tableau des raccourcis", () => {
  it("filtre par nom, sans tenir compte des accents ni des majuscules", async () => {
    const { container } = await show(host());
    await fireEvent.input(container.querySelector("[data-keymap-filter]"), { target: { value: "PÔRTE" } });
    expect([...container.querySelectorAll("[data-action]")].map((r) => r.dataset.action)).toEqual(["tool:door"]);
  });

  it("clic, touche : le raccourci change ; Suppr le retire ; Échap ne change rien", async () => {
    const keymap = host();
    const { button } = await show(keymap);
    await fireEvent.click(button("tool:wall"));
    await fireEvent.keyDown(button("tool:wall"), { key: "Escape" });
    expect(keymap.set).not.toHaveBeenCalled();
    await fireEvent.click(button("tool:wall"));
    await fireEvent.keyDown(button("tool:wall"), { key: "j" });
    expect(keymap.set).toHaveBeenLastCalledWith("tool:wall", "J");
    await waitFor(() => expect(button("tool:wall").textContent).toBe("J"));
    await fireEvent.click(button("tool:wall"));
    await fireEvent.keyDown(button("tool:wall"), { key: "Delete" });
    expect(keymap.set).toHaveBeenLastCalledWith("tool:wall", null);
    await waitFor(() => expect(button("tool:wall").textContent).toBe("keymap-none"));
  });

  it("un refus s'affiche sous la ligne, avec la touche du clavier (REQ-04)", async () => {
    const { container, row, button } = await show(host());
    await fireEvent.click(button("tool:wall"));
    await fireEvent.keyDown(button("tool:wall"), { key: "s", ctrlKey: true });
    const said = await waitFor(() => {
      const el = container.querySelector("[data-keymap-refusal]");
      expect(el).toBeTruthy();
      return el;
    });
    expect(said.textContent).toBe("Ctrl+S : Enregistrer");
    expect(row("tool:wall").nextElementSibling.contains(said)).toBe(true);
    expect(button("tool:wall").textContent).toBe("M");
  });

  it("rétablir une ligne changée, ou tout", async () => {
    const keymap = host();
    const { container, row } = await show(keymap);
    expect(row("tool:wall").querySelector("[data-keymap-reset]")).toBeNull();
    const undo = row("tool:door").querySelector("[data-keymap-reset]");
    undo.focus();
    await fireEvent.click(undo);
    expect(keymap.reset).toHaveBeenLastCalledWith(["tool:door"]);
    // Le bouton disparaît, le focus reste sur la ligne.
    await waitFor(() => expect(document.activeElement).toBe(row("tool:door").querySelector("[data-keymap-key]")));
    await fireEvent.click(container.querySelector("[data-keymap-reset-all]"));
    expect(keymap.reset).toHaveBeenLastCalledWith([]);
  });

  it("les onglets se parcourent aux flèches et désignent leur contenu", async () => {
    const form = { groups: [], schema: {}, values: {} };
    const { container } = render(Preferences, { t: (k) => k, form, keymap: { ...host(), note: "Ctrl+N" } });
    const tab = (id) => container.querySelector(`[data-prefs-tab=${id}]`);
    tab("settings").focus();
    await fireEvent.keyDown(tab("settings"), { key: "ArrowRight" });
    expect(document.activeElement).toBe(tab("shortcuts"));
    expect(tab("shortcuts").getAttribute("aria-selected")).toBe("true");
    expect(tab("settings").tabIndex).toBe(-1);
    const panel = container.querySelector("[role=tabpanel]");
    expect(panel.id).toBe(tab("shortcuts").getAttribute("aria-controls"));
    expect(panel.getAttribute("aria-labelledby")).toBe(tab("shortcuts").id);
    expect(container.querySelector("[data-keymap-note]").textContent).toBe("Ctrl+N");
    await fireEvent.keyDown(tab("shortcuts"), { key: "Home" });
    expect(document.activeElement).toBe(tab("settings"));
  });
});
