// Contenu partagé des pages : points forts et métiers du logiciel.
export const POINTS_FORTS = [
  { titre: "Plans 2D et visite 3D", texte: "Murs, portes, pièces et surfaces calculées, puis la maison en 3D dans la même vue.", couleur: "#15202B",
    svg: '<path d="M8 40V12H40V40Z" stroke-width="5"/><path d="M8 26H22M28 26H40M26 26V40" stroke-width="2.5"/>' },
  { titre: "Règles vérifiées", texte: "Électricité, surfaces habitables, escaliers : chaque alerte cite sa source et propose une correction.", couleur: "#3F7D20",
    svg: '<path d="M24 6L38 12V22C38 32 32 39 24 42C16 39 10 32 10 22V12Z" stroke-width="2.5"/><path d="M17 24L22 29L31 19" stroke-width="3"/>' },
  { titre: "Un assistant qui dessine", texte: "Décrivez votre projet, importez un croquis, une photo ou un PDF : l'IA dessine, vous validez.", couleur: "#D61F69",
    svg: '<path d="M8 10H40V32H22L14 40V32H8Z" stroke-width="2.5"/><circle cx="24" cy="21" r="4" fill="#D61F69" stroke="none"/>' },
  { titre: "Formats ouverts", texte: "IFC, DXF, PDF, glTF : vos plans s'échangent avec les autres logiciels et restent à vous.", couleur: "#0B6BCB",
    svg: '<path d="M14 6H30L38 14V42H14Z" stroke-width="2.5"/><path d="M30 6V14H38M20 26H32M20 33H28" stroke-width="2.5"/>' },
];

export const METIERS = [
  { nom: "Structure", couleur: "#15202B", texte: "Murs multicouches, cloisons, doublages, dalles, trémies et escaliers.", k: "M5 4V19H20", n: "M10 4V14H20" },
  { nom: "Ouvertures", couleur: "#8A5A1F", texte: "Portes, fenêtres, volets, allèges et linteaux, avec cotes de passage.", k: "M4 6H20M4 18H20", n: "M8 6V18M16 6V18" },
  { nom: "Pièces", couleur: "#3F7D20", texte: "Pièces détectées à la fermeture des murs, surfaces au sol, habitable et SDP.", k: "M4 4H20V20H4Z", n: "M4 12H12V20" },
  { nom: "Électricité", couleur: "#C2410C", texte: "Prises, points lumineux, commandes, circuits, tableau et schéma unifilaire.", k: "", n: "M12 6A6 6 0 1 1 11.99 6M8 8L16 16M16 8L8 16" },
  { nom: "Eau", couleur: "#0B6BCB", texte: "Appareils sanitaires, arrivées, évacuations, diamètres et pentes.", k: "", n: "M12 4C12 4 6 11 6 15A6 6 0 0 0 18 15C18 11 12 4 12 4Z" },
  { nom: "Cuisine et bains", couleur: "#0F766E", texte: "Meubles par modules, plan de travail, électroménager et élévations cotées.", k: "M4 10H20", n: "M4 10V20H20V10M8 10V6H16V10" },
  { nom: "Cotation", couleur: "#6D3FC4", texte: "Cotes automatiques et associatives, niveaux, repères et légendes.", k: "", n: "M4 12H20M4 8V16M20 8V16M7 10L4 12L7 14M17 10L20 12L17 14" },
  { nom: "Mise en page", couleur: "#4B5563", texte: "Feuilles A4 à A0, échelles, cartouche et export PDF vectoriel.", k: "M5 16H19", n: "M5 3H19V21H5ZM12 16V21" },
];
