# Contribuer à PlanCraft

## Règles clean-room (obligatoires)

PlanCraft doit rester une œuvre indépendante, publiable sous licence libre. Toute contribution
respecte ces règles. Une contribution qui ne les respecte pas est retirée, même déjà fusionnée.

### Sources autorisées

- Documentation publique, site web, vidéos et tutoriels publics d'un logiciel.
- Normes et textes publiés (IFC, DXF, NF, DTU, Légifrance), en respectant leurs conditions d'usage.
- Bibliothèques libres de licence compatible avec MIT OR Apache-2.0 (contrôlé par `deny.toml`).
- Observation d'un logiciel en **boîte noire** : on l'utilise et on regarde ce qu'il fait, quand sa
  licence le permet.

### Interdit

- Décompiler, désassembler, inspecter la mémoire ou les fichiers internes d'un logiciel propriétaire.
- Copier son code, ses textes, ses icônes, ses captures, ses bibliothèques d'objets, ses textures,
  ses noms de commandes déposés ou ses marques.
- Rétro-concevoir un format de fichier propriétaire non documenté : les formats se font uniquement
  à partir de spécifications publiées ou de bibliothèques libres.
- Étudier un logiciel dont la licence interdit l'observation ou l'analyse, y compris par une IA.
- Écrire le nom d'un produit concurrent dans le code, l'interface ou la documentation hors de
  `docs/research/` (liste contrôlée automatiquement, voir Contrôles automatiques).

### Séparation entre observation et implémentation

- La personne qui observe un logiciel en boîte noire écrit la **spécification** dans `docs/`, avec
  ses propres mots (« l'utilisateur trace un mur, le logiciel crée… »), sans reprise de texte ni
  capture.
- L'**implémentation** se fait à partir de cette spécification et des sources publiques seulement,
  jamais en regardant le logiciel observé.
- Les études de sources publiques vivent dans `docs/research/`, seul endroit où un produit étudié
  peut être nommé.

### Attestation

Chaque pull request coche la case « Clean-room » du modèle et remplit la rubrique
« Sources publiques » (liens, ou « aucune »). La CI bloque une PR qui ne le fait pas.

## Méthode

- Organisation BMAD : PRD (`docs/prd.md`) → architecture (`docs/architecture.md`) → épiques
  (`docs/epics/`) → stories (`docs/stories/`) → tickets GitHub.
- Une story = un ticket = une pull request. Critères d'acceptation testables.
- Une story se code seulement quand elle est prête (étiquette `ready`) : fichier `docs/stories/<id>.md`
  rempli selon le gabarit (`docs/stories/README.md`), contrôlé par `python3 scripts/backlog.py check`.
- Étiquettes : `epic`, `story`, `mvp`, `v1`, `v2`, `mode-simple`, `mode-avance`, `mcp`, `fr`,
  `ready`, `good first issue`.

## Qualité

- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` doivent
  passer sur Linux, macOS et Windows (CI). Une PR n'est testée que sous Linux et Windows ;
  les jobs macOS tournent sur `main` après la fusion (ou par lancement manuel du workflow CI sur une branche).
- Chaque commande a : un schéma d'entrée/sortie, un test, une entrée dans le catalogue MCP,
  un comportement d'annulation.
- Documentation et messages en français ; identifiants de code en anglais.
- Tout texte montré à l'utilisateur vient d'un catalogue Fluent
  (`crates/plancraft-i18n/locales/<langue>/<domaine>.ftl`, clé `domaine-objet-message`, français
  langue source) et passe par `i18n::translate`. Une chaîne affichée écrite en dur fait échouer la
  CI (`scripts/checks/i18n_lint.py`) ; une clé plus utilisée est signalée en avertissement.

## Contrôles automatiques

Les règles ci-dessus sont vérifiées par GitHub Actions. Les règles elles-mêmes (sections d'une story
prête, préfixes de branche, motifs interdits) sont dans `.github/plancraft-checks.yml`.

- **Chaque PR** (`.github/workflows/pr-checks.yml`) : branche `story/<id>-<slug>` dont l'id existe dans
  `docs/backlog.yaml` (ou préfixe hors story `claude/`, `chore/`, `docs/`, `ci/` sans fermer de story) ;
  titre commençant par l'id ; « Closes #N » vers un seul ticket story ouvert du même id, étiqueté `ready` ;
  `docs/stories/<id>.md` complète ; case clean-room cochée et section « Sources publiques » remplie ;
  diff sans binaire exécutable, trace de décompilation ni nom de produit interdit ; code sans élément MCP
  hors spécification 2026-07-28 ; `docs/commands.md` régénéré si le registre change (`plancraft-cli docs commands --check` en CI) ; backlog valide et
  docs générés à jour ; licences des dépendances compatibles (`deny.toml`).
- **Chaque ticket** (`issue-checks.yml`) : id du backlog en tête du titre, pas de doublon, étiquettes
  attendues. L'étiquette `ready` est retirée si la story n'est pas complète.
- **Chaque nuit** (`backlog-sync.yml`) : rapport de cohérence backlog / tickets dans un ticket unique
  étiqueté `backlog-report`.
- La liste des noms de produits interdits n'est pas dans le dépôt : elle est dans le secret
  GitHub Actions `CLEANROOM_DENYLIST` (Settings > Secrets and variables > Actions > Secrets), masqué
  dans les journaux publics. Le workflow `denylist-check.yml` (`pull_request_target`) le contrôle sur
  toutes les PR, forks compris, avec le code de `main` et sans exécuter celui de la PR.
  Depuis le 2 décembre 2026, GitHub bloque `pull_request_target` par défaut sur les dépôts publics :
  ce workflow n'est lancé que grâce à une politique d'événements Actions (Settings > Actions >
  Policies) qui autorise `pull_request_target` pour le seul fichier `.github/workflows/denylist-check.yml`.
  Sans elle, chaque PR produit un échec « Run failed at startup ».
  Quand la CI commite les captures du guide sur la branche d'une PR, GitHub ne lance pas ce workflow :
  `denylist-robot.yml` fait alors la même vérification à la fin de la CI, avec le code de `main`, et
  publie le résultat sur ce commit sous le même nom. Les autres contrôles d'un tel commit attendent
  toujours une relance (approbation dans la PR ou nouvelle poussée).
  Le workflow `denylist-repo.yml` analyse en plus tout le dépôt après chaque fusion sur `main`, chaque
  lundi et à la demande (`python3 scripts/checks/denylist_check.py --all`). Les rapports n'affichent
  que le fichier et la ligne, jamais le nom trouvé. Une PR venant d'un fork n'a pas accès au secret
  par `pull_request` : seul `denylist-check.yml` la contrôle, et la relecture humaine prend le relais
  s'il n'a pas tourné.
- En local : `python3 -m unittest discover -s scripts/checks -p "test_*.py"`,
  `python3 -m unittest discover -s scripts/tests -p "test_*.py"` (tests de `backlog.py`),
  `python3 scripts/checks/backlog_lint.py`, `python3 scripts/checks/story_ready.py --all`.

## Licence des contributions

En contribuant, vous acceptez que votre contribution soit distribuée sous la double licence
MIT OR Apache-2.0.
