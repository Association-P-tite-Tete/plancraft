// Gestes continus (curseurs de la vue 3D, S24.24) : une demande à la fois. Pendant qu'elle court,
// les suivantes fusionnent en une seule, la plus récente gagnant champ par champ : la vue suit le
// curseur sans file d'attente.

/** `send(input)` rend une promesse ; la fonction rendue s'appelle autant de fois qu'on veut. */
export function latest(send) {
  let running = null;
  let next = null;
  async function drain() {
    while (next) {
      const input = next;
      next = null;
      try {
        await send(input);
      } catch {
        // Le message d'erreur est montré par le panneau, qui a lancé la demande.
      }
    }
    running = null;
  }
  return (input) => {
    // Sans champ : attendre seulement la demande en cours.
    if (!Object.keys(input).length) return running ?? Promise.resolve();
    next = { ...next, ...input };
    running ??= drain();
    return running;
  };
}
