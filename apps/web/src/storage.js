// Projets gardés dans le navigateur (S14.2/REQ-04) : stockage privé de l'origine (OPFS), dossier
// `projets`. Rien ne quitte la machine. Sans OPFS, les projets restent seulement à télécharger.

const DIR = "projets";
/** Copies de secours d'un travail pas encore enregistré, une par projet ouvert dans un onglet : à part,
 *  elles n'écrasent jamais un projet enregistré (S14.19). */
export const RESCUE = "secours";

async function folder(dir = DIR) {
  const root = await navigator.storage?.getDirectory?.();
  if (!root) return null;
  return root.getDirectoryHandle(dir, { create: true });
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
export async function list(from = DIR) {
  const dir = await folder(from);
  if (!dir) return [];
  const names = [];
  for await (const [name, handle] of dir.entries()) {
    if (handle.kind === "file" && name.endsWith(".plancraft")) names.push(name);
  }
  return names.sort((a, b) => a.localeCompare(b));
}

/** Garde `bytes` sous `name`. Une écriture refusée (stockage plein) garde le contenu d'avant, sans
 *  laisser de fichier vide. */
export async function put(name, bytes, into = DIR) {
  const dir = await folder(into);
  if (!dir) return false;
  const file = await dir.getFileHandle(name, { create: true });
  try {
    const w = await file.createWritable();
    await w.write(bytes);
    await w.close();
  } catch (e) {
    const { size } = await file.getFile().catch(() => ({ size: 1 }));
    if (!size) await dir.removeEntry(name).catch(() => {});
    throw e;
  }
  return true;
}

/** Contenu du projet `name`. */
export async function get(name, from = DIR) {
  const dir = await folder(from);
  const file = await (await dir.getFileHandle(name)).getFile();
  return new Uint8Array(await file.arrayBuffer());
}

/** Date de la dernière écriture de `name`, en ms. */
export async function changedAt(name, from = DIR) {
  const dir = await folder(from);
  return (await (await dir.getFileHandle(name)).getFile()).lastModified;
}

/** Efface `name` ; déjà effacé, par un autre onglet par exemple : rien à faire. */
export async function remove(name, from = DIR) {
  const dir = await folder(from);
  await dir?.removeEntry(name).catch((e) => {
    if (e?.name !== "NotFoundError") throw e;
  });
}

/** Nom de fichier sûr pour un projet. */
export function fileName(project) {
  const base = String(project ?? "").replace(/[\\/:*?"<>|]+/g, "-").trim() || "PlanCraft";
  return base.toLowerCase().endsWith(".plancraft") ? base : `${base}.plancraft`;
}
