// Vignettes des textures fournies (S06.9) : images de `assets/textures`, une URL par identifiant.
const files = import.meta.glob("../../../../../assets/textures/*.png", { eager: true, query: "?url", import: "default" });
const urls = new Map(Object.entries(files).map(([path, url]) => [path.split("/").pop().replace(/\.png$/, ""), url]));

/** Fond CSS de la pastille d'un matériau de `material.list` : sa texture fournie sur sa couleur,
 * ou la couleur seule. */
export function swatch(material) {
  const x = material?.texture;
  const url = x?.source === "builtin" ? urls.get(x.texture_id) : undefined;
  return url ? `url("${url}") 0 0 / 48px ${material.color}` : material.color;
}
