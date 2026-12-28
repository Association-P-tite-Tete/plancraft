---
title: Navigateur ou application de bureau
help_id: guide.versions
order: 25
---

PlanCraft a deux versions : l'une s'ouvre dans le navigateur, sans rien installer, l'autre est une
application de bureau pour Windows, macOS et Linux. Le fichier de projet est le même. Le site annonce
les versions disponibles.

L'installateur Windows n'est pas encore signé : Windows affiche une alerte avant de le lancer. Celui du
Mac est signé et vérifié par Apple.

![PlanCraft dans le navigateur](/guide/captures/fr/versions.png)

## Ce qui change

| | Navigateur | Bureau |
| --- | --- | --- |
| Dessiner et modifier le plan | oui | oui |
| Voir la 3D, les coupes et les élévations | non | oui |
| Composer une feuille à la souris | non | oui |
| Exporter le plan, les feuilles et la 3D | oui | oui |
| Régler un outil avant de poser (barre sous la vue) | oui | oui |
| Dossier acquéreur | non | oui |
| Assistant intégré | non | oui |

## Où sont vos projets

- **Navigateur** : dans ce navigateur, sur cet appareil. Le bouton **{{t:web-stored}}** les liste.
  Vos projets ne sont pas envoyés sur un serveur. Effacer les données du navigateur les efface
  aussi : gardez une copie avec **{{t:menu-file-save_as}}**.
- **Bureau** : dans le fichier `.plancraft` que vous enregistrez, où vous voulez.

## Passer de l'un à l'autre

Enregistrez le projet dans un fichier, puis ouvrez ce fichier de l'autre côté avec
**{{t:menu-file-open}}** ou en le déposant dans la fenêtre.

## Installer une nouvelle version

- **Navigateur** : rien à faire, le site ouvre toujours la dernière version.
- **Bureau** : au démarrage, un bandeau en bas de la fenêtre annonce la nouvelle version. **{{t:update-action-install}}**
  la télécharge et la met en place, **{{t:update-action-notes}}** montre ce qui change,
  **{{t:update-action-later}}** ferme le bandeau jusqu'au prochain démarrage. Rien ne s'installe sans votre clic, ni
  tant qu'un projet n'est pas enregistré.

Le menu Aide, **{{t:update-menu}}**, lance la recherche quand vous voulez. Une mise à jour dont la
signature n'est pas celle de PlanCraft est refusée. Sous Linux, seul le paquet AppImage se remplace
ainsi ; avec le paquet DEB, téléchargez la nouvelle version depuis ses notes.

La recherche envoie à GitHub la version de PlanCraft, le système et le type de processeur, rien
d'autre sur vous ni sur vos projets. Pour l'arrêter, décochez-la dans les préférences,
**{{t:prefs-group-updates}}**.

Voir aussi : [démarrer](demarrer.md), [résoudre un problème](depannage.md).
