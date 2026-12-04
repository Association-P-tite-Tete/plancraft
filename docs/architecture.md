# Architecture — PlanCraft

Brouillon v0.1 (2026-12-04).

## Vue d'ensemble

```
apps/desktop (Tauri)  apps/web (WASM)   plancraft-cli   plancraft-cli mcp
        \                 |                 |               /
         +----------- plancraft-commands (registre) --------+
                              |
         plancraft-model  (bâtiment : projet, niveaux, murs, ouvertures, pièces, réseaux…)
                              |
   plancraft-geom (2D/3D, booléens, maillage)   plancraft-io (IFC, DXF/DWG, PDF, SVG, glTF)
                              |
   plancraft-render (wgpu : vue plan, 3D, élévations, coupes)   plancraft-layout (feuilles, cartouches)
```

## Choix
- **Rust** pour le cœur ; **wgpu** pour le rendu (bureau et navigateur) ; **Tauri** pour le bureau ;
  compilation **wasm32** pour le navigateur.
- **Registre de commandes** unique : chaque commande a un nom stable (`wall.create`, `room.detect`,
  `elec.outlet.place`…), un schéma JSON d'entrée/sortie, un effet annulable. L'interface, la CLI et
  le serveur MCP appellent le même registre : ce que voit l'IA est exactement ce que fait l'interface.
- **Modèle paramétrique** : les objets sont des données (mur = axe + épaisseur + hauteur + couches) ;
  la géométrie est recalculée. Historique d'opérations pour l'annulation et la relecture.
- **Format de projet** `.plancraft` : ZIP contenant `project.json` (schéma versionné et publié) et
  les ressources. Ouvert et documenté.
- **IFC** : mapping direct du modèle vers IFC 4 (murs, dalles, ouvertures, espaces, réseaux MEP).
- **Modes simple/avancé** : même modèle, l'interface masque des paramètres et applique des valeurs
  par défaut (profils de mode).
- **Boucle IA** : l'agent lit l'état (`project.describe`, `view.render` en image), propose, exécute
  des commandes, montre le rendu, demande validation. Les entrées image (croquis, plan, photo) sont
  posées en calque calé à l'échelle (`underlay.import`, `underlay.calibrate`).

## Bibliothèques libres envisagées
`truck` ou `opencascade-rs` (géométrie), `ifc_rs`/IfcOpenShell (via export), `dxf`, `printpdf`,
`lyon` (tracés 2D), `rmcp` (serveur MCP), `tauri`, `wgpu`. Licences compatibles MIT/Apache à vérifier
à chaque ajout.
