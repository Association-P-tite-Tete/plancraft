// Projets gardés dans le navigateur (S14.2/REQ-04) : stockage privé de l'origine (OPFS), dossier
// `projets`. Rien ne quitte la machine. Sans OPFS, les projets restent seulement à télécharger.

const DIR = "projets";

async function folder() {
  const root = await navigator.storage?.getDirectory?.();
  if (!root) return null;
  return root.getDirectoryHandle(DIR, { create: true });
}

/** Le navigateur peut-il garder les projets ? */
export async function available() {
  try {
    return (await folder()) !== null;
  } catch {
    return false;
  }
}

/** Noms des projets gardés, triés. */
export async function list() {
  const dir = await folder();
  if (!dir) return [];
  const names = [];
  for await (const [name, handle] of dir.entries()) {
    if (handle.kind === "file" && name.endsWith(".plancraft")) names.push(name);
  }
  return names.sort((a, b) => a.localeCompare(b));
}

/** Garde `bytes` sous `name`. */
export async function put(name, bytes) {
  const dir = await folder();
  if (!dir) return false;
  const file = await dir.getFileHandle(name, { create: true });
  const w = await file.createWritable();
  await w.write(bytes);
  await w.close();
  return true;
}

/** Contenu du projet `name`. */
export async function get(name) {
  const dir = await folder();
  const file = await (await dir.getFileHandle(name)).getFile();
  return new Uint8Array(await file.arrayBuffer());
}

/** Nom de fichier sûr pour un projet. */
export function fileName(project) {
  const base = String(project ?? "").replace(/[\\/:*?"<>|]+/g, "-").trim() || "PlanCraft";
  return base.toLowerCase().endsWith(".plancraft") ? base : `${base}.plancraft`;
}
