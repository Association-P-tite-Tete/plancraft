// Panneau Désordres (S24.19) : logique sans affichage. Aucune règle métier (INV-2) : la pièce, le
// type et la gravité viennent de `defect.list`.

/** Images acceptées comme photo d'un désordre (REQ-12). */
export const PHOTO_TYPES = ["image/png", "image/jpeg"];
const PHOTO_NAME = /\.(png|jpe?g)$/i;
/** Document du dialogue d'export qui porte le rapport de visite (REQ-11). */
export const VISIT_REPORT = "visit_report";
/** Évènement posé sur la ligne d'un désordre par un dépôt du bureau. */
export const PHOTOS_EVENT = "defectphotos";

/** Désordres triés par gravité, la plus forte d'abord (`desc`) ou l'inverse (`asc`), puis par
 *  numéro ; sans tri, dans l'ordre des numéros (REQ-09). */
export function sorted(defects, order = null) {
  const sign = { desc: -1, asc: 1 }[order] ?? 0;
  return [...(defects ?? [])].sort((a, b) => sign * (a.severity - b.severity) || a.number - b.number);
}

/** Type de l'image d'après ses premiers octets ; `null` : ni PNG ni JPEG (REQ-12). */
export function photoType(bytes) {
  const starts = (head) => head.every((b, i) => bytes[i] === b);
  if (starts([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])) return "image/png";
  if (starts([0xff, 0xd8, 0xff])) return "image/jpeg";
  return null;
}

/** Chemin (bureau) d'un fichier au nom d'image accepté. */
export const photoPath = (path) => PHOTO_NAME.test(path);

/** Octets en base64, par morceaux pour ne pas dépasser le nombre d'arguments d'un appel. */
export function base64(bytes) {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

/** Dépôt du bureau, en pixels CSS du panneau (la coquille a converti la position du système) :
 *  donné à la ligne de désordre visée. Faux : aucune. */
export function routeDrop(doc, { paths, x, y }) {
  const row = doc.elementFromPoint?.(x, y)?.closest("[data-defect-row]");
  if (!row) return false;
  row.dispatchEvent(new CustomEvent(PHOTOS_EVENT, { detail: { paths } }));
  return true;
}

/** Vignettes montrées par désordre ; au-delà, leur nombre. */
export const SHOWN_PHOTOS = 4;
/** Vignettes gardées : une ressource est désignée par son empreinte, son image ne change pas. */
const KEPT = 200;

/** Lecteur de vignettes : `read(doc, asset_id)` interroge le registre une fois par image, l'une
 *  après l'autre pour ne pas figer la page. Une image illisible n'a pas de vignette (`null`). */
export function thumbnails(call) {
  const kept = new Map();
  let queue = Promise.resolve();
  return {
    read(doc, asset_id) {
      if (!kept.has(asset_id)) {
        const asked = queue
          .then(() => call("asset.thumbnail", { doc, asset_id, size_px: 64 }))
          .then((out) => `data:image/png;base64,${out.png_base64}`)
          .catch(() => {
            // Oubliée : redemandée à la prochaine lecture de la liste.
            kept.delete(asset_id);
            return null;
          });
        queue = asked;
        kept.set(asset_id, asked);
        if (kept.size > KEPT) kept.delete(kept.keys().next().value);
      }
      return kept.get(asset_id);
    },
  };
}
