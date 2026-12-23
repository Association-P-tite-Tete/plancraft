// Comparaison des variantes (S13.3/REQ-05) : mise en forme des indicateurs, sans logique métier.

/** mm² → m², une décimale, dans la langue de l'interface. */
export function squareMetres(mm2, lang) {
  return new Intl.NumberFormat(lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(mm2 / 1e6);
}

/** Centimes → montant à deux décimales, dans la langue de l'interface. */
export function amount(cents, lang) {
  return new Intl.NumberFormat(lang, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(cents / 100);
}

/** Variantes choisies d'office : la courante d'abord, puis les autres, quatre au plus. */
export function defaultPick(variants) {
  const active = variants.filter((v) => v.active);
  const others = variants.filter((v) => !v.active);
  return [...active, ...others].slice(0, 4).map((v) => v.variant_id);
}

/** Bascule `id` dans le choix, sans dépasser quatre ; l'ordre suit la liste des variantes. */
export function toggle(variants, picked, id) {
  const next = picked.includes(id) ? picked.filter((x) => x !== id) : [...picked, id];
  if (next.length > 4) return picked;
  return variants.map((v) => v.variant_id).filter((x) => next.includes(x));
}
