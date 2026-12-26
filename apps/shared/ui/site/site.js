// Panneau Terrain (S24.15) : aides pures, testées sans interface.

/** Nombre maximal de résultats de recherche montrés (REQ-01). */
export const MAX_RESULTS = 10;

/** Instant proposé tant que le soleil n'est pas réglé : midi au solstice d'été. */
export const FIRST_SUN = [`${new Date().getFullYear()}-06-21`, "12:00"];

/** Une année se tape chiffre à chiffre : 0002 n'est pas encore une date, 20260 n'en est plus. */
export const FIRST_DAY = "1900-01-01";
export const LAST_DAY = "2199-12-31";
export const isDay = (day) => day?.length === FIRST_DAY.length && day >= FIRST_DAY && day <= LAST_DAY;

/** Parcelles candidates de `cadastre.search`, au plus `MAX_RESULTS`. */
export function results(out) {
  return (out?.parcels ?? []).slice(0, MAX_RESULTS);
}

/** Arrondi à 0,01. */
export function round2(v) {
  return Math.round(Number(v ?? 0) * 100) / 100;
}

/** Surface en m² à l'affichage : entier au-delà de 100 m², sinon deux décimales au plus, virgule. */
export function formatArea(m2) {
  const v = Number(m2 ?? 0);
  const s = v >= 100 ? String(Math.round(v)) : round2(v).toFixed(2).replace(/\.00$/, "");
  return s.replace(".", ",");
}

/** Pas de la boussole au clavier, en degrés. */
const KEY_STEPS = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 15, PageDown: -15 };

/** Angle du nord après la touche `key` (flèches 1°, page 15°, Début 0°), `null` pour une autre. */
export function northFromKey(north, key) {
  if (key === "Home") return 0;
  const step = KEY_STEPS[key];
  return step === undefined ? null : round2((Number(north) + step + 360) % 360);
}

/** Angle du nord (degrés, sens horaire depuis le haut) du pointeur autour du centre de la
 * boussole `rect`, arrondi au dixième, dans [0, 360). */
export function northFromPointer(rect, x, y) {
  const cx = rect.left + rect.width / 2;
  const cy = rect.top + rect.height / 2;
  const deg = (Math.atan2(x - cx, cy - y) * 180) / Math.PI;
  return Math.round(((deg + 360) % 360) * 10) / 10;
}
