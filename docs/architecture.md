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

## Serveur MCP : spécification 2026-07-28 (obligatoire)
Le serveur suit la **spécification MCP 2026-07-28**, la dernière publiée, et rien d'antérieur :
- **Sans état** : pas de poignée de main `initialize` ni d'`Mcp-Session-Id` ; chaque requête porte
  version, identité et capacités dans `_meta` ; `server/discover` implémenté. L'état du projet passe
  par un **identifiant de document** renvoyé par `project.open` et redonné en argument à chaque outil.
- **Transports** : stdio (local) et Streamable HTTP avec en-têtes `Mcp-Method` / `Mcp-Name`.
  Pas de transport HTTP+SSE historique.
- **Listes en cache** : `tools/list`, `resources/list`, `resources/read` renvoient `ttlMs` et `cacheScope`.
- **Extension Tasks** (`io.modelcontextprotocol/tasks`) pour les opérations longues : rendus HD,
  export PDF A0, IFC, import de scans. Le serveur décide seul : une commande marquée
  `long_running` appelée par un client qui déclare l'extension devient une tâche (`tasks/get`,
  annulation par `tasks/cancel`, `tasks/update` pour les réponses d'entrée) ; sans l'extension,
  l'appel reste direct. Progression dans `statusMessage` (« 40 % … »). Abonnement
  `subscriptions/listen` aux tâches (`taskIds`) : attend sa prise en charge par rmcp (S02.6).
- **Requêtes multi-allers-retours (MRTR)** pour la boucle de validation : un outil renvoie
  `input_required` (ex. « valider cette implantation de cuisine ? »), le client relance avec
  `inputResponses`.
- **Extension MCP Apps** pour afficher dans le client la vue plan / 3D interactive.
- **Autorisation** (mode distant) : CIMD plutôt que l'enregistrement dynamique, validation `iss`
  (RFC 9207), `application_type` pour les applications bureau et CLI. Mis en œuvre par S02.9
  (`crates/plancraft-mcp/src/auth`, guide `docs/mcp-distant.md`) : `plancraft-cli mcp --http
  <adresse> --auth <émetteur> [--resource <url>]` ; sans `--auth`, HTTP reste sur la boucle locale.
- **Non utilisés** (dépréciés) : Roots, Sampling, Logging.
- SDK : SDK Rust officiel `rmcp` (modelcontextprotocol/rust-sdk) ; vérifier à chaque mise à jour
  que la version utilisée couvre bien la 2026-07-28 (support en bêta au moment de la rédaction).
  Tests de conformité dans la CI.

## Bibliothèques et technologies
Voir [ADR 0001 — Architecture logicielle et choix technologiques](adr/0001-architecture-et-technologies.md)
(statut : accepté le 2026-12-05). Toute nouvelle dépendance suit la politique de la section 11 de cet ADR.
