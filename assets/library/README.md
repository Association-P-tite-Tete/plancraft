# Bibliothèque d'objets

Catalogue des objets prêts à poser (story S14.4) : mobilier, sanitaires, cuisine, extérieur,
éclairage. Commandes : `library.list`, `library.search`, `library.place`, puis `object.move`,
`object.rotate`, `object.resize`, `object.update`, `object.delete` (voir `docs/commands.md`).

## Contenu

- `manifest.json` : un objet par entrée : `id`, `category`, `subcategory`, `layer`
  (`furniture` ou `plumbing`), `mounting` (`floor`, `wall`, `ceiling`), `size` (largeur ×
  profondeur × hauteur, en mm), `elevation` (hauteur du dessous, en mm, 0 par défaut),
  `resizable` (vrai par défaut), `license`, `author`, `source`.
- `models/<id>.json` : modèle de l'objet, en mm, origine au centre de l'emprise et au sol,
  +y = devant. `parts` : volumes colorés (`box`, `cylinder`, `ellipsoid`) ; `plan: false` retire
  un volume du symbole de plan (pieds, socles). `symbol` : traits propres du symbole de plan
  (oreillers, foyers, vasques), mêmes primitives que les symboles électriques.
- `thumbnails/<id>.svg` : vignette axonométrique de 96 px, générée depuis le modèle.
- `test/fixture.json` : objet de test sous CC-BY-4.0, chargé seulement avec
  `PLANCRAFT_TEST_COMMANDS` (vérification de la page d'attributions). Il n'est pas publié.

- `realistic/<id>.glb` : modèle maillé montré par `render.realistic` seul (S14.23). Produit par
  `scripts/library/realistic.py` ; 1 Mio au plus par modèle, 30 Mio en tout.

Noms et mots-clés de recherche : `crates/plancraft-i18n/locales/<langue>/library.ftl`
(`library-item-<id>`, `library-item-<id>-keywords`, `library-category-*`,
`library-subcategory-*`).

## Provenance et licences

Tous les objets publiés sont dessinés par les contributeurs du projet, en volumes simples, sous la
licence du projet (MIT OR Apache-2.0). Aucun objet ne vient d'un logiciel propriétaire ni d'une
bibliothèque d'un autre logiciel (règles clean-room, `CONTRIBUTING.md`).

Modèles réalistes : le champ `realistic` du manifeste donne auteur, licence et source de chacun.
Huit viennent de Poly Haven (CC0-1.0, https://polyhaven.com/license), allégés ; les autres sont
construits par le script du projet, sans copier de produit du commerce. Leurs matières (bois, tissus,
terre, béton) sont tirées de textures Poly Haven, CC0-1.0 elles aussi : `rough_linen`,
`oak_veneer_01`, `stretch_poplin`, `painted_plaster_wall`, `curly_teddy_natural`,
`concrete_floor_02`, `brown_mud_leaves_01`. Seules CC0-1.0 et la licence du projet sont admises.

Licences admises pour un objet ajouté : CC0-1.0, CC-BY-4.0, MIT OR Apache-2.0. Auteur et source
sont obligatoires. Un objet sous CC-BY-4.0 utilisé dans un projet est cité dans la page
d'attributions des exports PDF. Le test `cargo test -p plancraft-commands --test library` vérifie
le catalogue (licence, auteur, source, taille, modèle, vignette, noms dans chaque langue,
au moins 150 objets, catégories obligatoires).

## Ajouter un objet

1. Ajouter l'entrée au manifeste et son modèle dans `models/`.
2. Ajouter son nom et ses mots-clés en français et en anglais dans `library.ftl`.
3. Générer sa vignette : `PLANCRAFT_UPDATE_LIBRARY=1 cargo test -p plancraft-commands --test
   library vignettes_a_jour`.
4. Lancer `cargo test -p plancraft-commands --test library`.

Les modèles sont lus à la première demande (rendu), jamais au démarrage.
