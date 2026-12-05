// Données de la campagne de soutien, reprises de la page de campagne.
// À mettre à jour à la main : URL de la collecte HelloAsso et montant collecté.
export const URL_DON = "https://www.helloasso.com/associations/p-tite-tete/collectes/plancraft-un-logiciel-libre-pour-dessiner-et-renover-sa-maison";
export const COLLECTE = 0;

export type Achat = { palier: number; titre: string; cout: number; estimation: boolean };
export type Palier = { n: number; nom: string; texte: string; seuil: number };

export const ACHATS: Achat[] = [
  { palier: 1, titre: "Signature du programme Windows, 1 an", cout: 110, estimation: false },
  { palier: 1, titre: "Adhésion développeur Apple (macOS), 1 an", cout: 99, estimation: false },
  { palier: 1, titre: "NF P01-012 (garde-corps) et règles d'escaliers", cout: 300, estimation: true },
  { palier: 2, titre: "NF C 15-100, édition 2024 (installations électriques)", cout: 1250, estimation: false },
  { palier: 3, titre: "DTU utiles (maçonnerie, plâtrerie, menuiserie, couverture, peinture)", cout: 1200, estimation: true },
  { palier: 3, titre: "Règles électriques de Suisse et du Québec", cout: 700, estimation: true },
  { palier: 3, titre: "Renouvellement des abonnements et signatures, an 2", cout: 300, estimation: true },
];

const PALIERS_TEXTE = [
  { n: 1, nom: "Les fondations", texte: "Un logiciel installable sans alerte de sécurité sur Windows et macOS, et des escaliers et garde-corps vérifiés sur la norme." },
  { n: 2, nom: "Les murs", texte: "Les contrôles électriques mis à jour sur l'édition 2024 de la NF C 15-100, celle qu'appliquent les électriciens et le Consuel." },
  { n: 3, nom: "Le toit", texte: "Les règles de mise en œuvre des DTU, celles de Suisse et du Québec, et une deuxième année de signature assurée." },
];

let cumul = 0;
export const PALIERS: Palier[] = PALIERS_TEXTE.map((p) => {
  cumul += ACHATS.filter((a) => a.palier === p.n).reduce((t, a) => t + a.cout, 0);
  return { ...p, seuil: cumul };
});

export const OBJECTIF = cumul;

export const eur = (n: number) => n.toLocaleString("fr-FR").replace(/ | /g, " ") + " €";
