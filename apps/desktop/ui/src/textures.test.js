// S06.9 : réglage du motif des faces de l'objet choisi, avec un moteur factice.
import { describe, it, expect } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import FaceTextures from "../../../shared/ui/panels/materials/FaceTextures.svelte";
import { swatch } from "../../../shared/ui/panels/materials/textures.js";

const FACE = { face: "covering", material_id: "roof_slate", side_mm: 1320, rotation_deg: 0, offset_mm: [0, 20] };
const t = (k) => k;

function engine(textures) {
  const calls = [];
  const call = async (command, args) => {
    calls.push([command, args]);
    return command === "material.pick" ? { material_id: null, source: "construction", ...(textures ? { textures } : {}) } : {};
  };
  return { call, sets: () => calls.filter(([c]) => c === "material.texture.set").map(([, a]) => a) };
}

describe("motif des faces (FaceTextures.svelte)", () => {
  it("règle la taille, la rotation et le décalage de la face", async () => {
    const e = engine([FACE]);
    const { container: c } = render(FaceTextures, { call: e.call, t, objectId: "r1" });
    await waitFor(() => expect(c.querySelector("[data-texture-face=covering]")).toBeTruthy());
    expect(c.querySelector("[data-texture-scale]").value).toBe("1320");
    await fireEvent.change(c.querySelector("[data-texture-scale]"), { target: { value: "600" } });
    await fireEvent.change(c.querySelector("[data-texture-rotation]"), { target: { value: "90" } });
    await fireEvent.change(c.querySelector("[data-texture-offset=x]"), { target: { value: "150" } });
    await fireEvent.change(c.querySelector("[data-texture-scale]"), { target: { value: "" } });
    await fireEvent.click(c.querySelector("[data-texture-reset]"));
    const at = { object_id: "r1", face: "covering" };
    expect(e.sets()).toEqual([
      { ...at, scale_mm: 600 },
      { ...at, rotation_deg: 90 },
      { ...at, offset_mm: [150, 20] },
      { ...at, scale_mm: null },
      { ...at, reset: true },
    ]);
  });

  it("mode simple : la taille seule", async () => {
    const { container: c } = render(FaceTextures, { call: engine([FACE]).call, t, objectId: "r1", mode: "simple" });
    await waitFor(() => expect(c.querySelector("[data-texture-scale]")).toBeTruthy());
    expect(c.querySelector("[data-texture-rotation]")).toBeNull();
    expect(c.querySelector("[data-texture-offset]")).toBeNull();
  });

  it("rien pour un objet sans motif", async () => {
    const { container: c } = render(FaceTextures, { call: engine(null).call, t, objectId: "w1" });
    await new Promise((r) => setTimeout(r, 0));
    expect(c.querySelector("[data-face-textures]")).toBeNull();
  });
});

describe("vignettes (textures.js)", () => {
  it("texture fournie : son image ; texture du projet ou aucune : la couleur", () => {
    const color = "#565d66";
    expect(swatch({ color, texture: { source: "builtin", texture_id: "roof_slate" } })).toMatch(/roof_slate.* #565d66$/);
    expect(swatch({ color, texture: { source: "asset", texture_id: "roof_slate" } })).toBe(color);
    expect(swatch({ color })).toBe(color);
  });
});
