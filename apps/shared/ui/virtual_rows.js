// Lignes de hauteurs différentes d'une liste virtualisée.

/** Haut de chaque ligne, puis bas de la dernière. */
export function rowTops(heights, scale = 1) {
  const tops = [0];
  for (const h of heights) tops.push(tops[tops.length - 1] + Math.round(h * scale));
  return tops;
}

/** Rang de la ligne qui passe à la hauteur `y`. */
export function rowAt(tops, y) {
  let [low, high] = [0, Math.max(0, tops.length - 2)];
  while (low < high) {
    const middle = (low + high + 1) >> 1;
    if (tops[middle] <= y) low = middle;
    else high = middle - 1;
  }
  return low;
}
