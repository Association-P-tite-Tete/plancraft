import "virtual:plancraft-tokens.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { api } from "./lib/api.js";
import { firstFocusable } from "../../../shared/ui/a11y/keys.js";
import { focusedPanel } from "../../../shared/ui/help/help.js";

const panel = window.location.hash.replace("#", "") || "side";
mount(App, { target: document.getElementById("app"), props: { panel, viewKeys: true } });

// F1 dans une webview (S25.4/REQ-02) : aide de l'outil actif, sinon du panneau qui a le focus
// (panneau déclaré, sinon la zone de cette webview), sinon le sommaire.
window.addEventListener("keydown", (e) => {
  // F6 (S14.14/REQ-01) : zone suivante de la fenêtre, Maj+F6 la précédente.
  if (e.key === "F6") {
    e.preventDefault();
    api.focusRegion(panel, e.shiftKey).catch(() => {});
    return;
  }
  if (e.key !== "F1") return;
  e.preventDefault();
  api.help(focusedPanel(document.activeElement, panel)).catch(() => {});
});

// Focus donné à cette webview par F6 : son premier élément, ou la vue de dessin (ViewKeys).
api.onFocusRegion((e) => {
  if (e.payload.to !== panel) return;
  const el = firstFocusable(document.getElementById("app"));
  // Venu d'un clic de souris : ni cadre ni rappel des touches (`data-quiet`, ViewKeys).
  el?.toggleAttribute("data-quiet", e.payload.quiet);
  el?.focus();
}).catch(() => {});

// Texte agrandi dans le système (S14.14/REQ-06) : la fenêtre agrandit ses bandes d'autant.
if (panel === "toolbar") {
  const BASE_PX = 13;
  const measure = () =>
    api
      .textScale((window.devicePixelRatio * parseFloat(getComputedStyle(document.documentElement).fontSize)) / BASE_PX)
      .catch(() => {});
  measure();
  window.addEventListener("resize", measure);
}
