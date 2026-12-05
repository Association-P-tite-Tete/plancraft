# Site de présentation PlanCraft

Site statique publié sur https://plancraft.ptitetete.org, construit avec [Astro](https://astro.build)
et déployé sur GitHub Pages par `.github/workflows/site.yml` à chaque fusion sur `main`.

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

## Mise en ligne (une fois)

1. DNS de `ptitetete.org` : enregistrement `CNAME`, nom `plancraft`, valeur `association-p-tite-tete.github.io.`
2. Dépôt, Settings > Pages : Source « GitHub Actions », Custom domain `plancraft.ptitetete.org`,
   puis « Enforce HTTPS » quand le certificat est prêt.
3. Recommandé : vérifier le domaine dans les réglages Pages de l'organisation (enregistrement `TXT`).
