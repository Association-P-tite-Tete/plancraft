<!-- Titre de la PR : « <id> <titre de la story> », ex. « S03.1 Tracer des murs ».
     Branche : story/<id>-<slug>. Les contrôles automatiques vérifient ces points. -->

Closes #

<!-- Mot-clé anglais obligatoire (Closes, Fixes ou Resolves) : GitHub ne ferme pas le ticket avec « Ferme ».
     Une PR de story ferme exactement un ticket story, qui porte l'étiquette ready. -->

## Résumé

## Sources publiques
<!-- Documentation, normes, vidéos publiques consultées (liens). Écrire « aucune » s'il n'y en a pas. -->

## Vérifications
- [ ] `cargo fmt`, `clippy`, `test` verts
- [ ] Commande(s) documentée(s) dans `docs/commands.md`
- [ ] Si `SCHEMA_VERSION` change : témoin de format ajouté (`tests/corpus/format/vNN.plancraft`, `dev corpus-format`, renommé avec la migration si la version est renumérotée)
- [ ] **Clean-room** : aucun code, texte, icône, objet ou fichier interne d'un logiciel propriétaire ; sources publiques citées
