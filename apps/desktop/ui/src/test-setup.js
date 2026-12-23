// jsdom n'a pas de ResizeObserver (utilisé par `bind:clientHeight`).
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

// Taille de texte normale de l'application (app.css, 81,25 % de 16 px) : jsdom ne charge pas la
// feuille de style, et les listes calculent leurs lignes d'après elle (S14.14/REQ-06).
document.documentElement.style.fontSize = "13px";
