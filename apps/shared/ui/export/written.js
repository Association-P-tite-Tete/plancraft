// Fichier écrit par PlanCraft : ce que la fin d'un export en dit.

/** Dossiers personnels que macOS traduit à l'écran, pas sur le disque. */
const MAC_FOLDERS = { Desktop: "export-dialog-folder-desktop", Downloads: "export-dialog-folder-downloads" };

/** `{ file, folder }` d'un chemin ; `folder` vaut `null` si le chemin ne le nomme pas. */
export function split(path) {
  const parts = path.replace(/[\\/]+$/, "").split(/[\\/]/);
  const file = parts.pop() ?? "";
  return { file, folder: parts.pop() || null };
}

/** Nom affiché du dossier de `path`. */
export function folderLabel(path, t) {
  const { folder } = split(path);
  const key = /^\/Users\/[^/]+\/[^/]+\/[^/]+\/?$/.test(path) ? MAC_FOLDERS[folder] : null;
  return key ? t(key) : folder;
}
