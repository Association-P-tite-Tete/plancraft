# Contribuer à PlanCraft

## Règles clean-room (obligatoires)

PlanCraft doit rester une œuvre indépendante. Toute contribution respecte ces règles :

1. **Sources autorisées** : documentation publique, site web, vidéos et tutoriels publics, normes
   publiées (IFC, DXF, NF, DTU), observation du logiciel en **boîte noire** (on l'utilise, on regarde
   ce qu'il fait).
2. **Interdit** : décompiler, désassembler, inspecter la mémoire ou les fichiers internes d'un logiciel
   propriétaire ; copier son code, ses textes, ses icônes, ses captures, ses bibliothèques d'objets,
   ses textures, ses noms de commandes déposés ou ses marques.
3. **Formats de fichiers** : uniquement à partir de spécifications publiées ou de bibliothèques libres.
   Pas de rétro-ingénierie de format propriétaire non documenté.
4. **Spécifications** : les comportements observés sont réécrits avec nos mots dans `docs/`
   (« l'utilisateur trace un mur, le logiciel crée… »), sans reprise de texte.
5. **Séparation** : la personne qui observe un logiciel en boîte noire écrit la spécification ;
   l'implémentation se fait à partir de cette spécification.
6. Chaque pull request coche la case « clean-room » du modèle et cite ses sources publiques.

## Méthode

- Organisation BMAD : PRD (`docs/prd.md`) → architecture (`docs/architecture.md`) → épiques
  (`docs/epics/`) → stories (`docs/stories/`) → tickets GitHub.
- Une story = un ticket = une pull request. Critères d'acceptation testables.
- Une story se code seulement quand elle est prête (étiquette `ready`) : fichier `docs/stories/<id>.md`
  rempli selon le gabarit (`docs/stories/README.md`), contrôlé par `python3 scripts/backlog.py check`.
- Étiquettes : `epic`, `story`, `mvp`, `v1`, `v2`, `mode-simple`, `mode-avance`, `mcp`, `fr`,
  `ready`, `good first issue`.

## Qualité

- `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test` doivent passer.
- Chaque commande a : un schéma d'entrée/sortie, un test, une entrée dans le catalogue MCP,
  un comportement d'annulation.
- Documentation et messages en français ; identifiants de code en anglais.

## Contrôles automatiques

Les règles ci-dessus sont vérifiées par GitHub Actions. Les règles elles-mêmes (sections d'une story
prête, préfixes de branche, motifs interdits) sont dans `.github/plancraft-checks.yml`.

- **Chaque PR** (`.github/workflows/pr-checks.yml`) : branche `story/<id>-<slug>` dont l'id existe dans
  `docs/backlog.yaml` (ou préfixe hors story `claude/`, `chore/`, `docs/`, `ci/` sans fermer de story) ;
  titre commençant par l'id ; « Closes #N » vers un seul ticket story ouvert du même id, étiqueté `ready` ;
  `docs/stories/<id>.md` complète ; case clean-room cochée et section « Sources publiques » remplie ;
  diff sans binaire exécutable, trace de décompilation ni nom de produit interdit ; code sans élément MCP
  hors spécification 2026-07-28 ; `docs/commands.md` mis à jour si le registre change ; backlog valide et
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
- En local : `python3 -m unittest discover -s scripts/checks -p "test_*.py"`,
  `python3 -m unittest discover -s scripts/tests -p "test_*.py"` (tests de `backlog.py`),
  `python3 scripts/checks/backlog_lint.py`, `python3 scripts/checks/story_ready.py --all`.

## Licence des contributions

En contribuant, vous acceptez que votre contribution soit distribuée sous la double licence
MIT OR Apache-2.0.
