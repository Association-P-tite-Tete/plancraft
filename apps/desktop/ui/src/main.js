import "virtual:plancraft-tokens.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { api } from "./lib/api.js";
import { focusedPanel } from "../../../shared/ui/help/help.js";

const panel = window.location.hash.replace("#", "") || "side";
mount(App, { target: document.getElementById("app"), props: { panel } });

// F1 dans une webview (S25.4/REQ-02) : aide de l'outil actif, sinon du panneau qui a le focus
// (panneau déclaré, sinon la zone de cette webview), sinon le sommaire.
window.addEventListener("keydown", (e) => {
  if (e.key !== "F1") return;
  e.preventDefault();
  api.help(focusedPanel(document.activeElement, panel)).catch(() => {});
});
