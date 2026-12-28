# PlanCraft

Logiciel libre (MIT OR Apache-2.0) de conception de maisons et de rénovation 2D/3D, piloté par IA.
Dépôt **public** : aucun secret, aucune donnée personnelle, aucun projet réel de client ou de bien
immobilier, ni dans les fichiers, ni dans les commits, les PR ou les tickets.

Décide toi-même de la technique et va jusqu'au bout. Si la documentation contredit le code, vérifie
lequel a raison et corrige l'autre dans la même PR.

## Règles absolues
- **Clean-room** (`CONTRIBUTING.md`) : sources publiques et observation boîte noire seulement, et
  seulement si la licence du logiciel observé le permet, y compris pour une IA. Rien de copié ni
  décompilé. Aucun nom de produit concurrent hors de `docs/research/`.
- **Normes AFNOR** : ne jamais ouvrir leurs PDF, ils portent une opposition au traitement par IA.
  Travailler depuis des sources publiques ; une valeur sans texte officiel reste `unverified`.
- **Validation humaine** : `refined: true` (story) et `verified` (règle de `data/rules/`) ne se
  posent que sur décision du mainteneur.
- **MCP** : spécification 2026-07-28 seulement, sans état. Ce que tu connais des versions
  précédentes ne s'applique pas : `docs/architecture.md`, section Serveur MCP.
- **Tout est une commande** du registre (`crates/plancraft-commands`), annulable si elle modifie le
  projet, exposée en CLI et MCP ; l'interface ne contient aucune logique propre. Autres
  invariants : `docs/invariants.md`.

## Commandes utiles
- Vérifier : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, `python3 scripts/backlog.py check`. `apps/desktop` est un workspace à
  part, à vérifier aussi quand lui ou une crate dont il dépend change.
- Navigateur : `cd apps/web && npm ci && npm run wasm && npm run build && npx playwright test`
  (`wasm-bindgen-cli` à la version du `Cargo.lock`).
- Projet à ouvrir pour essayer une fonction sur un cas complet : `assets/samples/maison-de-ville.plancraft`
  ou `sample.open` avec `{"sample": "townhouse"}`.
- Commande ajoutée ou modifiée : `data/modes/marks.json`, textes fr et en, `docs/commands-notes.md`,
  un exemple d'appel, puis `cargo run -p plancraft-cli -- docs commands`, `… docs audit --check` et
  `PLANCRAFT_UPDATE_FIXTURES=1 cargo test -p plancraft-web -p plancraft-desktop`.
- Champ persisté ajouté : `SCHEMA_VERSION` + migration testée, puis
  `PLANCRAFT_UPDATE_SCHEMA=1 cargo test -p plancraft-model --test format` et
  `cargo run -p plancraft-cli -- docs formats`. D'autres PR ouvertes visent souvent le même
  numéro : renuméroter en intégrant `main`.
- `SCHEMA_VERSION` changé : ajouter le projet témoin de la version NN (clone complet requis). Étape
  `since: NN` dans `tests/corpus/format/scripts/steps.json`, commit,
  `cargo run -p plancraft-cli -- dev corpus-format --version NN`, puis
  `python3 scripts/checks/format_corpus.py fields` et
  `PLANCRAFT_UPDATE_CORPUS=1 cargo test -p plancraft-model --test format_versions`.
- Champ d'entrée d'une commande renommé ou retiré : compléter `upgrade_input` (`history.rs`), sinon
  l'historique des anciens projets ne se rejoue plus.
- Après toute régénération, relire le diff : un écart non voulu est un bug, pas une référence à jour.

## Pièges
- Sans moteur de rendu, des tests de rendu sont sautés sans échouer. Pour un vrai résultat :
  `mesa-vulkan-drivers` installé et `PLANCRAFT_REQUIRE_GPU=1`.
- Playwright n'intercepte les requêtes d'un worker que dans Chromium : sous Firefox et WebKit, un
  essai joindrait le vrai service. Le simuler par un serveur local (`apps/web/tests/site.spec.js`).
- Un essai de mise en page qui n'échoue que sous WebKit, d'une fraction de pixel, signale un élément
  collé au bord : lui laisser une marge, ne pas donner de tolérance à l'essai.
- macOS n'est testé que sur `main` : après une fusion, regarder ce résultat.
- La CI peut commiter des captures du guide sur la branche de la PR, sans relancer les contrôles :
  `git pull` avant de pousser, et ne conclure « vert » que sur le dernier commit.
- Ne pas allonger `data/registry/audit_exceptions.json` ni
  `scripts/checks/i18n_baseline.txt` pour faire passer un contrôle.
- Branches, titres et corps de PR sont contrôlés : `.github/plancraft-checks.yml` et le modèle de PR.
  Une story = une branche `story/<id>-<slug>` = une PR qui ferme son ticket ; hors story, `claude/…`,
  `chore/…`, `docs/…` ou `ci/…`.

## Environnement cloud
Coller `scripts/cloud-setup.sh` dans le *Setup script* de l'environnement cloud du projet ; en
local, `bash scripts/cloud-setup.sh`. Vérifier ensuite avec les commandes ci-dessus.
