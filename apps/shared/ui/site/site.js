// Panneau Terrain (S24.15) : aides pures, testées sans interface.

/** Nombre maximal de résultats de recherche montrés (REQ-01). */
export const MAX_RESULTS = 10;

/** Parcelles candidates de `cadastre.search`, au plus `MAX_RESULTS`. */
export function results(out) {
  return (out?.parcels ?? []).slice(0, MAX_RESULTS);
}

/** Arrondi à 0,01. */
export function round2(v) {
  return Math.round(Number(v ?? 0) * 100) / 100;
}

/** Surface en m² à l'affichage : entier au-delà de 100 m², sinon deux décimales, virgule. */
export function formatArea(m2) {
  const v = Number(m2 ?? 0);
  const s = v >= 100 ? String(Math.round(v)) : round2(v).toFixed(2);
  return s.replace(".", ",");
}

/** Angle du nord (degrés, sens horaire depuis le haut) du pointeur autour du centre de la
 * boussole `rect`, arrondi au dixième, dans [0, 360). */
export function northFromPointer(rect, x, y) {
  const cx = rect.left + rect.width / 2;
  const cy = rect.top + rect.height / 2;
  const deg = (Math.atan2(x - cx, cy - y) * 180) / Math.PI;
  return Math.round(((deg + 360) % 360) * 10) / 10;
}
