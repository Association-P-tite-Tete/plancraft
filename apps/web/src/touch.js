// Stylet, doigts et éventail d'outils de la tablette (S14.15). Le cœur décide de tout (gestes,
// places, cibles) : ici, le passage des contacts du navigateur et le dessin des pastilles.
import { INK, markup } from "../../shared/ui/icons.js";

/** Appui long, en millisecondes. */
export const HOLD_MS = 600;
/** Un pixel CSS vaut 1/96 de pouce. */
const PX_TO_MM = 25.4 / 96;

/** Contact à passer au cœur : `at` en pixels de la vue, largeur du contact en millimètres. */
export function contact(e, phase, at) {
  return {
    id: e.pointerId,
    kind: e.pointerType === "pen" ? "pen" : "finger",
    phase,
    at,
    primary: Boolean(e.isPrimary),
    width_mm: (Math.max(e.width ?? 0, e.height ?? 0) || 0) * PX_TO_MM,
  };
}

const images = new Map();

/** Icône à l'encre `ink`, prête à dessiner ; `ready` est appelé quand elle finit de se charger. */
function image(id, ink, ready) {
  const key = `${id} ${ink}`;
  let img = images.get(key);
  if (!img) {
    img = new Image();
    img.onload = ready;
    const svg = markup(id).replaceAll("currentColor", ink);
    img.src = `data:image/svg+xml,${encodeURIComponent(svg)}`;
    images.set(key, img);
  }
  return img.complete && img.naturalWidth > 0 ? img : null;
}

/** Dessine les pastilles de l'éventail `items`, à `scale` pixels par pixel d'interface. */
export function drawFan(g, items, scale, ready) {
  g.textAlign = "center";
  g.textBaseline = "top";
  g.font = `600 ${11 * scale}px sans-serif`;
  for (const i of items) {
    const [x, y] = i.at;
    g.globalAlpha = i.enabled ? 1 : 0.4;
    g.beginPath();
    g.arc(x, y, i.r, 0, Math.PI * 2);
    g.fillStyle = `rgba(${i.rgba[0]}, ${i.rgba[1]}, ${i.rgba[2]}, ${i.rgba[3] / 255})`;
    g.fill();
    g.lineWidth = (i.active ? 4 : 1.5) * scale;
    g.strokeStyle = "white";
    g.stroke();
    // Pastille d'un métier : fond à l'encre et dessin blanc ; outil : dessin à l'encre, en blanc.
    const img = image(i.icon, i.target.kind === "tool" ? "white" : INK, ready);
    const size = i.r * 1.1;
    if (img) g.drawImage(img, x - size / 2, y - size / 2, size, size);
  }
  // Noms après toutes les pastilles : aucune ne les couvre.
  g.strokeStyle = "white";
  for (const i of items) {
    const [x, y] = i.at;
    g.globalAlpha = i.enabled ? 1 : 0.4;
    i.label.forEach((line, n) => {
      const top = y + i.r + (2 + 12 * n) * scale;
      g.lineWidth = 3 * scale;
      g.lineJoin = "round";
      g.strokeText(line, x, top);
      g.fillStyle = "#1c1917";
      g.fillText(line, x, top);
    });
  }
  g.globalAlpha = 1;
  g.textAlign = "start";
  g.textBaseline = "alphabetic";
}
