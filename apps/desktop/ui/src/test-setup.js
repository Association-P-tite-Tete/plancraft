// jsdom n'a pas de ResizeObserver (utilisé par `bind:clientHeight`).
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
