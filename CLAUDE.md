# CLAUDE.md — PlanCraft

Instructions pour Claude Code (bureau, terminal ou cloud) travaillant sur ce dépôt.

## Le projet
Logiciel libre (MIT OR Apache-2.0) de conception de maisons et de rénovation 2D/3D, piloté par IA.
Lire d'abord : `README.md`, `CONTRIBUTING.md` (règles clean-room), `docs/prd.md`, `docs/architecture.md`.

## Règles absolues
- **Clean-room** : ne jamais décompiler, ni lire les fichiers internes, ni copier code, textes, icônes,
  objets ou marques d'un logiciel propriétaire. Sources publiques et observation boîte noire seulement.
  Ne jamais écrire le nom d'un produit concurrent dans le code ni dans l'interface.
- **MCP** : uniquement la spécification **2026-07-28** (sans état, extensions Tasks / MCP Apps, MRTR,
  CIMD). Jamais d'`initialize`, de session MCP, de HTTP+SSE, de Roots, Sampling ni Logging.
  Détails : `docs/architecture.md`, section Serveur MCP.
- Une story = une branche `story/<id>-<slug>` = une pull request qui ferme le ticket.
- Toute nouvelle fonction est une **commande** du registre (`crates/plancraft-commands`) : schéma,
  annulation, test, exposition CLI + MCP. Jamais de logique accessible seulement depuis l'interface.

## Commandes utiles
- `cargo build --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo build -p plancraft-model -p plancraft-geom -p plancraft-rules -p plancraft-commands -p plancraft-render -p plancraft-desktop -p plancraft-web --target wasm32-unknown-unknown` (cœur, rendu et application compilables pour le navigateur)
- Application navigateur : `cd apps/web && npm ci && npm run wasm && npm run build && npx playwright test` (wasm-bindgen-cli à la version du Cargo.lock)
- Version de Rust fixée dans `rust-toolchain.toml` (installée automatiquement par rustup)
- `cargo bench -p plancraft-bench` (banc de performance : ouverture de la maison de référence, trames plan et 3D de l'immeuble R+8, budgets ; job CI « Banc de performance »)
- `cargo run -p plancraft-cli -- --help`
- `cargo run -p plancraft-cli -- mcp` (serveur MCP local)

## Environnement cloud
Le script `scripts/cloud-setup.sh` prépare une session Claude Code cloud : Rust de
`rust-toolchain.toml` avec rustfmt, clippy et wasm32, Python 3 avec PyYAML. Idempotent, moins de
5 minutes, sort toujours avec le code 0 (une étape en échec affiche un avertissement).
- **Où le coller** : réglages du projet > environnement cloud > roue dentée de l'environnement >
  *Setup script*. Coller le contenu du fichier tel quel (il retrouve le dépôt cloné tout seul), ou
  la ligne `bash /workspace/plancraft/scripts/cloud-setup.sh` si le dépôt est cloné à cet endroit.
- **En local** (Linux, macOS) : `bash scripts/cloud-setup.sh`.
- **Vérifier une session** : `cargo test --workspace` et `python3 scripts/backlog.py check`.

## Méthode de travail d'une story
1. Lire le ticket et la story `docs/stories/<id>.md` (critères d'acceptation).
2. Écrire les tests d'abord, puis le code.
3. Si le registre change : remarques dans `docs/commands-notes.md`, puis
   `cargo run -p plancraft-cli -- docs commands` (régénère `docs/commands.md` et `docs/commands/`).
4. Si `SCHEMA_VERSION` change : étape `since` dans `tests/corpus/format/scripts/steps.json`, commit,
   `cargo run -p plancraft-cli -- dev corpus-format --version NN`, puis
   `python3 scripts/checks/format_corpus.py fields` et
   `PLANCRAFT_UPDATE_CORPUS=1 cargo test -p plancraft-model --test format_versions` (S26.4 ; clone complet).
5. `fmt` + `clippy` + `test` verts, puis PR avec la case clean-room cochée.
