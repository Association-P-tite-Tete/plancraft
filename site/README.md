# Site de présentation PlanCraft

Site statique publié sur https://plancraft.ptitetete.org, construit avec [Astro](https://astro.build)
et hébergé chez Hostinger (application Node.js reliée au dépôt GitHub) : chaque push sur `main` le
reconstruit et le remet en ligne. Le workflow `.github/workflows/site.yml` vérifie seulement que le
site se construit.

## Travailler en local

```sh
cd site
npm ci
npm run dev      # http://localhost:4321
npm run build    # génère dist/
```

## Où modifier quoi

| Quoi | Fichier |
|---|---|
| Lien HelloAsso, montant collecté, paliers | `src/data/soutien.ts` |
| Points forts et métiers | `src/data/fonctions.ts` |
| Menus et pied de page (FR, EN) | `src/i18n/ui.ts` |
| Pages françaises | `src/pages/*.astro` |
| Pages anglaises | `src/pages/en/` |
| Maquettes de l'interface | `public/apercu/*.svg` |

Ajouter une langue : un bloc dans `src/i18n/ui.ts`, la langue dans `astro.config.mjs`, et un dossier
`src/pages/<code>/`.

## Règles

- Les images de l'interface sont des **maquettes originales**, toujours légendées « Maquette ».
- Clean-room : aucun nom, texte, icône ni capture d'un logiciel concurrent.
- Pas de cookies, pas de mesure d'audience, polices servies par le site (pas de Google Fonts).

## Mise en ligne chez Hostinger (une fois)

Dans hPanel : Sites web > Ajouter un site web > Application web Node.js > Importer depuis Git.

| Réglage | Valeur |
|---|---|
| Dépôt | `Association-P-tite-Tete/plancraft` |
| Branche | `main` |
| Répertoire racine | `site` |
| Framework | Astro (détecté) |
| Version de Node.js | 24.x (Astro 7 demande au moins 22.23.4) |
| Commande d'installation | `npm ci` |
| Commande de build | `npm run build` |
| Dossier de sortie | `dist` |
| Commande de démarrage (si demandée) | `npm run start` |
| Domaine | `plancraft.ptitetete.org` |

Aucune variable d'environnement n'est nécessaire.
