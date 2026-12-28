/** Copie `text` ; une webview sans presse-papiers moderne passe par la sélection. */
export async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const area = document.createElement("textarea");
    area.value = text;
    area.style.cssText = "position: fixed; opacity: 0;";
    const focused = document.activeElement;
    document.body.append(area);
    area.select();
    const done = document.execCommand?.("copy") ?? false;
    area.remove();
    focused?.focus?.();
    return done;
  }
}
