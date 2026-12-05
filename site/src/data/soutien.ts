// Données de la campagne de soutien, reprises de la page de campagne.
// À mettre à jour à la main : URL de la collecte HelloAsso et montant collecté.
export const URL_DON = "https://www.helloasso.com/associations/p-tite-tete/collectes/plancraft-un-logiciel-libre-pour-dessiner-et-renover-sa-maison";
export const COLLECTE = 0;

export type Achat = { palier: number; titre: string; cout: number; estimation: boolean };
export type Palier = { n: number; nom: string; texte: string; seuil: number };

export const ACHATS: Achat[] = [
  { palier: 1, titre: "Signature du programme Windows, 1 an", cout: 110, estimation: false },
  { palier: 1, titre: "Adhésion développeur Apple (macOS), 1 an", cout: 99, estimation: false },
  { palier: 1, titre: "NF P01-012 (garde-corps), édition novembre 2024", cout: 141, estimation: false },
  { palier: 1, titre: "Télémètre laser Bluetooth Leica DISTO D1, pour importer les mesures du relevé", cout: 138, estimation: false },
  { palier: 1, titre: "Serveur : site, démo en ligne et tests, mois 1 à 6 (offre minimale, 21,49 €/mois)", cout: 129, estimation: false },
  { palier: 2, titre: "NF C 15-100, édition 2024, parties 1 (exigences générales) et 10 (bâtiments d'habitation)", cout: 759, estimation: false },
  { palier: 2, titre: "Crédits d'IA pour l'assistant (démo en ligne et tests), 1 an", cout: 600, estimation: false },
  { palier: 2, titre: "Serveur, mois 7 à 12 : la première année complète", cout: 129, estimation: false },
  { palier: 3, titre: "6 NF DTU : maçonnerie, ossature bois, menuiseries extérieures, plaques de plâtre, tuiles, plomberie", cout: 1211, estimation: false },
  { palier: 3, titre: "Normes de Suisse (SIA 500, 358, 416, NIBT 2025) et Code électrique du Québec (CSA C22.10)", cout: 1004, estimation: false },
  { palier: 3, titre: "Serveur, 2e année, sur l'offre idéale (35,99 €/mois)", cout: 432, estimation: false },
  { palier: 3, titre: "Adhésion Apple et crédits d'IA, 2e année", cout: 699, estimation: false },
];

const PALIERS_TEXTE = [
  { n: 1, nom: "Les fondations", texte: "Un logiciel installable sans alerte de sécurité sur Windows et macOS, un serveur pour le site et la démo, des garde-corps vérifiés sur la norme, et un télémètre pour brancher le relevé de chantier." },
  { n: 2, nom: "Les murs", texte: "Les contrôles électriques mis à jour sur l'édition 2024 de la NF C 15-100, celle qu'appliquent les électriciens et le Consuel, et l'assistant IA essayable en ligne." },
  { n: 3, nom: "Le toit", texte: "Les règles de mise en œuvre des DTU, celles de Suisse et du Québec, et une deuxième année de serveur, d'Apple et d'IA assurée." },
];

let cumul = 0;
export const PALIERS: Palier[] = PALIERS_TEXTE.map((p) => {
  cumul += ACHATS.filter((a) => a.palier === p.n).reduce((t, a) => t + a.cout, 0);
  return { ...p, seuil: cumul };
});

export const OBJECTIF = cumul;

export const eur = (n: number) => n.toLocaleString("fr-FR").replace(/ | /g, " ") + " €";
