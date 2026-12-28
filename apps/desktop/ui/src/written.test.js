// Fin d'un export : nom du fichier et de son dossier, jamais le chemin entier à l'écran.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, waitFor } from "@testing-library/svelte";
import WrittenFile from "../../../shared/ui/export/WrittenFile.svelte";
import { folderLabel, split } from "../../../shared/ui/export/written.js";
import About from "../../../shared/ui/about/About.svelte";
import { setBackend } from "./lib/api.js";
import { translator } from "./lib/i18n.js";

const t = translator({
  "export-dialog-written": "« { $file } » enregistré dans « { $folder } ».",
  "export-dialog-written-file": "« { $file } » enregistré.",
  "export-dialog-downloaded": "« { $file } » téléchargé.",
  "export-dialog-reveal": "Afficher dans le dossier",
  "export-dialog-copy-path": "Copier le chemin",
  "export-dialog-copied": "Chemin copié",
  "export-dialog-folder-downloads": "Téléchargements",
  "about-version": "Version { $version }",
  "about-copy": "Copier la version",
  "about-copied": "Version copiée",
});
const LONG = `/Volumes/${"dossier-tres-long/".repeat(20)}Plans/Maison.pdf`;

let call;
let copied;
beforeEach(() => {
  call = vi.fn(async () => null);
  setBackend({ call, listen: async () => () => {} });
  copied = vi.fn(async () => {});
  vi.stubGlobal("navigator", { ...navigator, platform: "Linux x86_64", clipboard: { writeText: copied } });
});
afterEach(() => vi.unstubAllGlobals());

describe("fichier écrit", () => {
  it("dit le fichier et le dossier, garde le chemin au survol", () => {
    const { container } = render(WrittenFile, { path: LONG, t });
    const text = container.querySelector("[data-written-text]");
    expect(text.textContent).toBe("« Maison.pdf » enregistré dans « Plans ».");
    expect(text.title).toBe(LONG);
    expect(container.textContent).not.toContain("dossier-tres-long");
  });

  it("montre le fichier dans son dossier et copie le chemin", async () => {
    const { container } = render(WrittenFile, { path: LONG, t });
    await fireEvent.click(container.querySelector("[data-written-reveal]"));
    expect(call).toHaveBeenCalledWith("ui_reveal", { path: LONG });
    const copy = container.querySelector("[data-written-copy]");
    await fireEvent.click(copy);
    await waitFor(() => expect(copy.textContent.trim()).toBe("Chemin copié"));
    expect(copied).toHaveBeenCalledWith(LONG);
  });

  it("dit pourquoi le dossier ne s'ouvre pas", async () => {
    call.mockRejectedValue({ code: "file_not_found", message: "Le fichier « Maison.pdf » est introuvable." });
    const { container } = render(WrittenFile, { path: LONG, t });
    await fireEvent.click(container.querySelector("[data-written-reveal]"));
    await waitFor(() => expect(container.querySelector("[role=alert]")?.textContent).toContain("introuvable"));
  });

  it("dans le navigateur, le fichier est téléchargé : ni dossier ni bouton", () => {
    setBackend({ reveals: false, call, listen: async () => () => {} });
    const { container } = render(WrittenFile, { path: "/export/Maison.pdf", t });
    expect(container.textContent.trim()).toBe("« Maison.pdf » téléchargé.");
    expect(container.querySelector("button")).toBeNull();
  });

  it("lit les chemins de chaque système", () => {
    expect(split("C:\\Users\\exemple\\Documents\\Maison.pdf")).toEqual({ file: "Maison.pdf", folder: "Documents" });
    expect(split("/tmp/Maison - revue/")).toEqual({ file: "Maison - revue", folder: "tmp" });
    expect(split("metres.xlsx")).toEqual({ file: "metres.xlsx", folder: null });
    expect(folderLabel("/Users/exemple/Downloads/Maison.pdf", t)).toBe("Téléchargements");
    expect(folderLabel("/Users/exemple/Plans/Downloads/Maison.pdf", t)).toBe("Downloads");
  });
});

describe("À propos", () => {
  it("montre la version, la copie avec le système et ouvre le site", async () => {
    const about = {
      name: "PlanCraft",
      version: "9.8.7",
      system: "macos aarch64",
      summary: "PlanCraft 9.8.7 (macos aarch64)",
      publisher: "P'tite Tête",
      license: "MIT OR Apache-2.0",
      site: "https://plancraft.ptitetete.org",
    };
    call.mockImplementation(async (name) => (name === "ui_call" ? about : null));
    const { container } = render(About, { t });
    await waitFor(() => expect(container.querySelector("[data-about-version]")?.textContent).toBe("Version 9.8.7"));
    expect(call).toHaveBeenCalledWith("ui_call", { command: "app.about", args: {} });
    await fireEvent.click(container.querySelector("[data-about-copy]"));
    await waitFor(() => expect(copied).toHaveBeenCalledWith(about.summary));
    await fireEvent.click(container.querySelector("[data-about-site]"));
    expect(call).toHaveBeenCalledWith("ui_open_url", { url: `${about.site}/` });
  });
});
