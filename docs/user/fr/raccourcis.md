---
title: Raccourcis clavier et souris
help_id: guide.shortcuts
order: 27
---

Les gestes et les touches à connaître pour dessiner plus vite. Sur Mac, Cmd remplace Ctrl.

![Lettres des raccourcis dans la palette](/guide/captures/fr/raccourcis.png)

## Souris

| Geste | Effet |
| --- | --- |
| Molette | zoom autour du pointeur |
| Tirer avec le bouton droit ou du milieu | déplacer la vue ; en 3D, tourner |
| Clic | sélectionner |
| Maj+clic | ajouter à la sélection ou en retirer |
| Clic droit | menu de l'objet |

## Stylet et doigts

Sur une tablette, dans le navigateur, une pastille ronde dans un coin du plan remplace la colonne
d'outils de gauche : touchez-la, puis un métier, puis un outil.

| Geste | Effet |
| --- | --- |
| Trait de stylet avec un outil | dessiner : un trait fait un mur ou une cloison |
| Toucher de stylet | poser un point, un appareil ou un meuble ; sélectionner |
| Bouton Terminer de la barre | finir un tracé posé point à point |
| Un doigt | déplacer la vue ; sans stylet, dessiner |
| Bouton du stylet | menu de l'objet, ou déplacer la vue |
| Deux doigts | déplacer la vue et zoomer |
| Appui long sur un objet choisi | menu de l'objet |
| Appui long sur la pastille | choisir le coin où la placer (`ui.layout.set`) |

La main posée sur l'écran pendant un trait est ignorée.

## Sur un téléphone

Le plan occupe le haut de l'écran, tout le reste est sous le pouce. La barre du bas mène au
**{{t:nav-plan}}**, au **{{t:nav-survey}}**, aux **{{t:nav-sheets}}** et au **{{t:nav-journal}}**.
Juste au-dessus :

- **{{t:nav-tools}}** ouvre les métiers, puis leurs outils ;
- **{{t:commandbar-ask}}** ouvre la demande à l'assistant, un appui long la dictée ; dans le navigateur,
  l'assistant renvoie pour l'instant à l'application de bureau ;
- **{{t:nav-menu}}** réunit les fichiers, les niveaux, le mode, l'état d'enregistrement et les alertes.

Un doigt déplace le plan tant qu'aucun outil n'est choisi, deux doigts zooment. Sur un objet choisi,
le doigt posé sur une poignée la déplace. Téléphone couché, le volet ouvert se range à droite du plan.
Chercher un outil en tapant son nom n'est pas proposé sur téléphone : passez par
**{{t:nav-tools}}**. Une fenêtre très étroite sur un ordinateur prend la même disposition.

## Outils

| Touche | Outil |
| --- | --- |
| M | {{t:tool-wall}} |
| C | {{t:tool-partition}} |
| X | {{t:tool-renovation-demolish}} |
| P | {{t:tool-door}} |
| F | {{t:tool-window}} |
| B | {{t:tool-brush}} |
| I | {{t:tool-eyedropper}} |
| L | {{t:tool-elec-link}} |
| E | {{t:tool-plumb-network}} |
| D | {{t:tool-dimension}} |

## Pendant un tracé

| Touche | Effet |
| --- | --- |
| Chiffres puis Entrée | donner la longueur exacte |
| Entrée | terminer |
| Échap | mur et cloison : terminer en gardant ce qui est posé ; autres outils : abandonner |
| Échap, sans tracé en cours | revenir à la sélection |
| Alt maintenu | suspendre l'accrochage |
| F9 | afficher ou cacher la grille |
| F10 | bloquer ou libérer les angles |
| F, G | retourner la porte de côté, changer ses gonds |
| Tab | changer l'orientation d'une cote |

## Fichier et édition

| Touche | Effet |
| --- | --- |
| Ctrl+O, Ctrl+S | ouvrir, enregistrer |
| Ctrl+E, Ctrl+P | exporter, imprimer |
| Ctrl+Z, Ctrl+Maj+Z | annuler, rétablir |
| Ctrl+C, Ctrl+V, Ctrl+D | copier, coller, dupliquer |
| Suppr | supprimer la sélection |
| R | tourner la sélection |
| Ctrl+, | préférences |
| F1 | aide de l'outil ou du panneau |

Dans l'application de bureau seulement : Ctrl+N crée un projet, Ctrl+0 cadre tout le plan, Ctrl+Tab passe
à la vue suivante. Ctrl+W ferme la vue affichée ; quand il ne reste que le plan, il ferme le projet.

## Changer un raccourci

1. Ouvrir **Préférences** (Ctrl+,), onglet **{{t:keymap-title}}**.
2. Chercher l'outil ou l'entrée de menu, puis cliquer sur sa touche.
3. Taper le nouveau raccourci. Il sert tout de suite, sans redémarrer.

Échap garde le raccourci actuel, Suppr le retire. Un outil prend une lettre seule, Ctrl avec une lettre
ou une touche de fonction. Un menu veut Ctrl ou une touche de fonction. R, F1, F6, F9 et F10 gardent leur
rôle. Si la touche sert déjà, le nom de l'action qui la tient s'affiche sous la
ligne. La flèche à droite d'une ligne et **{{t:keymap-reset-all}}** reviennent aux raccourcis d'origine.

**{{t:keymap-cheatsheet}}** écrit une page à imprimer, avec les raccourcis choisis. Elle est aussi dans
le menu **{{t:menu-help}}** de l'application de bureau.

Dessiner sans souris : voir [utiliser le clavier seul](demarrer.md#utiliser-le-clavier-seul).
