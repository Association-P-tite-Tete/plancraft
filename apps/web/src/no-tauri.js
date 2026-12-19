// Dans le navigateur, les panneaux parlent au cœur WebAssembly (backend.js) : les appels de la
// coquille du bureau n'existent pas.
export function invoke() {
  throw new Error("Tauri absent du navigateur");
}
export async function listen() {
  return () => {};
}
