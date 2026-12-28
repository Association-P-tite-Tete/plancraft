---
title: Résoudre un problème
help_id: guide.troubleshooting
order: 28
---

Les difficultés les plus courantes, et ce qu'il faut faire. Dans tous les cas, Ctrl+Z annule la
dernière action.

![Panneau Aide](/guide/captures/fr/depannage.png)

## Je ne vois plus mon plan

Cliquez **{{t:menu-view-fit}}**, au-dessus de la vue à droite : la vue cadre tout le niveau. Si elle
reste vide, vérifiez le niveau choisi dans la barre du haut.

## La surface de la pièce ne s'affiche pas

Une pièce n'est reconnue que si ses murs se touchent tous. Cherchez l'angle ouvert, puis utilisez
**{{t:tool-wall-extend}}** ou **{{t:tool-wall-join}}** ([murs](murs.md)).

## Rien ne se pose quand je clique

- Une porte ou une fenêtre se pose sur un mur : cliquez dessus.
- Un escalier demande un niveau au-dessus ([structure](structure.md#escalier)).
- Certains outils attendent la touche Entrée pour finir : garde-corps, réseau d'eau, toiture.

## Je ne trouve pas un outil

Le mode simple cache les outils avancés. Choisissez **{{t:mode-advanced}}** dans la barre du
haut pour les retrouver. La touche F1 ouvre l'aide, avec une recherche.

## La 3D ou une coupe ne s'affiche pas

Le navigateur ne montre que le plan. Ouvrez le projet dans l'application de bureau
([ce qui change](versions.md)).

## Le navigateur affiche une page vide

Le message « Ce navigateur n'offre ni WebGPU ni WebGL2 » veut dire que l'accélération graphique est
coupée ou que le navigateur est trop ancien. Mettez-le à jour, puis activez l'accélération graphique
dans ses réglages.

## Annuler ou rétablir est refusé après réouverture

Après réouverture, annuler et rétablir ne touchent qu'au projet. Un import qui relirait un fichier
de votre ordinateur, comme un IFC, ne se rétablit donc pas : refaites l'import.

## L'application s'est fermée sans prévenir

Dans l'application de bureau, PlanCraft garde de côté vos modifications non enregistrées toutes les
deux minutes, sans toucher à votre fichier. Le délai se règle dans les préférences. Si cette copie
ne peut pas s'écrire, la barre du bas le dit : enregistrez le projet.

Au démarrage suivant, la fenêtre **{{t:recovery-title}}** propose les modifications gardées :
**{{t:recovery-restore}}** les reprend, **{{t:recovery-compare}}** montre l'écart avec le fichier,
**{{t:recovery-discard}}** les range dans les archives, après une confirmation. Si vous fermez la
fenêtre sans choisir, elles sont proposées de nouveau la fois suivante. Si plusieurs projets sont
proposés, ils se reprennent un par un : les autres reviennent au démarrage suivant.

Le travail rangé dans les archives reste sur votre ordinateur. Pour le revoir, ouvrez
**Préférences** (Ctrl+,), onglet **{{t:prefs-kept-title}}** : chaque ligne s'ouvre comme un nouveau
projet, à enregistrer où vous voulez, ou se supprime pour de bon.

Si le même projet est ouvert deux fois, chacun a sa copie : fermer ou enregistrer l'un ne touche pas
au travail de l'autre.

## Mon plan imprimé n'est pas à l'échelle

Dans la fenêtre d'impression, choisissez la taille réelle (100 %), jamais « ajuster à la page »
([exporter](export.md)).

## Signaler un défaut

Décrivez ce que vous faisiez et ce qui s'est passé sur
[la page des tickets](https://github.com/Association-P-tite-Tete/plancraft/issues). Cette page est
publique : n'y joignez ni adresse, ni nom, ni plan d'un vrai logement.

Donnez aussi le numéro de version : **{{t:about-menu}}** (menu PlanCraft sur Mac, menu
**{{t:menu-help}}** ailleurs, en haut de la page dans le navigateur), puis **{{t:about-copy}}**.
