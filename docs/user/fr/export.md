---
title: Exporter
help_id: guide.export
order: 11
---

## PDF à imprimer

`export.pdf` produit un PDF de toutes les feuilles ou d'une sélection, à l'échelle, avec un calque
par catégorie (murs, cotes, textes…). C'est le format à envoyer à un client ou à imprimer.

![Export](/guide/captures/fr/export.png)

Le menu {{t:menu-file}} ouvre le même dialogue pour tous les formats ({{t:menu-file-export}}, Ctrl+E) :
choisissez le format, ses options et les feuilles. {{t:menu-file-print}} (Ctrl+P) imprime les
feuilles cochées ; gardez la taille réelle (100 %) pour que l'échelle soit juste.

## Image réaliste

Dans le dialogue {{t:menu-file-export}}, le format {{t:export-format-png_realistic}} calcule une image
de la vue 3D affichée, avec la lumière du soleil et du ciel, les ombres douces, les reflets et les
matières. Placez d'abord la vue 3D à l'endroit voulu, puis choisissez :

- la qualité : {{t:export-value-draft}} pour un essai, {{t:export-value-standard}} pour un document,
  {{t:export-value-high}} pour une grande impression ;
- les luminaires allumés, pour une image du soir ;
- la pelouse et l'horizon autour de la maison ;
- une coupe horizontale, pour un plan meublé vu de dessus.

Les meubles, plantes et appareils de la bibliothèque marqués ◆ y apparaissent avec un modèle détaillé, à
la taille et à la place de l'objet posé.

Le calcul prend de quelques secondes à plusieurs minutes selon la taille et la qualité ; vous pouvez
l'annuler. Il n'utilise aucun modèle d'IA.

## Brochure de visite

Le panneau {{t:panel-dossier-name}} prépare un document à remettre à un acheteur ou à un client :
{{t:panel-dossier-model-visit}}. Il contient des images réalistes de la maison, un plan meublé par
niveau, les surfaces, une notice descriptive et une page sur l'énergie, avec de la place pour prendre
des notes.

1. Choisissez la version : {{t:panel-dossier-length-full}}, ou {{t:panel-dossier-length-short}}.
2. Cliquez sur {{t:panel-dossier-preview}} et parcourez les pages.
3. Sur chaque page, gardez l'image proposée ou prenez {{t:panel-dossier-image-view}} ou une photo, et
   corrigez le texte. La première ligne est l'accroche.
4. Indiquez, si vous le souhaitez, la classe d'énergie visée, un contact et l'adresse du bien.
5. Cliquez sur {{t:panel-dossier-write}}.

Les images sont plus belles si les pièces sont meublées et si les matières des sols et des murs sont
choisies. La première écriture prend dix à vingt minutes selon l'ordinateur ; ensuite, seules les images d'un projet modifié
sont recalculées.

Dans la notice, un élément est « conservé » ou « créé » selon sa phase, et « à préciser » quand le projet
ne le dit pas. Si un DPE est rattaché au projet, il est imprimé avec ses dates. Sinon, la classe visée
est présentée comme un objectif : seul un diagnostiqueur certifié établit un DPE.

Le même panneau produit aussi le {{t:panel-dossier-model-standard}}, document technique avec plans cotés,
surfaces par lot et diagnostics. Les deux se font dans l'application de bureau.

## Échange avec d'autres logiciels

- `export.dxf` : plan 2D pour les logiciels de dessin.
- `export.ifc` : maquette numérique du bâtiment (BIM).
- `export.gltf` et `export.obj` : modèle 3D.
- `export.usdz` : modèle 3D pour les téléphones et tablettes.
- `export.print3d` : maquette à imprimer en 3D (STL ou 3MF) ; son échelle est obligatoire.
- `bcf.export` : remarques à partager avec les autres intervenants.
- `view.export` : image SVG ou PNG d'un plan, d'une façade ou d'une coupe.

Les formats lus et écrits sont listés par `io.formats.list`.

Voir aussi : [feuilles](feuilles.md).
