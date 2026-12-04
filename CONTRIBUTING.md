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

## Licence des contributions

En contribuant, vous acceptez que votre contribution soit distribuée sous la double licence
MIT OR Apache-2.0.
