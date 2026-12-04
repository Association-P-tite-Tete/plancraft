# Invariants du projet

Règles toujours vraies, valables pour toutes les stories. Une story les cite par leur identifiant
dans `invariants:` (en-tête) et dans sa section « Invariants et limites », sans recopier le texte.
Les identifiants ne sont jamais réutilisés. Formulation EARS : une règle par ligne, un sujet nommé.

- **INV-1 — Commande d'abord :** Toute fonction doit être une commande du registre
  (`crates/plancraft-commands`), avec un schéma JSON d'entrée et de sortie.
- **INV-2 — Mêmes commandes partout :** L'interface, la CLI et le serveur MCP doivent appeler les
  mêmes commandes du registre, sans logique propre à l'un d'eux.
- **INV-3 — Annulable :** Toute commande qui modifie le projet doit être annulable et rejouable
  depuis l'historique.
- **INV-4 — Clean-room :** Le code, les textes, les icônes et les objets doivent provenir de sources
  publiques ou être créés par le projet ; aucun nom de produit concurrent n'apparaît dans le code ni
  dans l'interface (`CONTRIBUTING.md`).
- **INV-5 — MCP 2026-07-28 :** Le serveur MCP doit suivre uniquement la spécification 2026-07-28
  (sans état, sans `initialize`, sans session, sans HTTP+SSE, Roots, Sampling ni Logging).
- **INV-6 — Textes traduisibles :** Tout texte montré à l'utilisateur (interface, erreurs, rapports,
  cartouches) doit passer par une clé de traduction ; le français est la langue de référence.
- **INV-7 — Règles sourcées :** Toute règle normative (surface, électricité, accessibilité, urbanisme)
  doit venir du référentiel de règles, avec son pays, sa source, sa version et sa date de
  vérification ; aucune valeur réglementaire n'est écrite en dur dans le code.
- **INV-8 — Unités :** Le modèle doit stocker les longueurs en millimètres (entiers ou flottants
  64 bits selon l'architecture) ; l'affichage convertit selon les préférences du projet.
- **INV-9 — Format ouvert :** Toute donnée persistée doit être décrite par le schéma publié de
  `project.json` ; un champ ajouté incrémente la version du schéma avec une migration testée.

Notes :
- Hypothèse : INV-6, INV-7 et INV-8 anticipent le multilingue, les normes d'autres pays et
  l'architecture en cours de validation ; à confirmer avec `docs/architecture.md` validé.
